//! PDFKit import → immutable RGB snapshots → destructive pixel masks → new PDF.
//! The writer never receives the source document, its filename or its text.
use crate::{core::AppSettings, vault};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::Arc,
};

#[repr(C)]
#[derive(Default)]
struct Spec {
    width: usize,
    height: usize,
    points_wide: f64,
    points_high: f64,
    matrix: [f64; 6],
}
unsafe extern "C" {
    fn tk_open(bytes: *const u8, size: usize, count: *mut usize) -> *mut c_void;
    fn tk_close(doc: *mut c_void);
    fn tk_size(doc: *mut c_void, index: usize, spec: *mut Spec) -> bool;
    fn tk_render(
        doc: *mut c_void,
        index: usize,
        spec: *const Spec,
        rgba: *mut u8,
        len: usize,
    ) -> bool;
    fn tk_text(doc: *mut c_void, index: usize, out: *mut u8, max: usize) -> usize;
    fn tk_bounds(
        doc: *mut c_void,
        index: usize,
        spec: *const Spec,
        start: usize,
        len: usize,
        bounds: *mut f64,
    ) -> bool;
}
struct Document(*mut c_void);
impl Drop for Document {
    fn drop(&mut self) {
        unsafe { tk_close(self.0) }
    }
}

#[derive(Clone, Debug)]
pub struct Mask {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

#[derive(Clone)]
pub struct Page {
    pub width: usize,
    pub height: usize,
    points: [f64; 2],
    pixels: Arc<[u8]>,
    pub masks: Vec<Mask>,
    pub checked: bool,
    pub has_text: bool,
}
type Result<T> = std::result::Result<T, String>;
const INVALID: &str =
    "PDF nicht lesbar oder verschlüsselt. Bitte eine unverschlüsselte Kopie wählen.";
const LIMIT: &str = "PDF zu groß. Bitte das Dokument in kleinere Teile aufteilen.";
const BAD_PAGE: &str = "Eine Seite konnte nicht vollständig verarbeitet werden. Kein Export.";
const MAX_BYTES: usize = 256 * 1024 * 1024;

fn pack(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(bytes).map_err(|_| BAD_PAGE)?;
    z.finish().map_err(|_| BAD_PAGE.into())
}

impl Page {
    // All coordinates including the preview are measured from the top left.
    // Round outwards and include a margin against antialiased edge pixels.
    pub fn add(&mut self, xy: [f64; 4], margin: usize) -> bool {
        if !xy.iter().all(|x| x.is_finite()) {
            return false;
        }
        let [a, b, c, d] = xy;
        let left = (a.min(c).floor() as usize).min(self.width);
        let top = (b.min(d).floor() as usize).min(self.height);
        let right = (a.max(c).ceil() as usize).min(self.width);
        let bottom = (b.max(d).ceil() as usize).min(self.height);
        if left >= right || top >= bottom {
            return false;
        }
        self.masks.push(Mask {
            left: left.saturating_sub(margin),
            top: top.saturating_sub(margin),
            right: (right + margin).min(self.width),
            bottom: (bottom + margin).min(self.height),
        });
        self.checked = false;
        true
    }
    pub fn rgb(&self) -> Result<Vec<u8>> {
        let expected = self.width * self.height * 3;
        let mut data = Vec::with_capacity(expected);
        ZlibDecoder::new(&*self.pixels)
            .take(expected as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| BAD_PAGE)?;
        if data.len() != expected {
            return Err(BAD_PAGE.into());
        }
        Ok(data)
    }
    fn scrub(&self) -> Result<Vec<u8>> {
        let mut rgb = self.rgb()?;
        for m in &self.masks {
            if m.left >= m.right
                || m.top >= m.bottom
                || m.right > self.width
                || m.bottom > self.height
            {
                return Err(BAD_PAGE.into());
            }
            for row in m.top..m.bottom {
                let start = row * self.width;
                rgb[(start + m.left) * 3..(start + m.right) * 3].fill(0);
            }
        }
        pack(&rgb)
    }
}

pub fn load(path: &Path, settings: &AppSettings) -> Result<Vec<Page>> {
    let file = File::open(path).map_err(|_| INVALID)?;
    let meta = file.metadata().map_err(|_| INVALID)?;
    if !meta.is_file() || meta.len() > 100 * 1024 * 1024 {
        return Err(LIMIT.into());
    }
    let mut bytes = Vec::new();
    file.take(100 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() > 100 * 1024 * 1024 {
        return Err(LIMIT.into());
    }
    let mut count = 0;
    // tk_open retains an immutable copy. Each output buffer is length-checked on both sides.
    let handle = unsafe { tk_open(bytes.as_ptr(), bytes.len(), &mut count) };
    if handle.is_null() {
        return Err(INVALID.into());
    }
    let doc = Document(handle);
    drop(bytes);
    if count == 0 || count > 200 {
        return Err(LIMIT.into());
    }
    let rules = vault::Settings {
        enabled: &settings.enabled_kinds,
        custom_terms: &settings.custom_terms,
        allow_terms: &settings.allow_terms,
        extra: &[],
        use_known: false,
    };
    let detector = vault::Vault::default();
    let mut pages = Vec::with_capacity(count);
    let mut total = 0;
    for index in 0..count {
        let mut s = Spec::default();
        if !unsafe { tk_size(doc.0, index, &mut s) }
            || !(1..=4000).contains(&s.width)
            || !(1..=4000).contains(&s.height)
        {
            return Err(BAD_PAGE.into());
        }
        let mut rgba = vec![255; s.width * s.height * 4];
        if !unsafe { tk_render(doc.0, index, &s, rgba.as_mut_ptr(), rgba.len()) } {
            return Err(BAD_PAGE.into());
        }
        // Discard the spare component and any row padding; export RGB only.
        for i in 0..s.width * s.height {
            rgba.copy_within(i * 4..i * 4 + 3, i * 3);
        }
        rgba.truncate(s.width * s.height * 3);
        let pixels = pack(&rgba)?;
        total += pixels.len();
        if total > MAX_BYTES {
            return Err(LIMIT.into());
        }
        let mut page = Page {
            width: s.width,
            height: s.height,
            points: [s.points_wide, s.points_high],
            pixels: pixels.into(),
            masks: vec![],
            checked: false,
            has_text: false,
        };
        let mut buf = vec![0; 50000];
        let len = unsafe { tk_text(doc.0, index, buf.as_mut_ptr(), buf.len()) };
        let text = std::str::from_utf8(&buf[..len]).unwrap_or("");
        page.has_text = !text.trim().is_empty();
        if page.has_text {
            for hit in detector.analyze(text, &rules).into_iter().take(500) {
                let mut bounds = [0.; 4];
                let start = text[..hit.start].encode_utf16().count();
                let length = text[hit.start..hit.end].encode_utf16().count();
                if unsafe { tk_bounds(doc.0, index, &s, start, length, bounds.as_mut_ptr()) } {
                    page.add(bounds, 6);
                }
            }
        }
        pages.push(page);
    }
    Ok(pages)
}

// This intentionally small writer can emit only a catalog, a page tree, and
// one opaque Flate-compressed RGB image per page. No original objects, fonts,
// metadata, embedded files, incremental revisions or annotations are copied.
pub fn encode(pages: &[Page]) -> Result<Vec<u8>> {
    if pages.is_empty()
        || pages.iter().any(|p| !p.checked)
        || pages.iter().all(|p| p.masks.is_empty())
    {
        return Err("Markiere mindestens eine Stelle und prüfe jede Seite.".into());
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    fn obj(out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: String) {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\n", offsets.len()).as_bytes());
    }
    obj(
        &mut out,
        &mut offsets,
        "<< /Type /Catalog /Pages 2 0 R >>\nendobj".into(),
    );
    let kids = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    obj(
        &mut out,
        &mut offsets,
        format!(
            "<< /Type /Pages /Count {} /Kids [{kids}] >>\nendobj",
            pages.len()
        ),
    );
    for (i, page) in pages.iter().enumerate() {
        let [w, h] = page.points;
        let content = 4 + 3 * i;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.4} {h:.4}] /Resources << /XObject << /P {} 0 R >> >> /Contents {content} 0 R >>\nendobj",
                content + 1
            ),
        );
        let ops = format!("q\n{w:.4} 0 0 {h:.4} 0 0 cm\n/P Do\nQ\n");
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Length {} >>\nstream\n{ops}endstream\nendobj",
                ops.len()
            ),
        );
        let image = page.scrub()?;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /Length {} >>\nstream",
                page.width,
                page.height,
                image.len()
            ),
        );
        out.extend_from_slice(&image);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        if out.len() > MAX_BYTES {
            return Err(LIMIT.into());
        }
    }
    let xref = out.len();
    let count = offsets.len() + 1;
    out.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    Ok(out)
}

pub fn save(pages: &[Page], path: &Path) -> Result<()> {
    let bytes = encode(pages)?;
    let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
        .map_err(|_|"Bitte einen neuen Dateinamen in einem beschreibbaren Ordner wählen. Bestehende Dateien bleiben unverändert.")?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| "Schreiben fehlgeschlagen. Die Kopie ist unvollständig.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw() -> Page {
        Page {
            width: 16,
            height: 12,
            points: [16., 12.],
            pixels: pack(&[222; 16 * 12 * 3]).unwrap().into(),
            checked: false,
            has_text: false,
            masks: vec![],
        }
    }
    #[test]
    fn masks_erase_rgb_bytes_and_round_outwards() {
        let mut page = raw();
        assert!(!page.add([-1., -1., -5., -5.], 1));
        assert!(!page.add([0., f64::NAN, 6., 5.], 1));
        assert!(page.add([8.1, 6.8, 2.9, 1.5], 1));
        assert!(page.add([14., 10., 40., 22.], 0));
        let scrubbed = page.scrub().unwrap();
        let mut decoded = vec![];
        ZlibDecoder::new(&scrubbed[..])
            .read_to_end(&mut decoded)
            .unwrap();
        assert_eq!(decoded.len(), 16 * 12 * 3);
        for y in 0..12 {
            for x in 0..16 {
                let offset = (y * 16 + x) * 3;
                let expected = if ((1..10).contains(&x) && y < 8) || (x >= 14 && y >= 10) {
                    0
                } else {
                    222
                };
                assert_eq!(decoded[offset..offset + 3], [expected; 3]);
            }
        }
    }
    #[test]
    fn secret_under_mask_cannot_influence_export() {
        let mut first = raw();
        first.add([2., 3., 12., 9.], 0);
        first.checked = true;
        let mut changed = first.clone();
        let mut rgb = first.rgb().unwrap();
        for row in 3..9 {
            rgb[(row * 16 + 2) * 3..(row * 16 + 12) * 3].fill(19);
        }
        changed.pixels = pack(&rgb).unwrap().into();
        assert_ne!(first.pixels, changed.pixels);
        assert_eq!(encode(&[first]).unwrap(), encode(&[changed]).unwrap());
    }

    #[test]
    fn only_checked_pages_and_no_original_overwrite() {
        let mut first = raw();
        let mut second = raw();
        first.checked = true;
        assert!(encode(&[first.clone()]).is_err());
        first.add([0., 0., 8., 6.], 1);
        assert!(!first.checked);
        first.checked = true;
        assert!(encode(&[first.clone(), second.clone()]).is_err());
        second.checked = true;
        let pages = vec![first, second];
        let out = encode(&pages).unwrap();
        assert!(out.starts_with(b"%PDF-1.4"));
        assert!(out.ends_with(b"%%EOF\n"));
        let path = std::env::temp_dir().join(format!("tk-pdf-{}.pdf", std::process::id()));
        save(&pages, &path).unwrap();
        assert!(save(&pages, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), out);
        assert_eq!(load(&path, &Default::default()).unwrap().len(), 2);
        let _ = std::fs::remove_file(&path);
    }
    // Generate a fresh directory using scripts/pdf-fixture.py before running this test.
    #[test]
    #[ignore]
    fn pdf_fixture_roundtrip() {
        let dir = std::path::PathBuf::from(std::env::var_os("TARNKAPPE_PDF_FIXTURE").unwrap());
        let settings = AppSettings::default();
        assert!(load(&dir.join("locked.pdf"), &settings).is_err());
        let mut pages = load(&dir.join("sample.pdf"), &settings).unwrap();
        assert_eq!(pages.len(), 3);
        for page in &pages {
            println!("{} x {} {:?}", page.width, page.height, page.masks);
        }
        assert!(pages[0].masks.len() >= 2);
        assert!(!pages[1].has_text);
        pages[1] = crate::pdf_ui::exercise_scan_drag(pages[1].clone());
        assert!(!pages[2].masks.is_empty());
        for page in &mut pages {
            page.checked = true;
        }
        save(&pages, &dir.join("clean.pdf")).unwrap();
    }
}
