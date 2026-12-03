//! Dateien anonymisieren bzw. wiederherstellen: Text, Word, Excel, PowerPoint, PDF (als Text).

use crate::core::{LogKind, Shared, SharedRef, drop_root, plural};
use crate::vault::{self, Replacement};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Anonymize,
    Restore,
}

#[derive(Clone)]
pub struct FileJob {
    pub at: SystemTime,
    pub name: String,
    pub output: Option<PathBuf>,
    pub mode: Mode,
    pub count: usize,
    pub note: String,
    pub ok: bool,
}

pub fn inbox() -> PathBuf {
    drop_root().join("Ablage")
}
pub fn out_anon() -> PathBuf {
    drop_root().join("Anonymisiert")
}
pub fn out_restored() -> PathBuf {
    drop_root().join("Wiederhergestellt")
}
pub fn originals() -> PathBuf {
    drop_root().join("Originale")
}

pub fn ensure_dirs() {
    for d in [inbox(), out_anon(), out_restored(), originals()] {
        let _ = std::fs::create_dir_all(d);
    }
    let readme = drop_root().join("LIES MICH.txt");
    if !readme.exists() {
        let _ = std::fs::write(
            readme,
            "Tarnkappe – Ablage für Dateien\n\n\
             1. Datei in den Ordner »Ablage« ziehen.\n\
             2. Tarnkappe legt eine anonymisierte Kopie in »Anonymisiert« ab (oder, wenn die Datei Platzhalter wie [NAME_1] enthält, eine wiederhergestellte Kopie in »Wiederhergestellt«).\n\
             3. Die Originaldatei wird nach »Originale« verschoben.\n\n\
             Unterstützt: txt, md, csv, tsv, json, xml, html, eml, rtf, vcf, ics, log, yaml, docx, xlsx, pptx, pdf (als Text).\n",
        );
    }
}

const TEXT_EXT: &[&str] = &[
    "txt", "md", "markdown", "csv", "tsv", "json", "xml", "html", "htm", "eml", "rtf", "vcf", "ics", "log", "yaml", "yml", "srt", "vtt", "tex", "ini",
];

pub fn supported(path: &Path) -> bool {
    let ext = ext_of(path);
    TEXT_EXT.contains(&ext.as_str()) || ["docx", "xlsx", "pptx", "pdf"].contains(&ext.as_str())
}

fn ext_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Text-Ersetzer, der je nach Modus Platzhalter vergibt oder auflöst.
fn compute(sh: &mut Shared, text: &str, mode: Mode) -> Vec<Replacement> {
    match mode {
        Mode::Restore => sh.vault.restore_replacements(text),
        Mode::Anonymize => {
            let (k, c, a, x) = sh.vs();
            let s = vault::Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &x };
            sh.vault.mask_replacements(text, &s)
        }
    }
}

fn decide_mode(sh: &Shared, sample: &str) -> Mode {
    if sh.vault.has_tokens(sample) { Mode::Restore } else { Mode::Anonymize }
}

fn read_text_lossy(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => e.into_bytes().iter().map(|b| *b as char).collect(), // Latin-1-Fallback
    })
}

fn output_name(sh: &mut Shared, path: &Path, mode: Mode, new_ext: Option<&str>) -> PathBuf {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
    // Auch Dateinamen können persönliche Daten enthalten
    let stem = match mode {
        Mode::Anonymize => {
            let reps = compute(sh, &stem, Mode::Anonymize);
            vault::apply(&stem, &reps)
        }
        Mode::Restore => sh.vault.restore(&stem).0,
    };
    let stem = stem.replace(['/', ':'], "-");
    let ext = new_ext.map(|s| s.to_string()).unwrap_or_else(|| ext_of(path));
    let (dir, suffix) = match mode {
        Mode::Anonymize => (out_anon(), "anonym"),
        Mode::Restore => (out_restored(), "original"),
    };
    let _ = std::fs::create_dir_all(&dir);
    let mut p = dir.join(format!("{stem} ({suffix}).{ext}"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({suffix} {i}).{ext}"));
        i += 1;
    }
    p
}

/// Optional: lokale KI sucht vor dem Anonymisieren nach weiteren Namen, Firmen usw.
fn local_ai_hints(shared: &SharedRef, text: &str, forced: Option<Mode>) {
    let ready = {
        let sh = shared.lock().unwrap();
        if forced == Some(Mode::Restore) || sh.vault.has_tokens(text) { None } else { sh.llm_ready() }
    };
    if let Some((srv, model)) = ready {
        let res = crate::llm::find(&srv, &model, text);
        let mut sh = shared.lock().unwrap();
        match res {
            Ok((found, _)) => {
                sh.add_hints(found);
            }
            Err(e) => sh.llm.error = Some(e),
        }
    }
}

/// Reiner Text aus Word, Excel oder PowerPoint (nur für die lokale KI).
fn ooxml_plain(path: &Path) -> Option<String> {
    let f = std::fs::File::open(path).ok()?;
    let mut z = zip::ZipArchive::new(f).ok()?;
    let tags = regex::Regex::new(r"<[^>]+>").ok()?;
    let breaks = regex::Regex::new(r"</(w:p|a:p|si|c|row)>").ok()?;
    let mut out = String::new();
    for i in 0..z.len() {
        let Ok(mut e) = z.by_index(i) else { continue };
        let n = e.name().to_string();
        let wanted = n.ends_with(".xml")
            && (n.starts_with("word/document") || n.starts_with("word/header") || n.starts_with("word/footer") || n == "xl/sharedStrings.xml" || n.starts_with("xl/worksheets/") || n.starts_with("ppt/slides/slide"));
        if !wanted {
            continue;
        }
        let mut xml = String::new();
        if e.read_to_string(&mut xml).is_ok() {
            let x = breaks.replace_all(&xml, "\n");
            out.push_str(&tags.replace_all(&x, ""));
            out.push('\n');
        }
        if out.len() > 15000 {
            break;
        }
    }
    let out = out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    if out.trim().is_empty() { None } else { Some(out) }
}

/// Verarbeitet eine Datei; Modus automatisch (Platzhalter gefunden → wiederherstellen).
pub fn process(shared: &SharedRef, path: &Path, forced: Option<Mode>) -> FileJob {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
    let mut job = FileJob { at: SystemTime::now(), name: name.clone(), output: None, mode: Mode::Anonymize, count: 0, note: String::new(), ok: false };
    let ext = ext_of(path);
    let res: Result<(PathBuf, usize, Mode, String), String> = (|| {
        if TEXT_EXT.contains(&ext.as_str()) {
            let text = read_text_lossy(path).map_err(|e| e.to_string())?;
            local_ai_hints(shared, &text, forced);
            let mut sh = shared.lock().unwrap();
            let mode = forced.unwrap_or_else(|| decide_mode(&sh, &text));
            let mut reps = compute(&mut sh, &text, mode);
            if ext == "rtf" && mode == Mode::Restore {
                for r in reps.iter_mut() {
                    r.text = vault::rtf_escape(&r.text);
                }
            }
            if (ext == "html" || ext == "htm" || ext == "xml") && mode == Mode::Restore {
                for r in reps.iter_mut() {
                    r.text = vault::html_escape(&r.text);
                }
            }
            let out = vault::apply(&text, &reps);
            let dest = output_name(&mut sh, path, mode, None);
            std::fs::write(&dest, out).map_err(|e| e.to_string())?;
            Ok((dest, reps.len(), mode, String::new()))
        } else if ["docx", "xlsx", "pptx"].contains(&ext.as_str()) {
            if let Some(t) = ooxml_plain(path) {
                local_ai_hints(shared, &t, forced);
            }
            process_ooxml(shared, path, &ext, forced)
        } else if ext == "pdf" {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let text = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
                .map_err(|_| "PDF konnte nicht gelesen werden".to_string())?
                .map_err(|e| format!("PDF: {e}"))?;
            if text.trim().is_empty() {
                return Err("PDF enthält keinen Text (gescannt?) – nicht unterstützt".into());
            }
            local_ai_hints(shared, &text, forced);
            let mut sh = shared.lock().unwrap();
            let mode = forced.unwrap_or_else(|| decide_mode(&sh, &text));
            let reps = compute(&mut sh, &text, mode);
            let out = vault::apply(&text, &reps);
            let dest = output_name(&mut sh, path, mode, Some("txt"));
            std::fs::write(&dest, out).map_err(|e| e.to_string())?;
            Ok((dest, reps.len(), mode, "PDF als Text (Layout entfällt)".into()))
        } else {
            Err(format!("Dateityp .{ext} wird nicht unterstützt"))
        }
    })();
    let mut sh = shared.lock().unwrap();
    match res {
        Ok((dest, n, mode, note)) => {
            job.output = Some(dest);
            job.count = n;
            job.mode = mode;
            job.note = note;
            job.ok = true;
            sh.stats.files += 1;
            let verb = if mode == Mode::Anonymize { "anonymisiert" } else { "wiederhergestellt" };
            sh.log(LogKind::File, format!("Datei {name}: {} {verb}", plural(n, "Wert", "Werte")));
        }
        Err(e) => {
            job.note = e.clone();
            sh.log(LogKind::Warn, format!("Datei {name}: {e}"));
        }
    }
    sh.files.insert(0, job.clone());
    sh.files.truncate(100);
    job
}

/// Text-Knoten einer OOXML-Datei (w:t, a:t, t)
struct Node {
    ce: usize,
    js: usize,
    je: usize,
    open_tag_start: usize,
    open_tag_end: usize,
}

fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        if let Some(j) = after.find(';') {
            let ent = &after[1..j];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
                e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(c) = ch {
                out.push(c);
                rest = &after[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Ersetzt Text in einem XML-Teil, auch wenn Werte über mehrere Läufe verteilt sind.
fn rewrite_xml(xml: &str, text_tag: &str, para_end: &str, mut f: impl FnMut(&str) -> Vec<Replacement>) -> (String, usize) {
    let open_a = format!("<{text_tag}>");
    let open_b = format!("<{text_tag} ");
    let close = format!("</{text_tag}>");
    let mut nodes: Vec<Node> = Vec::new();
    let mut joined = String::new();
    let mut pos = 0;
    let mut last_end = 0;
    loop {
        let a = xml[pos..].find(&open_a).map(|i| i + pos);
        let b = xml[pos..].find(&open_b).map(|i| i + pos);
        let start = match (a, b) {
            (Some(x), Some(y)) => x.min(y),
            (Some(x), None) | (None, Some(x)) => x,
            _ => break,
        };
        let Some(gt) = xml[start..].find('>').map(|i| i + start) else { break };
        if xml[..gt].ends_with('/') {
            pos = gt + 1;
            continue;
        }
        let cs = gt + 1;
        let Some(ce) = xml[cs..].find(&close).map(|i| i + cs) else { break };
        if xml[last_end..start].contains(para_end) && !joined.is_empty() {
            joined.push('\n');
        }
        let text = unescape_xml(&xml[cs..ce]);
        let js = joined.len();
        joined.push_str(&text);
        nodes.push(Node { ce, js, je: joined.len(), open_tag_start: start, open_tag_end: gt });
        pos = ce + close.len();
        last_end = pos;
    }
    if nodes.is_empty() {
        return (xml.to_string(), 0);
    }
    let reps = f(&joined);
    if reps.is_empty() {
        return (xml.to_string(), 0);
    }
    // Jeder Ersatz wird im ersten Knoten ausgegeben, der seinen Anfang enthält (oder danach folgt).
    let home: Vec<Option<usize>> = reps.iter().map(|r| nodes.iter().position(|n| n.je > r.start && r.end > n.js)).collect();
    let mut out = String::with_capacity(xml.len() + 256);
    let mut xpos = 0;
    for (ni, n) in nodes.iter().enumerate() {
        let mut txt = String::new();
        let mut p = n.js;
        for (ri, r) in reps.iter().enumerate() {
            if r.end <= n.js || r.start >= n.je {
                continue;
            }
            if home[ri] == Some(ni) {
                let s = r.start.max(n.js);
                if s > p {
                    txt.push_str(&joined[p..s]);
                }
                txt.push_str(&r.text);
            }
            p = r.end.min(n.je).max(p);
        }
        if p < n.je {
            txt.push_str(&joined[p..n.je]);
        }
        let original = &joined[n.js..n.je];
        out.push_str(&xml[xpos..n.open_tag_start]);
        let mut open = xml[n.open_tag_start..=n.open_tag_end].to_string();
        if txt != original && text_tag == "w:t" && !open.contains("xml:space") {
            open = open.replacen("<w:t", "<w:t xml:space=\"preserve\"", 1);
        }
        out.push_str(&open);
        out.push_str(&escape_xml(&txt));
        xpos = n.ce;
    }
    out.push_str(&xml[xpos..]);
    (out, reps.len())
}

fn process_ooxml(shared: &SharedRef, path: &Path, ext: &str, forced: Option<Mode>) -> Result<(PathBuf, usize, Mode, String), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "Datei ist beschädigt oder kein Office-Format".to_string())?;
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        parts.push((f.name().to_string(), buf));
    }
    let (text_tag, para_end): (&str, &str) = match ext {
        "docx" => ("w:t", "</w:p>"),
        "pptx" => ("a:t", "</a:p>"),
        _ => ("t", "</si>"),
    };
    let is_content = |name: &str| match ext {
        "docx" => name.starts_with("word/") && name.ends_with(".xml") && !name.contains("styles") && !name.contains("fontTable") && !name.contains("settings") && !name.contains("theme"),
        "pptx" => (name.starts_with("ppt/slides/slide") || name.starts_with("ppt/notesSlides/")) && name.ends_with(".xml"),
        _ => name == "xl/sharedStrings.xml" || (name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml")) || (name.starts_with("xl/comments") && name.ends_with(".xml")),
    };
    let mut sh = shared.lock().unwrap();
    let mode = match forced {
        Some(m) => m,
        None => {
            let sample: String = parts
                .iter()
                .filter(|(n, _)| is_content(n))
                .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
                .collect();
            decide_mode(&sh, &sample)
        }
    };
    let mut total = 0;
    for (name, data) in parts.iter_mut() {
        if is_content(name) {
            let xml = String::from_utf8_lossy(data).into_owned();
            let pe = if ext != "xlsx" {
                para_end
            } else if name.contains("sharedStrings") {
                "</si>"
            } else if name.contains("comments") {
                "</comment>"
            } else {
                "</is>"
            };
            let (new, n) = rewrite_xml(&xml, text_tag, pe, |t| compute(&mut sh, t, mode));
            if n > 0 {
                *data = new.into_bytes();
                total += n;
            }
        } else if name == "docProps/core.xml" && mode == Mode::Anonymize {
            // Autor / zuletzt bearbeitet von → entfernen
            let mut xml = String::from_utf8_lossy(data).into_owned();
            for tag in ["dc:creator", "cp:lastModifiedBy"] {
                let open = format!("<{tag}>");
                let close = format!("</{tag}>");
                if let (Some(a), Some(b)) = (xml.find(&open), xml.find(&close)) {
                    if b > a {
                        xml.replace_range(a + open.len()..b, "Anonym");
                    }
                }
            }
            *data = xml.into_bytes();
        }
    }
    let dest = output_name(&mut sh, path, mode, None);
    drop(sh);
    let out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let mut w = zip::ZipWriter::new(out);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in &parts {
        w.start_file(name.as_str(), opts).map_err(|e| e.to_string())?;
        w.write_all(data).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    let note = if mode == Mode::Anonymize { "Autor in den Dateiinfos entfernt".to_string() } else { String::new() };
    Ok((dest, total, mode, note))
}

/// Überwacht den Ablage-Ordner.
pub fn watch_loop(shared: SharedRef) {
    let live = shared.lock().unwrap().live;
    if !live {
        return;
    }
    ensure_dirs();
    loop {
        std::thread::sleep(Duration::from_millis(1500));
        let on = shared.lock().unwrap().settings.watch_folder;
        if !on {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(inbox()) else {
            ensure_dirs();
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with('.') || !p.is_file() {
                continue;
            }
            // Warten, bis die Datei fertig kopiert ist
            let size1 = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            std::thread::sleep(Duration::from_millis(300));
            let size2 = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(1);
            if size1 != size2 {
                continue;
            }
            if supported(&p) {
                process(&shared, &p, None);
            } else {
                shared.lock().unwrap().log(LogKind::Warn, format!("Ablage: {name} wird nicht unterstützt"));
            }
            // Original aus der Ablage räumen
            let mut target = originals().join(name);
            let mut i = 2;
            while target.exists() {
                target = originals().join(format!("{i}-{name}"));
                i += 1;
            }
            let _ = std::fs::rename(&p, &target);
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::core::{AppSettings, Shared};
    use std::sync::{Arc, Mutex};

    fn docx_text(path: &Path) -> String {
        let f = std::fs::File::open(path).unwrap();
        let mut z = zip::ZipArchive::new(f).unwrap();
        let mut s = String::new();
        z.by_name("word/document.xml").unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn docx_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("tarnkappe-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        unsafe { std::env::set_var("TARNKAPPE_HOME", tmp.join("home")) };
        let src_txt = tmp.join("Angebot Anna Schneider.txt");
        std::fs::write(&src_txt, crate::ui::SAMPLE).unwrap();
        let docx = tmp.join("Angebot Anna Schneider.docx");
        let ok = std::process::Command::new("textutil").args(["-convert", "docx", "-output"]).arg(&docx).arg(&src_txt).status().unwrap();
        assert!(ok.success());
        let shared = Arc::new(Mutex::new(Shared::new(AppSettings::default(), false)));
        let job = process(&shared, &docx, None);
        assert!(job.ok, "{}", job.note);
        assert_eq!(job.mode, Mode::Anonymize);
        let out = job.output.clone().unwrap();
        println!("Ausgabe: {}", out.display());
        let xml = docx_text(&out);
        for needle in ["Anna Schneider", "anna.schneider@beispiel.de", "Hauptstraße 12", "0171 2345678", "DE89 3704"] {
            assert!(!xml.contains(needle), "noch drin: {needle}");
        }
        assert!(xml.contains("[EMAIL_1]"));
        // Datei bleibt für Office-Programme lesbar (macOS textutil liest sie ein)
        let back = tmp.join("check.txt");
        let ok = std::process::Command::new("textutil").args(["-convert", "txt", "-output"]).arg(&back).arg(&out).status().unwrap();
        assert!(ok.success());
        let back_txt = std::fs::read_to_string(&back).unwrap();
        println!("--- gelesen ---\n{back_txt}");
        assert!(back_txt.contains("[ADRESSE_1]"));
        assert!(!out.file_name().unwrap().to_str().unwrap().contains("Anna"), "Dateiname anonymisiert");
        // KI-Ergebnis mit Platzhaltern als Word-Datei → zurückführen
        let answer_txt = tmp.join("Antwort.txt");
        std::fs::write(&answer_txt, "Liebe [NAME_1]\nIch überweise auf [IBAN_1] und schreibe an [EMAIL_1].").unwrap();
        let answer = tmp.join("Antwort.docx");
        std::process::Command::new("textutil").args(["-convert", "docx", "-output"]).arg(&answer).arg(&answer_txt).status().unwrap();
        let job2 = process(&shared, &answer, None);
        assert!(job2.ok, "{}", job2.note);
        assert_eq!(job2.mode, Mode::Restore);
        let xml2 = docx_text(job2.output.as_ref().unwrap());
        assert!(xml2.contains("Anna Schneider") && xml2.contains("DE89 3704 0044 0532 0130 00") && xml2.contains("anna.schneider@beispiel.de"));
        // Text-Datei
        let job3 = process(&shared, &src_txt, None);
        let t = std::fs::read_to_string(job3.output.unwrap()).unwrap();
        assert!(!t.contains("Anna Schneider") && t.contains("[NAME_1]"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
