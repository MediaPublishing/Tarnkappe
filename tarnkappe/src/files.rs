//! Dateien anonymisieren bzw. wiederherstellen: Text, Word, Excel, PowerPoint, PDF (als Text).

use crate::core::{LogKind, Shared, SharedRef, drop_root, plural};
use crate::detect::Kind;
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
             1. Datei oder ganzen Ordner in »Ablage« ziehen.\n\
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
    compute_with(sh, text, mode, &[])
}

/// Wie `compute`, mit zusätzlich bekannten Werten (z. B. Namen aus der Tabellenstruktur).
fn compute_with(sh: &mut Shared, text: &str, mode: Mode, more: &[(String, Kind)]) -> Vec<Replacement> {
    match mode {
        Mode::Restore => sh.vault.restore_replacements(text),
        Mode::Anonymize if sh.settings.file_only_terms => {
            // Nur die vorgegebenen Begriffe, sonst bleibt alles stehen
            let terms = sh.settings.file_term_list();
            let a = sh.settings.allow_terms.clone();
            let none = std::collections::HashSet::new();
            let s = vault::Settings { enabled: &none, custom_terms: &terms, allow_terms: &a, extra: &[], use_known: false };
            sh.vault.mask_replacements(text, &s)
        }
        Mode::Anonymize => {
            let (k, c, a, mut x) = sh.vs();
            x.extend(more.iter().cloned());
            let s = vault::Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &x, use_known: true };
            sh.vault.mask_replacements(text, &s)
        }
    }
}

/// Datei- oder Ordnername anonymisieren bzw. wiederherstellen.
fn transform_name(sh: &mut Shared, name: &str, mode: Mode) -> String {
    let out = match mode {
        Mode::Anonymize => {
            let reps = compute(sh, name, Mode::Anonymize);
            vault::apply(name, &reps)
        }
        Mode::Restore => sh.vault.restore(name).0,
    };
    out.replace(['/', ':'], "-")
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

fn output_name(sh: &mut Shared, path: &Path, mode: Mode, new_ext: Option<&str>, out_dir: Option<&Path>) -> PathBuf {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
    // Auch Dateinamen können persönliche Daten enthalten
    let stem = transform_name(sh, &stem, mode);
    let ext = new_ext.map(|s| s.to_string()).unwrap_or_else(|| ext_of(path));
    if let Some(dir) = out_dir {
        // Innerhalb eines Ordners: Namen ohne Zusatz, nur bei Doppelten nummerieren
        let _ = std::fs::create_dir_all(dir);
        let mut p = dir.join(format!("{stem}.{ext}"));
        let mut i = 2;
        while p.exists() {
            p = dir.join(format!("{stem} {i}.{ext}"));
            i += 1;
        }
        return p;
    }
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
        if sh.settings.file_only_terms || forced == Some(Mode::Restore) || sh.vault.has_tokens(text) {
            None
        } else {
            sh.llm_ready().map(|(srv, model)| (srv, model, sh.llm_epoch))
        }
    };
    if let Some((srv, model, epoch)) = ready {
        let res = crate::llm::find(&srv, &model, text);
        let mut sh = shared.lock().unwrap();
        if !sh.settings.local_ai || sh.settings.file_only_terms || epoch != sh.llm_epoch { return; }
        match res {
            Ok((found, _)) => {
                sh.add_hints(found);
            }
            Err(e) => sh.llm.error = Some(e),
        }
    }
}

#[test]
fn astra_file_terms_do_not_feed_global_hints() {
    let port = crate::llm::tests::fake_ollama(r#"{"funde":[{"text":"Nordlicht","typ":"FIRMA"}]}"#);
    let mut sh = Shared::new(Default::default(), false);
    sh.llm.servers.push(crate::llm::probe(crate::llm::Provider::Ollama, port).unwrap());
    sh.settings.local_ai = true;
    sh.settings.file_only_terms = true;
    sh.settings.file_terms = "Testcode".into();
    let shared: SharedRef = std::sync::Arc::new(std::sync::Mutex::new(sh));
    let text = "Testcode für Nordlicht";
    local_ai_hints(&shared, text, Some(Mode::Anonymize));
    {
        let mut sh = shared.lock().unwrap();
        assert!(sh.ai_hints.is_empty());
        assert_eq!(vault::apply(text, &compute(&mut sh, text, Mode::Anonymize)), "[BEGRIFF_1] für Nordlicht");
        sh.settings.file_only_terms = false;
    }
    local_ai_hints(&shared, text, Some(Mode::Restore));
    assert!(shared.lock().unwrap().ai_hints.is_empty());
    local_ai_hints(&shared, text, Some(Mode::Anonymize));
    assert_eq!(shared.lock().unwrap().ai_hints.len(), 1);
}

/// Reiner Text aus Word, Excel oder PowerPoint (nur für die lokale KI).
fn ooxml_plain(path: &Path) -> Option<String> {
    ooxml_text(path, 15000)
}

/// Reiner Text aus Word, Excel oder PowerPoint, höchstens etwa `limit` Bytes.
fn ooxml_text(path: &Path, limit: usize) -> Option<String> {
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
        if out.len() > limit {
            break;
        }
    }
    let out = out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    if out.trim().is_empty() { None } else { Some(out) }
}

/// Dateitypen, deren Text die Finder-Schnellaktion in die Zwischenablage legen kann.
pub fn text_extractable(path: &Path) -> bool {
    supported(path) || ["doc", "odt"].contains(&ext_of(path).as_str())
}

/// Liest den reinen Text einer Datei (für die Schnellaktion im Finder).
pub fn extract_text(path: &Path) -> Result<String, String> {
    let ext = ext_of(path);
    let text = if ["rtf", "doc", "docx", "odt"].contains(&ext.as_str()) {
        let o = std::process::Command::new("/usr/bin/textutil")
            .args(["-convert", "txt", "-stdout"])
            .arg(path)
            .output()
            .map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err("Text konnte nicht gelesen werden".into());
        }
        String::from_utf8_lossy(&o.stdout).into_owned()
    } else if TEXT_EXT.contains(&ext.as_str()) {
        read_text_lossy(path).map_err(|e| e.to_string())?
    } else if ext == "xlsx" || ext == "pptx" {
        ooxml_text(path, 2_000_000).ok_or("Datei konnte nicht gelesen werden")?
    } else if ext == "pdf" {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
            .map_err(|_| "PDF konnte nicht gelesen werden".to_string())?
            .map_err(|e| format!("PDF: {e}"))?
    } else {
        return Err(format!("Dateityp .{ext} wird nicht unterstützt"));
    };
    if text.trim().is_empty() {
        return Err("Datei enthält keinen Text".into());
    }
    Ok(text)
}

/// Verarbeitet eine Datei; Modus automatisch (Platzhalter gefunden → wiederherstellen).
pub fn process(shared: &SharedRef, path: &Path, forced: Option<Mode>) -> FileJob {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
    let mut job = FileJob { at: SystemTime::now(), name: name.clone(), output: None, mode: Mode::Anonymize, count: 0, note: String::new(), ok: false };
    let res = if path.is_dir() { process_folder(shared, path, forced) } else { process_one(shared, path, forced, None) };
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


/// Alle Dateien eines Ordners (mit Unterordnern), ohne versteckte Dateien und Verknüpfungen.
fn folder_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 12 || out.len() > 5000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let hidden = p.file_name().and_then(|s| s.to_str()).is_none_or(|n| n.starts_with('.'));
        let link = std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(true);
        if hidden || link {
            continue;
        }
        if p.is_dir() {
            folder_files(&p, out, depth + 1);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

/// Ganzen Ordner verarbeiten: gleiche Struktur, Datei- und Ordnernamen werden mit ersetzt.
/// Nicht unterstützte Dateien (Bilder, Programme …) werden nicht mitkopiert, damit nichts ungeprüft hinausgeht.
fn process_folder(shared: &SharedRef, dir: &Path, forced: Option<Mode>) -> Result<(PathBuf, usize, Mode, String), String> {
    let mut all = Vec::new();
    folder_files(dir, &mut all, 0);
    let (ok_files, skipped): (Vec<PathBuf>, Vec<PathBuf>) = all.into_iter().partition(|p| supported(p));
    if ok_files.is_empty() {
        return Err(if skipped.is_empty() { "Ordner ist leer".into() } else { format!("Ordner enthält keine unterstützten Dateien ({} übersprungen)", skipped.len()) });
    }
    // Richtung: enthält eine Datei Platzhalter, wird der ganze Ordner wiederhergestellt
    let mode = match forced {
        Some(m) => m,
        None => {
            let sh = shared.lock().unwrap();
            let restore = sh.vault.len() > 0
                && ok_files.iter().take(40).any(|p| {
                    let e = ext_of(p);
                    let t = if ["docx", "xlsx", "pptx"].contains(&e.as_str()) {
                        ooxml_text(p, 400_000)
                    } else if TEXT_EXT.contains(&e.as_str()) {
                        read_text_lossy(p).ok()
                    } else {
                        None
                    };
                    t.is_some_and(|t| sh.vault.has_tokens(&t))
                });
            if restore { Mode::Restore } else { Mode::Anonymize }
        }
    };
    let folder_name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("Ordner").to_string();
    let root = {
        let mut sh = shared.lock().unwrap();
        let base = transform_name(&mut sh, &folder_name, mode);
        let (parent, suffix) = match mode {
            Mode::Anonymize => (out_anon(), "anonym"),
            Mode::Restore => (out_restored(), "original"),
        };
        let mut p = parent.join(format!("{base} ({suffix})"));
        let mut i = 2;
        while p.exists() {
            p = parent.join(format!("{base} ({suffix} {i})"));
            i += 1;
        }
        p
    };
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let mut total = 0;
    let mut done = 0;
    let mut failed: Vec<String> = Vec::new();
    for f in &ok_files {
        let rel = f.parent().and_then(|p| p.strip_prefix(dir).ok()).map(|p| p.to_path_buf()).unwrap_or_default();
        let mut out_dir = root.clone();
        {
            let mut sh = shared.lock().unwrap();
            for comp in rel.components() {
                let c = comp.as_os_str().to_string_lossy().into_owned();
                out_dir.push(transform_name(&mut sh, &c, mode));
            }
        }
        match process_one(shared, f, Some(mode), Some(&out_dir)) {
            Ok((_, n, _, _)) => {
                total += n;
                done += 1;
            }
            Err(e) => failed.push(format!("{}: {e}", f.file_name().and_then(|s| s.to_str()).unwrap_or("?"))),
        }
    }
    let mut note = format!("Ordner mit {}", plural(done, "Datei", "Dateien"));
    if !skipped.is_empty() {
        note.push_str(&format!(", {} nicht mitkopiert (Bilder u. a.)", skipped.len()));
    }
    if !failed.is_empty() {
        note.push_str(&format!(", {} mit Fehler", failed.len()));
        let mut sh = shared.lock().unwrap();
        for f in failed.iter().take(5) {
            sh.log(LogKind::Warn, format!("Ordner {folder_name}: {f}"));
        }
    }
    Ok((root, total, mode, note))
}

/// Excel: Tabellen als Zeilen mit Tab-getrennten Zellen, damit Spalten wie "Vorname" erkannt werden.
fn xlsx_grid(parts: &[(String, Vec<u8>)]) -> String {
    fn inner_texts(xml: &str) -> String {
        let mut out = String::new();
        let mut pos = 0;
        while let Some(i) = xml[pos..].find("<t").map(|i| i + pos) {
            let after = xml.as_bytes().get(i + 2).copied();
            let Some(gt) = xml[i..].find('>').map(|g| g + i) else { break };
            if !(after == Some(b'>') || after == Some(b' ')) || xml[..gt].ends_with('/') {
                pos = gt + 1;
                continue;
            }
            let Some(end) = xml[gt..].find("</t>").map(|e| e + gt) else { break };
            out.push_str(&unescape_xml(&xml[gt + 1..end]));
            pos = end + 4;
        }
        out
    }
    fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
        let a = s.find(open)? + open.len();
        let a = a + s[a..].find('>')? + 1;
        let b = a + s[a..].find(close)?;
        Some(&s[a..b])
    }
    fn col_index(r: &str) -> usize {
        let mut n = 0usize;
        for ch in r.chars().take_while(|c| c.is_ascii_alphabetic()) {
            n = n * 26 + (ch.to_ascii_uppercase() as usize - 'A' as usize + 1);
        }
        n.saturating_sub(1)
    }
    let shared: Vec<String> = parts
        .iter()
        .find(|(n, _)| n == "xl/sharedStrings.xml")
        .map(|(_, b)| String::from_utf8_lossy(b).split("<si>").skip(1).map(|si| inner_texts(si.split("</si>").next().unwrap_or(""))).collect())
        .unwrap_or_default();
    let mut grid = String::new();
    for (name, data) in parts {
        if !(name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml")) {
            continue;
        }
        let xml = String::from_utf8_lossy(data);
        for row in xml.split("<row").skip(1) {
            let row = row.split("</row>").next().unwrap_or("");
            let mut cells: Vec<String> = Vec::new();
            for c in row.split("<c ").skip(1) {
                let head = &c[..c.find('>').unwrap_or(c.len())];
                let attr = |k: &str| head.split(&format!("{k}=\"")).nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
                let col = col_index(&attr("r"));
                let body = if head.ends_with('/') { "" } else { c.split("</c>").next().unwrap_or("") };
                let value = match attr("t").as_str() {
                    "s" => between(body, "<v", "</v>").and_then(|v| v.trim().parse::<usize>().ok()).and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                    "inlineStr" => inner_texts(body),
                    _ => between(body, "<v", "</v>").map(unescape_xml).unwrap_or_default(),
                };
                if col < 2000 {
                    while cells.len() < col {
                        cells.push(String::new());
                    }
                    cells.push(value.replace(['\t', '\n', '\r'], " "));
                }
            }
            grid.push_str(&cells.join("\t"));
            grid.push('\n');
        }
        grid.push('\n');
    }
    grid
}

/// Eine einzelne Datei; `out_dir` = Zielordner innerhalb eines verarbeiteten Ordners.
fn process_one(shared: &SharedRef, path: &Path, forced: Option<Mode>, out_dir: Option<&Path>) -> Result<(PathBuf, usize, Mode, String), String> {
    let ext = ext_of(path);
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
            let dest = output_name(&mut sh, path, mode, None, out_dir);
            std::fs::write(&dest, out).map_err(|e| e.to_string())?;
            Ok((dest, reps.len(), mode, String::new()))
        } else if ["docx", "xlsx", "pptx"].contains(&ext.as_str()) {
            let needs_text = {
                let sh = shared.lock().unwrap();
                !sh.settings.file_only_terms && forced != Some(Mode::Restore) && sh.llm_ready().is_some()
            };
            if needs_text && let Some(t) = ooxml_plain(path) {
                local_ai_hints(shared, &t, forced);
            }
            process_ooxml(shared, path, &ext, forced, out_dir)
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
            let dest = output_name(&mut sh, path, mode, Some("txt"), out_dir);
            std::fs::write(&dest, out).map_err(|e| e.to_string())?;
            Ok((dest, reps.len(), mode, "PDF als Text (Layout entfällt)".into()))
        } else {
            Err(format!("Dateityp .{ext} wird nicht unterstützt"))
        }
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
fn rewrite_xml(xml: &str, text_tag: &str, para_end: &str, sep: &str, mut f: impl FnMut(&str) -> Vec<Replacement>) -> (String, usize) {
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
            joined.push_str(sep);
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

fn process_ooxml(shared: &SharedRef, path: &Path, ext: &str, forced: Option<Mode>, out_dir: Option<&Path>) -> Result<(PathBuf, usize, Mode, String), String> {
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
    // Excel: Zellen einzeln prüfen (Leerzeile dazwischen), damit Listenregeln nicht über
    // fremde Zellen greifen; Personen-Spalten werden über die echte Tabelle erkannt.
    let sep = if ext == "xlsx" { "\n\n" } else { "\n" };
    let table_names: Vec<(String, Kind)> = if ext == "xlsx" && mode == Mode::Anonymize && !sh.settings.file_only_terms {
        let grid = xlsx_grid(&parts);
        let mut v: Vec<(String, Kind)> = sh.analyze(&grid).into_iter().filter(|sp| sp.kind == Kind::Name).map(|sp| (grid[sp.start..sp.end].to_string(), Kind::Name)).collect();
        v.sort();
        v.dedup();
        v
    } else {
        Vec::new()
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
            let (new, n) = rewrite_xml(&xml, text_tag, pe, sep, |t| compute_with(&mut sh, t, mode, &table_names));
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
    let dest = output_name(&mut sh, path, mode, None, out_dir);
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

/// Grösse einer Datei bzw. aller Dateien eines Ordners (zum Erkennen laufender Kopien).
fn tree_size(p: &Path) -> (u64, usize) {
    if p.is_dir() {
        let mut v = Vec::new();
        folder_files(p, &mut v, 0);
        (v.iter().map(|f| std::fs::metadata(f).map(|m| m.len()).unwrap_or(0)).sum(), v.len())
    } else {
        (std::fs::metadata(p).map(|m| m.len()).unwrap_or(u64::MAX), 1)
    }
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
            if name.starts_with('.') || !(p.is_file() || p.is_dir()) {
                continue;
            }
            // Warten, bis die Datei (bzw. der ganze Ordner) fertig kopiert ist
            let size1 = tree_size(&p);
            std::thread::sleep(Duration::from_millis(if p.is_dir() { 900 } else { 300 }));
            let size2 = tree_size(&p);
            if size1 != size2 {
                continue;
            }
            if p.is_dir() || supported(&p) {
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
        crate::core::TEST_DROP_ROOT.with(|root| *root.borrow_mut() = Some(tmp.join("home")));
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
    /// Kleine Excel-Datei: jede Tabelle als Liste von Zeilen.
    fn make_xlsx(path: &Path, sheets: &[&[&[&str]]]) {
        let mut strings: Vec<String> = Vec::new();
        let mut sheet_xml: Vec<String> = Vec::new();
        for rows in sheets {
            let mut x = String::from(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData>"#);
            for (ri, row) in rows.iter().enumerate() {
                x.push_str(&format!(r#"<row r="{}">"#, ri + 1));
                for (ci, v) in row.iter().enumerate() {
                    let col = (b'A' + ci as u8) as char;
                    let idx = strings.iter().position(|s| s == v).unwrap_or_else(|| {
                        strings.push(v.to_string());
                        strings.len() - 1
                    });
                    x.push_str(&format!(r#"<c r="{col}{}" t="s"><v>{idx}</v></c>"#, ri + 1));
                }
                x.push_str("</row>");
            }
            x.push_str("</sheetData></worksheet>");
            sheet_xml.push(x);
        }
        let sst: String = strings.iter().map(|s| format!("<si><t>{}</t></si>", escape_xml(s))).collect();
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("xl/sharedStrings.xml", o).unwrap();
        w.write_all(format!(r#"<?xml version="1.0" encoding="UTF-8"?><sst>{sst}</sst>"#).as_bytes()).unwrap();
        for (i, x) in sheet_xml.iter().enumerate() {
            w.start_file(format!("xl/worksheets/sheet{}.xml", i + 1), o).unwrap();
            w.write_all(x.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }

    fn sst_of(path: &Path) -> String {
        let f = std::fs::File::open(path).unwrap();
        let mut z = zip::ZipArchive::new(f).unwrap();
        let mut s = String::new();
        z.by_name("xl/sharedStrings.xml").unwrap().read_to_string(&mut s).unwrap();
        s
    }

    fn fresh(tag: &str) -> PathBuf {
        let tmp = std::env::temp_dir().join(format!("tarnkappe-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        tmp
    }

    #[test]
    fn xlsx_keeps_facts_but_hides_people() {
        let tmp = fresh("xlsx");
        crate::core::TEST_DROP_ROOT.with(|root| *root.borrow_mut() = Some(tmp.join("home")));
        let x = tmp.join("Kraftwerke.xlsx");
        let plants: &[&[&str]] = &[
            &["Country", "Name", "Type", "Model"],
            &["Argentina", "Atucha", "PHWR", "Siemens-KWU"],
            &["Belgium", "Doel", "PWR", "Framatome"],
            &["Kanada", "Bruce", "PHWR", "CANDU"],
            &["Kanada", "Point Lepreau", "PHWR", "CANDU"],
            &["Frankreich", "Belleville", "PWR", "Latitude"],
        ];
        let people: &[&[&str]] = &[&["Vorname", "Nachname", "Rolle"], &["Anna", "Schneider", "Leitung"], &["Peter", "Brunner", "Technik"]];
        make_xlsx(&x, &[plants, people]);
        let shared = Arc::new(Mutex::new(Shared::new(AppSettings::default(), false)));
        let job = process(&shared, &x, None);
        assert!(job.ok, "{}", job.note);
        let out = sst_of(job.output.as_ref().unwrap());
        println!("{out}");
        for keep in ["Argentina", "Atucha", "Belgium", "Doel", "Bruce", "Point Lepreau", "Frankreich", "Belleville", "Latitude", "Country", "Leitung"] {
            assert!(out.contains(&format!("<t>{keep}</t>")), "fälschlich ersetzt: {keep}");
        }
        for gone in ["Anna", "Schneider", "Peter", "Brunner"] {
            assert!(!out.contains(&format!("<t>{gone}</t>")), "noch drin: {gone}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn only_listed_terms_and_folders() {
        let tmp = fresh("terms");
        crate::core::TEST_DROP_ROOT.with(|root| *root.borrow_mut() = Some(tmp.join("home")));
        let mut st = AppSettings::default();
        st.file_only_terms = true;
        st.file_terms = "Alfred, Projekt Phoenix".into();
        let shared = Arc::new(Mutex::new(Shared::new(st, false)));
        // Ordner "Alfred" mit Unterordner, Excel, Text und einem Bild
        let dir = tmp.join("Alfred");
        std::fs::create_dir_all(dir.join("Alfred Notizen")).unwrap();
        make_xlsx(&dir.join("1-ALFRED-liste.xlsx"), &[&[&["Country", "Name"], &["Argentina", "Atucha"], &["Kontakt", "Alfred Meier"]]]);
        std::fs::write(dir.join("Alfred Notizen").join("brief.txt"), "Hallo Alfred, Anna Schneider kommt zum Projekt Phoenix.").unwrap();
        std::fs::write(dir.join("foto.png"), [0u8, 1, 2]).unwrap();
        std::fs::write(dir.join(".DS_Store"), "x").unwrap();
        let job = process(&shared, &dir, None);
        assert!(job.ok, "{}", job.note);
        let root = job.output.clone().unwrap();
        assert!(root.is_dir());
        let root_name = root.file_name().unwrap().to_str().unwrap().to_string();
        assert!(!root_name.to_lowercase().contains("alfred"), "{root_name}");
        let mut files = Vec::new();
        folder_files(&root, &mut files, 0);
        println!("{} · {:?}", job.note, files);
        assert_eq!(files.len(), 2, "Bild wird nicht mitkopiert");
        assert!(job.note.contains("1 nicht mitkopiert"));
        for f in &files {
            assert!(!f.strip_prefix(&root).unwrap().to_string_lossy().to_lowercase().contains("alfred"), "{}", f.display());
        }
        let xl = files.iter().find(|f| ext_of(f) == "xlsx").unwrap();
        let sst = sst_of(xl);
        assert!(sst.contains("<t>Argentina</t>") && sst.contains("<t>Atucha</t>") && !sst.contains("Alfred"), "{sst}");
        let txt = std::fs::read_to_string(files.iter().find(|f| ext_of(f) == "txt").unwrap()).unwrap();
        assert!(txt.contains("Anna Schneider"), "nur Begriffe, keine Automatik: {txt}");
        assert!(!txt.contains("Alfred") && !txt.contains("Phoenix"), "{txt}");
        // Zurück: Ordner mit Platzhaltern wird wiederhergestellt
        shared.lock().unwrap().settings.file_only_terms = false;
        let back = process(&shared, &root, None);
        assert!(back.ok, "{}", back.note);
        assert_eq!(back.mode, Mode::Restore);
        let mut bf = Vec::new();
        folder_files(back.output.as_ref().unwrap(), &mut bf, 0);
        let t2 = std::fs::read_to_string(bf.iter().find(|f| ext_of(f) == "txt").unwrap()).unwrap();
        assert!(t2.contains("Hallo Alfred") && t2.contains("Projekt Phoenix"), "{t2}");
        assert!(bf.iter().any(|f| f.to_string_lossy().contains("ALFRED") || f.to_string_lossy().contains("Alfred")));
        let _ = std::fs::remove_dir_all(&tmp);
    }
    /// Manuell: TARNKAPPE_REAL_XLSX=<Datei> cargo test real_xlsx -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_xlsx() {
        let Ok(src) = std::env::var("TARNKAPPE_REAL_XLSX") else { return };
        let tmp = fresh("real");
        crate::core::TEST_DROP_ROOT.with(|root| *root.borrow_mut() = Some(tmp.join("home")));
        let copy = tmp.join(Path::new(&src).file_name().unwrap());
        std::fs::copy(&src, &copy).unwrap();
        for only in [false, true] {
            let mut st = AppSettings::default();
            st.file_only_terms = only;
            st.file_terms = "Alfred".into();
            let shared = Arc::new(Mutex::new(Shared::new(st, false)));
            let job = process(&shared, &copy, None);
            let out = job.output.clone().unwrap();
            let sst = sst_of(&out);
            let tokens = regex::Regex::new(r"\[[A-Z_]+_\d+[A-Z_]*\]").unwrap();
            let found: Vec<&str> = tokens.find_iter(&sst).map(|m| m.as_str()).collect();
            println!("nur Begriffe={only}: {} · Datei {} · Platzhalter {:?}", job.note, out.file_name().unwrap().to_string_lossy(), &found[..found.len().min(10)]);
            for e in shared.lock().unwrap().vault.entries() { println!("  {} = {}", e.token, e.original); }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
