//! Schnellaktion im Finder: Rechtsklick auf eine Datei → »Mit Tarnkappe anonymisieren«.
//! Der Text der Datei kommt anonymisiert in die Zwischenablage. Wie bei jeder Kopie gilt danach
//! die gewohnte Automatik: in KI-Apps die Fassung mit Platzhaltern, in anderen Apps die Originale.
//!
//! Die Schnellaktion ist ein kleiner Automator-Arbeitsablauf in ~/Library/Services. Er legt pro
//! Datei einen Auftrag (nur den Dateipfad) in einen Ordner, den die laufende App abholt, und
//! startet Tarnkappe bei Bedarf im Hintergrund. Es wird nichts ins Netz geschickt.

use crate::core::{LogKind, SharedRef, plural};
use crate::files::{self, FileJob, Mode};
use crate::platform::{self, Snapshot};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const MENU_TITLE: &str = "Mit Tarnkappe anonymisieren";
const BUNDLE_ID: &str = "ch.tarnkappe.app";

/// Ordner für Aufträge aus dem Finder.
pub fn requests_dir() -> PathBuf {
    crate::core::data_dir().join("Schnellaktion")
}

fn services_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library").join("Services"))
}

pub fn workflow_path() -> Option<PathBuf> {
    services_dir().map(|d| d.join(format!("{MENU_TITLE}.workflow")))
}

pub fn installed() -> bool {
    workflow_path().is_some_and(|p| p.join("Contents").join("document.wflow").exists())
}

/// Für die Shell in doppelte Anführungszeichen setzen.
fn sh_quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '\\' | '$' | '`') {
            o.push('\\');
        }
        o.push(c);
    }
    o.push('"');
    o
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Das Skript der Schnellaktion: je Datei ein Auftrag, dann Tarnkappe (im Hintergrund) starten.
pub fn script(req_dir: &Path) -> String {
    format!(
        "d={}\nmkdir -p \"$d\"\nfor f in \"$@\"; do\n  t=\"$d/$(/usr/bin/uuidgen)\"\n  printf '%s' \"$f\" > \"$t.tmp\" && mv \"$t.tmp\" \"$t.req\"\ndone\nopen -g -b {BUNDLE_ID} --args --background || open -g -a Tarnkappe --args --background\n",
        sh_quote(&req_dir.to_string_lossy())
    )
}

fn info_plist() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>NSServices</key>
	<array>
		<dict>
			<key>NSBackgroundColorName</key>
			<string>background</string>
			<key>NSIconName</key>
			<string>NSActionTemplate</string>
			<key>NSMenuItem</key>
			<dict>
				<key>default</key>
				<string>{}</string>
			</dict>
			<key>NSMessage</key>
			<string>runWorkflowAsService</string>
			<key>NSRequiredContext</key>
			<dict>
				<key>NSApplicationIdentifier</key>
				<string>com.apple.finder</string>
			</dict>
			<key>NSSendFileTypes</key>
			<array>
				<string>public.item</string>
			</array>
		</dict>
	</array>
</dict>
</plist>
"#,
        xml_escape(MENU_TITLE)
    )
}

fn arg(i: u32, name: &str, default: &str) -> String {
    format!(
        "<key>{i}</key><dict><key>default value</key>{default}<key>name</key><string>{name}</string><key>required</key><string>0</string><key>type</key><string>0</string><key>uuid</key><string>{i}</string></dict>"
    )
}

fn document_wflow(script: &str) -> String {
    let args = [
        arg(0, "inputMethod", "<integer>0</integer>"),
        arg(1, "CheckedForUserDefaultShell", "<false/>"),
        arg(2, "source", "<string></string>"),
        arg(3, "COMMAND_STRING", "<string></string>"),
        arg(4, "shell", "<string>/bin/sh</string>"),
    ]
    .join("");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>AMApplicationBuild</key><string>534</string>
	<key>AMApplicationVersion</key><string>2.10</string>
	<key>AMDocumentVersion</key><string>2</string>
	<key>actions</key>
	<array>
		<dict>
			<key>action</key>
			<dict>
				<key>AMAccepts</key><dict><key>Container</key><string>List</string><key>Optional</key><true/><key>Types</key><array><string>com.apple.cocoa.string</string></array></dict>
				<key>AMActionVersion</key><string>2.0.3</string>
				<key>AMApplication</key><array><string>Automator</string></array>
				<key>AMParameterProperties</key><dict><key>COMMAND_STRING</key><dict/><key>CheckedForUserDefaultShell</key><dict/><key>inputMethod</key><dict/><key>shell</key><dict/><key>source</key><dict/></dict>
				<key>AMProvides</key><dict><key>Container</key><string>List</string><key>Types</key><array><string>com.apple.cocoa.string</string></array></dict>
				<key>ActionBundlePath</key><string>/System/Library/Automator/Run Shell Script.action</string>
				<key>ActionName</key><string>Run Shell Script</string>
				<key>ActionParameters</key>
				<dict>
					<key>COMMAND_STRING</key><string>{}</string>
					<key>CheckedForUserDefaultShell</key><true/>
					<key>inputMethod</key><integer>1</integer>
					<key>shell</key><string>/bin/zsh</string>
					<key>source</key><string></string>
				</dict>
				<key>BundleIdentifier</key><string>com.apple.RunShellScript</string>
				<key>CFBundleVersion</key><string>2.0.3</string>
				<key>CanShowSelectedItemsWhenRun</key><false/>
				<key>CanShowWhenRun</key><true/>
				<key>Category</key><array><string>AMCategoryUtilities</string></array>
				<key>Class Name</key><string>RunShellScriptAction</string>
				<key>InputUUID</key><string>5B0C8E1A-7C1D-4E52-9A0B-2D3F4A5B6C71</string>
				<key>Keywords</key><array><string>Shell</string><string>Script</string><string>Command</string><string>Run</string><string>Unix</string></array>
				<key>OutputUUID</key><string>5B0C8E1A-7C1D-4E52-9A0B-2D3F4A5B6C72</string>
				<key>UUID</key><string>5B0C8E1A-7C1D-4E52-9A0B-2D3F4A5B6C73</string>
				<key>UnlocalizedApplications</key><array><string>Automator</string></array>
				<key>arguments</key><dict>{args}</dict>
				<key>conversionLabel</key><integer>0</integer>
				<key>isViewVisible</key><integer>1</integer>
				<key>location</key><string>309.000000:305.000000</string>
				<key>nibPath</key><string>/System/Library/Automator/Run Shell Script.action/Contents/Resources/Base.lproj/main.nib</string>
			</dict>
			<key>isViewVisible</key><integer>1</integer>
		</dict>
	</array>
	<key>connectors</key><dict/>
	<key>workflowMetaData</key>
	<dict>
		<key>applicationBundleIDsByPath</key><dict/>
		<key>applicationPaths</key><array/>
		<key>inputTypeIdentifier</key><string>com.apple.Automator.fileSystemObject</string>
		<key>outputTypeIdentifier</key><string>com.apple.Automator.nothing</string>
		<key>presentationMode</key><integer>15</integer>
		<key>processesInput</key><false/>
		<key>serviceApplicationBundleID</key><string>com.apple.finder</string>
		<key>serviceApplicationPath</key><string>/System/Library/CoreServices/Finder.app</string>
		<key>serviceInputTypeIdentifier</key><string>com.apple.Automator.fileSystemObject</string>
		<key>serviceOutputTypeIdentifier</key><string>com.apple.Automator.nothing</string>
		<key>serviceProcessesInput</key><false/>
		<key>systemImageName</key><string>NSActionTemplate</string>
		<key>useAutomaticInputType</key><false/>
		<key>workflowTypeIdentifier</key><string>com.apple.Automator.servicesMenu</string>
	</dict>
</dict>
</plist>
"#,
        xml_escape(script)
    )
}

/// Schreibt den Arbeitsablauf nach `dest` (…/Name.workflow).
pub fn write_workflow(dest: &Path, req_dir: &Path) -> std::io::Result<()> {
    let c = dest.join("Contents");
    std::fs::create_dir_all(&c)?;
    std::fs::write(c.join("Info.plist"), info_plist())?;
    std::fs::write(c.join("document.wflow"), document_wflow(&script(req_dir)))?;
    Ok(())
}

fn refresh_services() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/System/Library/CoreServices/pbs").arg("-update").status();
}

/// Schnellaktion im Finder einrichten.
pub fn install() -> Result<(), String> {
    let dest = workflow_path().ok_or("Benutzerordner nicht gefunden")?;
    let _ = std::fs::create_dir_all(requests_dir());
    write_workflow(&dest, &requests_dir()).map_err(|e| e.to_string())?;
    refresh_services();
    Ok(())
}

/// Schnellaktion entfernen (landet im Papierkorb).
pub fn uninstall() -> Result<(), String> {
    let dest = workflow_path().ok_or("Benutzerordner nicht gefunden")?;
    if !dest.exists() {
        return Ok(());
    }
    let trash = dirs::home_dir().ok_or("Benutzerordner nicht gefunden")?.join(".Trash");
    let mut target = trash.join(dest.file_name().unwrap_or_default());
    let mut i = 2;
    while target.exists() {
        target = trash.join(format!("{MENU_TITLE} {i}.workflow"));
        i += 1;
    }
    std::fs::rename(&dest, &target).map_err(|e| e.to_string())?;
    refresh_services();
    Ok(())
}

/// Text einer Datei anonymisieren und in die Zwischenablage legen. Gibt die Zahl der Werte zurück.
pub fn handle(shared: &SharedRef, path: &Path) -> Result<usize, String> {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
    let res = (|| {
        if !path.is_file() {
            return Err("Datei nicht gefunden".to_string());
        }
        if !files::text_extractable(path) {
            return Err(format!("Dateityp .{} wird nicht unterstützt", path.extension().and_then(|e| e.to_str()).unwrap_or("?")));
        }
        files::extract_text(path)
    })();
    let mut sh = shared.lock().unwrap();
    let mut job = FileJob { at: SystemTime::now(), name: name.clone(), output: None, mode: Mode::Anonymize, count: 0, note: String::new(), ok: false };
    let out = match res {
        Ok(text) => {
            let m = sh.mask_text(&text);
            let n = m.reps.len();
            let summary = m.kinds_summary();
            // Nur die anonymisierte Fassung kommt in die Zwischenablage (auch Verlaufs-Apps sehen nur sie).
            platform::write(&Snapshot::plain(&m.text), false);
            job.ok = true;
            job.count = n;
            job.note = "Schnellaktion: Text in der Zwischenablage".into();
            sh.stats.files += 1;
            sh.stats.masked += 1;
            sh.stats.values += n as u32;
            let detail = if n == 0 { "keine persönlichen Daten gefunden".to_string() } else { format!("{} anonymisiert ({summary})", plural(n, "Wert", "Werte")) };
            sh.log(LogKind::Masked, format!("Schnellaktion {name}: {detail}"));
            Ok(n)
        }
        Err(e) => {
            job.note = e.clone();
            sh.log(LogKind::Warn, format!("Schnellaktion {name}: {e}"));
            Err(e)
        }
    };
    sh.files.insert(0, job);
    sh.files.truncate(100);
    sh.repaint();
    out
}

fn notify(text: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv", "-e", "display notification (item 1 of argv) with title \"Tarnkappe\"", "-e", "end run", text])
        .status();
}

/// Holt Aufträge aus dem Finder ab (läuft im Hintergrund).
pub fn watch_loop(shared: SharedRef) {
    if !shared.lock().unwrap().live {
        return;
    }
    let dir = requests_dir();
    loop {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut reqs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "req")).collect();
            reqs.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
            for r in reqs {
                let target = std::fs::read_to_string(&r).unwrap_or_default();
                let _ = std::fs::remove_file(&r);
                let target = target.trim_end_matches(['\n', '\r']);
                if target.is_empty() {
                    continue;
                }
                let name = Path::new(target).file_name().and_then(|s| s.to_str()).unwrap_or("Datei").to_string();
                match handle(&shared, Path::new(target)) {
                    Ok(0) => notify(&format!("{name}: Text in der Zwischenablage, keine persönlichen Daten gefunden.")),
                    Ok(n) => notify(&format!("{name}: {} anonymisiert. Text liegt in der Zwischenablage.", plural(n, "Wert", "Werte"))),
                    Err(e) => notify(&format!("{name}: {e}")),
                }
            }
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::core::{AppSettings, Shared};
    use std::sync::{Arc, Mutex};

    #[test]
    fn workflow_is_valid_and_quotes_paths() {
        let tmp = std::env::temp_dir().join(format!("tk-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let req = tmp.join("Application Support/Tar\"n $kappe");
        let wf = tmp.join(format!("{MENU_TITLE}.workflow"));
        write_workflow(&wf, &req).unwrap();
        for f in ["Info.plist", "document.wflow"] {
            let ok = std::process::Command::new("/usr/bin/plutil").arg("-lint").arg(wf.join("Contents").join(f)).status().unwrap();
            assert!(ok.success(), "{f} ist gültig");
        }
        // Das Skript legt einen Auftrag mit dem genauen Pfad ab (Leerzeichen, Anführungszeichen, $)
        let s = script(&req).replace("open -g -b", "true || open -g -b").replace("|| open -g -a", "|| true");
        let file = "/tmp/Angebot \"Anna\" $HOME.docx";
        let st = std::process::Command::new("/bin/zsh").args(["-c", &s, "zsh", file]).status().unwrap();
        assert!(st.success());
        let reqs: Vec<_> = std::fs::read_dir(&req).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(reqs.len(), 1);
        assert_eq!(std::fs::read_to_string(&reqs[0]).unwrap(), file);
        // Optional: echter Lauf durch Automator (TARNKAPPE_AUTOMATOR=1), ohne Tarnkappe zu starten
        if std::env::var("TARNKAPPE_AUTOMATOR").is_ok() {
            let doc = wf.join("Contents/document.wflow");
            let x = std::fs::read_to_string(&doc).unwrap().replace("open -g -b", "true || open -g -b").replace("|| open -g -a", "|| true");
            std::fs::write(&doc, x).unwrap();
            std::fs::remove_file(&reqs[0]).unwrap();
            let st = std::process::Command::new("/usr/bin/automator").args(["-i", "/etc/hosts"]).arg(&wf).status().unwrap();
            assert!(st.success(), "Automator führt den Ablauf aus");
            let reqs: Vec<_> = std::fs::read_dir(&req).unwrap().flatten().map(|e| e.path()).collect();
            assert_eq!(std::fs::read_to_string(&reqs[0]).unwrap(), "/etc/hosts");
            println!("Automator-Lauf ok");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn file_text_goes_to_clipboard_anonymized() {
        let _g = crate::core::PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let shared: SharedRef = Arc::new(Mutex::new(Shared::new(AppSettings::default(), false)));
        let tmp = std::env::temp_dir().join(format!("tk-quick-doc-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let txt = tmp.join("brief.txt");
        std::fs::write(&txt, "Hallo\nAnna Muster, anna.muster@beispiel.ch, +41 79 123 45 67").unwrap();
        let docx = tmp.join("brief.docx");
        let ok = std::process::Command::new("/usr/bin/textutil").args(["-convert", "docx", "-output"]).arg(&docx).arg(&txt).status().unwrap();
        assert!(ok.success());
        for f in [&txt, &docx] {
            let n = handle(&shared, f).unwrap();
            assert!(n >= 2, "{f:?}: {n}");
            let clip = platform::read_snapshot().unwrap().text().unwrap();
            assert!(clip.contains("[EMAIL_1]") && !clip.contains("anna.muster@"), "{clip}");
        }
        // Wiederherstellen kennt die Zuordnung
        let clip = platform::read_snapshot().unwrap().text().unwrap();
        assert!(shared.lock().unwrap().vault.restore(&clip).0.contains("anna.muster@beispiel.ch"));
        assert!(handle(&shared, &tmp.join("fehlt.txt")).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
