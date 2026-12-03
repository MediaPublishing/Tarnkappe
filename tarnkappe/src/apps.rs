//! Installierte und geöffnete Programme finden, damit man Regeln per Klick anlegen kann.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct InstalledApp {
    pub name: String,
    pub bundle: String,
}

static CACHE: OnceLock<Mutex<Option<Vec<InstalledApp>>>> = OnceLock::new();

fn cache() -> &'static Mutex<Option<Vec<InstalledApp>>> {
    CACHE.get_or_init(|| Mutex::new(None))
}

/// Liste der installierten Programme (wird beim ersten Aufruf im Hintergrund gesucht).
/// `None`, solange die Suche läuft.
pub fn installed() -> Option<Vec<InstalledApp>> {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_ok() {
        std::thread::Builder::new()
            .name("app-scan".into())
            .spawn(|| {
                let list = scan();
                *cache().lock().unwrap() = Some(list);
            })
            .ok();
    }
    cache().lock().unwrap().clone()
}

fn roots() -> Vec<PathBuf> {
    let mut v = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    if let Some(h) = dirs::home_dir() {
        v.push(h.join("Applications"));
    }
    v
}

pub fn scan() -> Vec<InstalledApp> {
    let mut out: Vec<InstalledApp> = Vec::new();
    for root in roots() {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("app") {
                if let Some(a) = read_app(&p) {
                    out.push(a);
                }
            } else if p.is_dir() && root.ends_with("Applications") && !p.ends_with("Utilities") {
                // Unterordner wie /Applications/Microsoft Office
                if let Ok(sub) = std::fs::read_dir(&p) {
                    for e2 in sub.flatten() {
                        let p2 = e2.path();
                        if p2.extension().and_then(|x| x.to_str()) == Some("app") {
                            if let Some(a) = read_app(&p2) {
                                out.push(a);
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.bundle.eq_ignore_ascii_case(&b.bundle));
    out
}

/// Name und App-Kennung aus Contents/Info.plist lesen.
pub fn read_app(path: &Path) -> Option<InstalledApp> {
    let info = path.join("Contents").join("Info.plist");
    let v = plist::Value::from_file(&info).ok()?;
    let d = v.as_dictionary()?;
    let bundle = d.get("CFBundleIdentifier")?.as_string()?.to_string();
    let file_name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let name = d
        .get("CFBundleDisplayName")
        .and_then(|x| x.as_string())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or(file_name);
    Some(InstalledApp { name, bundle })
}

/// Gerade geöffnete Programme mit Fenster (Dock-Apps).
pub fn running() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
        crate::platform::with_pool(|| {
            let ws = NSWorkspace::sharedWorkspace();
            let mut v = Vec::new();
            for app in ws.runningApplications().iter() {
                if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                    continue;
                }
                let bundle = app.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default();
                let name = app.localizedName().map(|s| s.to_string()).unwrap_or_default();
                if !bundle.is_empty() && !name.is_empty() && bundle != "ch.tarnkappe.app" {
                    v.push((name, bundle));
                }
            }
            v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
            v
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn finds_installed_apps() {
        let list = super::scan();
        assert!(list.iter().any(|a| a.bundle == "com.apple.mail" || a.bundle == "com.apple.Safari"), "Mail oder Safari gefunden");
        let r = super::running();
        println!("{} installiert, {} geöffnet", list.len(), r.len());
    }
}
