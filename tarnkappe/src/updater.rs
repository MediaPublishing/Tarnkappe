//! Automatische Updates über GitHub Releases (nur macOS, installierte App).
//!
//! Sicherheit: Es werden nur HTTPS-Adressen von GitHub geladen. Vor dem Austausch werden
//! die SHA-256-Prüfsumme, die Apple-Notarisierung (Gatekeeper) und das Entwickler-Team
//! der neuen App geprüft. Es wird nie Inhalt der Zwischenablage übertragen.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

pub const APP_NAME: &str = "Tarnkappe";
pub const REPO: &str = "MediaPublishing/Tarnkappe";
pub const REPO_URL: &str = "https://github.com/MediaPublishing/Tarnkappe";
pub const RELEASES_PAGE: &str = "https://github.com/MediaPublishing/Tarnkappe/releases";
#[cfg(target_os = "macos")]
const EXPECTED_TEAM_ID: &str = "F7ZC4PZ39V";
const ALLOWED_HOSTS: &[&str] = &["api.github.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub dmg_url: Option<String>,
    pub sha256_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading(u64, Option<u64>),
    /// Neue Version liegt geprüft bereit und wird beim Neustart eingesetzt
    Ready,
    Error(String),
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let t = raw.trim().trim_start_matches(['v', 'V']);
    let core = t.split(['-', '+']).next()?;
    let mut p = core.split('.');
    Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next().unwrap_or("0").parse().ok()?))
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    matches!((parse_semver(remote), parse_semver(current)), (Some(r), Some(c)) if r > c)
}

fn allowed(raw: &str) -> Result<url::Url, String> {
    let u = url::Url::parse(raw).map_err(|_| "Ungültige Adresse".to_string())?;
    if u.scheme() != "https" {
        return Err("Nur HTTPS erlaubt".into());
    }
    match u.host_str() {
        Some(h) if ALLOWED_HOSTS.contains(&h) => Ok(u),
        _ => Err("Adresse gehört nicht zu GitHub".into()),
    }
}

/// GET mit Weiterleitungen, aber nur zu erlaubten GitHub-Adressen.
fn get(raw: &str, timeout: Duration) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(timeout)).max_redirects(0).http_status_as_error(false).build().into();
    let mut cur = allowed(raw)?;
    for _ in 0..6 {
        let resp = agent
            .get(cur.as_str())
            .header("User-Agent", &format!("{APP_NAME}/{}", current_version()))
            .call()
            .map_err(|e| format!("Netzwerkfehler: {e}"))?;
        let st = resp.status().as_u16();
        if matches!(st, 301 | 302 | 303 | 307 | 308) {
            let loc = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("Ungültige Weiterleitung")?;
            let next = cur.join(loc).map_err(|_| "Ungültige Weiterleitung".to_string())?;
            cur = allowed(next.as_str())?;
            continue;
        }
        if (200..300).contains(&st) {
            return Ok(resp);
        }
        return Err(format!("Status {st}"));
    }
    Err("Zu viele Weiterleitungen".into())
}

fn fetch(raw: &str, max: u64, timeout: Duration) -> Result<Vec<u8>, String> {
    let resp = get(raw, timeout)?;
    let mut out = Vec::new();
    resp.into_body().into_reader().take(max + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() as u64 > max {
        return Err("Antwort zu groß".into());
    }
    Ok(out)
}

pub fn parse_release_json(body: &[u8]) -> Result<ReleaseInfo, String> {
    let root: Value = serde_json::from_slice(body).map_err(|e| format!("Ungültige Release-Antwort: {e}"))?;
    let tag = root["tag_name"].as_str().ok_or("Keine Versionsangabe im Release")?;
    let mut info = ReleaseInfo {
        version: tag.trim().trim_start_matches(['v', 'V']).to_owned(),
        notes: root["body"].as_str().unwrap_or("").trim().to_owned(),
        html_url: root["html_url"].as_str().filter(|u| allowed(u).is_ok()).unwrap_or(RELEASES_PAGE).to_owned(),
        dmg_url: None,
        sha256_url: None,
    };
    for a in root["assets"].as_array().into_iter().flatten() {
        let name = a["name"].as_str().unwrap_or("");
        let link = a["browser_download_url"].as_str().unwrap_or("");
        if allowed(link).is_err() {
            continue;
        }
        if name.ends_with(".dmg") && info.dmg_url.is_none() {
            info.dmg_url = Some(link.to_owned());
        } else if name.ends_with(".dmg.sha256") && info.sha256_url.is_none() {
            info.sha256_url = Some(link.to_owned());
        }
    }
    Ok(info)
}

/// Neuere Version auf GitHub? `Ok(None)` = aktuell.
pub fn check_latest() -> Result<Option<ReleaseInfo>, String> {
    let body = fetch(&format!("https://api.github.com/repos/{REPO}/releases/latest"), 256 * 1024, Duration::from_secs(8)).map_err(|e| {
        if e.contains("404") {
            "Noch keine Version veröffentlicht.".to_string()
        } else {
            "Update-Server gerade nicht erreichbar.".to_string()
        }
    })?;
    let info = parse_release_json(&body)?;
    Ok(if is_newer(&info.version, current_version()) { Some(info) } else { None })
}

/// Pfad der installierten App (nicht aus einem DMG oder Quarantäne-Ordner).
pub fn installed_app_bundle() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let s = exe.to_string_lossy();
    if s.starts_with("/Volumes/") || s.contains("/AppTranslocation/") {
        return None;
    }
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension().and_then(|e| e.to_str()) == Some("app")).then(|| app.to_path_buf())
}

pub fn can_self_update(info: &ReleaseInfo) -> bool {
    installed_app_bundle().is_some() && info.dmg_url.is_some() && info.sha256_url.is_some()
}

fn parse_sha256_file(text: &str) -> Option<String> {
    let t = text.split_whitespace().next()?.to_ascii_lowercase();
    (t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).then_some(t)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

#[allow(dead_code)]
fn quiet_ok(cmd: &mut Command) -> bool {
    cmd.stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Laden, prüfen, neben die installierte App legen; Austausch und Neustart nach dem Beenden.
#[cfg(target_os = "macos")]
pub fn download_and_install(info: &ReleaseInfo, mut on_progress: impl FnMut(u64, Option<u64>)) -> Result<(), String> {
    use std::io::Write;
    let target = installed_app_bundle().ok_or("Automatische Updates gehen nur, wenn die App im Programme-Ordner liegt.")?;
    let dmg_url = info.dmg_url.as_deref().ok_or("Kein Mac-Installationspaket in dieser Version.")?;
    let sha_url = info.sha256_url.as_deref().ok_or("Keine Prüfsumme in dieser Version, Update abgebrochen.")?;
    let dir = crate::core::data_dir().join("updates");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dmg = dir.join(format!("{APP_NAME}-{}.dmg", info.version));

    // 1) Herunterladen
    let resp = get(dmg_url, Duration::from_secs(300))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|s| s.parse().ok());
    let mut r = resp.into_body().into_reader();
    let mut f = fs::File::create(&dmg).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        on_progress(done, total);
    }
    drop(f);

    // 2) Prüfsumme
    let expected = parse_sha256_file(&String::from_utf8_lossy(&fetch(sha_url, 4096, Duration::from_secs(15))?)).ok_or("Prüfsumme nicht lesbar.")?;
    if sha256_file(&dmg)? != expected {
        let _ = fs::remove_file(&dmg);
        return Err("Prüfsumme stimmt nicht, Update aus Sicherheitsgründen abgebrochen.".into());
    }
    // 3) Notarisierung des Pakets
    if !quiet_ok(Command::new("spctl").args(["-a", "-t", "open", "--context", "context:primary-signature"]).arg(&dmg)) {
        let _ = fs::remove_file(&dmg);
        return Err("Das Paket ist nicht von Apple notarisiert, Update abgebrochen.".into());
    }
    // 4) Einhängen, App prüfen, neben die alte kopieren
    let mnt = dir.join(format!("mount-{}", std::process::id()));
    let _ = fs::remove_dir_all(&mnt);
    fs::create_dir_all(&mnt).map_err(|e| e.to_string())?;
    if !quiet_ok(Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-quiet", "-mountpoint"]).arg(&mnt).arg(&dmg)) {
        return Err("Paket konnte nicht geöffnet werden.".into());
    }
    let staged = (|| -> Result<PathBuf, String> {
        let app = mnt.join(format!("{APP_NAME}.app"));
        if !app.is_dir() {
            return Err("App im Paket nicht gefunden.".into());
        }
        if !quiet_ok(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&app)) {
            return Err("Signatur der neuen App ungültig.".into());
        }
        let out = Command::new("codesign").args(["-dv", "--verbose=2"]).arg(&app).output().map_err(|e| e.to_string())?;
        if !String::from_utf8_lossy(&out.stderr).contains(&format!("TeamIdentifier={EXPECTED_TEAM_ID}")) {
            return Err("Die neue App stammt nicht vom erwarteten Entwickler.".into());
        }
        if !quiet_ok(Command::new("spctl").args(["-a", "-t", "exec"]).arg(&app)) {
            return Err("Gatekeeper lehnt die neue App ab.".into());
        }
        let parent = target.parent().ok_or("Installationsordner nicht gefunden.")?;
        let staged = parent.join(format!(".{APP_NAME}-update.app"));
        let _ = fs::remove_dir_all(&staged);
        if !quiet_ok(Command::new("ditto").arg(&app).arg(&staged)) {
            let _ = fs::remove_dir_all(&staged);
            return Err("Keine Schreibrechte im Programme-Ordner.".into());
        }
        Ok(staged)
    })();
    let _ = Command::new("hdiutil").args(["detach", "-quiet"]).arg(&mnt).status();
    let _ = fs::remove_dir_all(&mnt);
    let _ = fs::remove_file(&dmg);
    let staged = staged?;

    // 5) Austausch nach dem Beenden, dann neu starten (alte Version bleibt bei Fehler erhalten)
    let pid = std::process::id().to_string();
    let backup = target.with_file_name(format!(".{APP_NAME}-old.app"));
    let script = r#"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
rm -rf "$4"
if mv "$2" "$4" && mv "$3" "$2"; then rm -rf "$4"; open -n "$2"; else [ -d "$4" ] && [ ! -d "$2" ] && mv "$4" "$2"; rm -rf "$3"; fi
"#;
    Command::new("/bin/sh")
        .args(["-c", script, "updater", &pid])
        .arg(&target)
        .arg(&staged)
        .arg(&backup)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Update-Starter fehlgeschlagen: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn download_and_install(_info: &ReleaseInfo, _p: impl FnMut(u64, Option<u64>)) -> Result<(), String> {
    Err("Automatische Updates gibt es bisher nur auf dem Mac.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_release_parsing() {
        assert!(is_newer("v0.3.0", "0.2.0"));
        assert!(is_newer("0.10.0", "0.9.1"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("kaputt", "0.2.0"));
        let json = br#"{"tag_name":"v0.3.0","html_url":"https://github.com/MediaPublishing/Tarnkappe/releases/tag/v0.3.0","body":"Neu",
          "assets":[{"name":"evil.dmg","browser_download_url":"http://evil.example/x.dmg"},
                    {"name":"Tarnkappe-0.3.0.dmg","browser_download_url":"https://github.com/MediaPublishing/Tarnkappe/releases/download/v0.3.0/Tarnkappe-0.3.0.dmg"},
                    {"name":"Tarnkappe-0.3.0.dmg.sha256","browser_download_url":"https://github.com/MediaPublishing/Tarnkappe/releases/download/v0.3.0/Tarnkappe-0.3.0.dmg.sha256"}]}"#;
        let i = parse_release_json(json).unwrap();
        assert_eq!(i.version, "0.3.0");
        assert!(i.dmg_url.unwrap().ends_with("Tarnkappe-0.3.0.dmg"), "fremde Adressen werden ignoriert");
        assert!(i.sha256_url.is_some());
        assert!(allowed("https://evil.example/a").is_err());
        assert!(allowed("http://github.com/a").is_err());
        assert_eq!(parse_sha256_file("ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789  x.dmg").unwrap().len(), 64);
        assert!(parse_sha256_file("nope").is_none());
    }
}
