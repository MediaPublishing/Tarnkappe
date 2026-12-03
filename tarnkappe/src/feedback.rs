//! Feedback: per E-Mail oder als GitHub-Issue, mit Vorschau. Es wird nie Inhalt der
//! Zwischenablage, keine Zuordnung und kein Dateiname mitgeschickt.

use crate::updater::{APP_NAME, REPO_URL};

pub const FEEDBACK_EMAIL: &str = "info@etraininghq.com";
pub const CONTRIBUTING_URL: &str = "https://github.com/MediaPublishing/Tarnkappe/blob/main/CONTRIBUTING.md";
const MAX_BODY: usize = 1800;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FeedbackKind {
    #[default]
    Bug,
    Idea,
    Question,
}

impl FeedbackKind {
    pub fn label(self) -> &'static str {
        match self {
            FeedbackKind::Bug => "Fehler",
            FeedbackKind::Idea => "Idee",
            FeedbackKind::Question => "Frage",
        }
    }
    fn github_label(self) -> &'static str {
        match self {
            FeedbackKind::Bug => "bug",
            FeedbackKind::Idea => "enhancement",
            FeedbackKind::Question => "question",
        }
    }
}

#[derive(Clone, Default)]
pub struct Draft {
    pub kind: FeedbackKind,
    pub title: String,
    pub description: String,
    pub include_tech: bool,
}

/// Technische Angaben ohne persönliche Daten.
#[derive(Clone, Debug)]
pub struct Tech {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub protection: bool,
    pub paste_guard: String,
    pub rules: usize,
    pub local_ai: bool,
}

impl Tech {
    pub fn lines(&self) -> Vec<String> {
        vec![
            format!("Version: {} {}", APP_NAME, self.version),
            format!("System: {} ({})", self.os, self.arch),
            format!("Schutz: {}", if self.protection { "an" } else { "pausiert" }),
            format!("Sicheres Einfügen: {}", self.paste_guard),
            format!("Eigene App-Regeln: {}", self.rules),
            format!("Lokale KI: {}", if self.local_ai { "an" } else { "aus" }),
        ]
    }
}

pub fn os_version() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(o) = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output() {
            let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !v.is_empty() {
                return format!("macOS {v}");
            }
        }
        "macOS".into()
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::consts::OS.into()
    }
}

impl Draft {
    pub fn is_ready(&self) -> bool {
        self.title.trim().chars().count() >= 3 && self.description.trim().chars().count() >= 10
    }

    /// Text, der gesendet wird (auch für die Vorschau).
    pub fn body(&self, tech: Option<&Tech>) -> String {
        let mut b = self.description.trim().to_string();
        if b.chars().count() > MAX_BODY {
            b = b.chars().take(MAX_BODY - 1).collect();
            b.push('…');
        }
        if let (true, Some(t)) = (self.include_tech, tech) {
            b.push_str("\n\n---\nTechnische Angaben:\n");
            b.push_str(&t.lines().join("\n"));
        }
        b
    }

    pub fn subject(&self) -> String {
        format!("[{APP_NAME} {}] {}", self.kind.label(), self.title.trim())
    }

    pub fn mailto_url(&self, tech: Option<&Tech>) -> String {
        format!("mailto:{FEEDBACK_EMAIL}?subject={}&body={}", enc(&self.subject()), enc(&self.body(tech)))
    }

    /// Öffentliches GitHub-Issue, vorausgefüllt.
    pub fn github_issue_url(&self, tech: Option<&Tech>) -> String {
        let mut u = url::Url::parse(&format!("{REPO_URL}/issues/new")).expect("feste Adresse");
        u.query_pairs_mut()
            .append_pair("title", &format!("[{}] {}", self.kind.label(), self.title.trim()))
            .append_pair("body", &self.body(tech))
            .append_pair("labels", self.kind.github_label());
        u.to_string()
    }
}

fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Adresse mit dem Standardprogramm öffnen (Mail-App, Browser).
pub fn open(target: &str) -> Result<(), String> {
    if !(target.starts_with("mailto:") || target.starts_with("https://")) {
        return Err("Ungültige Adresse".into());
    }
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("/usr/bin/open").arg(target).status();
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", target]).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(target).status();
    match r {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err(if target.starts_with("mailto:") { "Kein E-Mail-Programm eingerichtet".into() } else { "Konnte nicht geöffnet werden".into() }),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tech() -> Tech {
        Tech { version: "0.2.0".into(), os: "macOS 15.1".into(), arch: "aarch64".into(), protection: true, paste_guard: "aktiv".into(), rules: 8, local_ai: false }
    }

    #[test]
    fn mail_and_issue_links() {
        let d = Draft { kind: FeedbackKind::Bug, title: "Einfügen in Slack".into(), description: "Platzhalter kommen in Slack an & bleiben.".into(), include_tech: true };
        assert!(d.is_ready());
        let m = d.mailto_url(Some(&tech()));
        assert!(m.starts_with("mailto:info@etraininghq.com?subject=%5BTarnkappe%20Fehler%5D%20Einf"));
        assert!(m.contains("%26") && m.contains("Version%3A%20Tarnkappe%200.2.0"));
        let g = d.github_issue_url(Some(&tech()));
        assert!(g.starts_with("https://github.com/MediaPublishing/Tarnkappe/issues/new?title="));
        assert!(g.contains("labels=bug"));
        let no_tech = Draft { include_tech: false, ..d.clone() };
        assert!(!no_tech.body(Some(&tech())).contains("Version"));
        assert!(!Draft::default().is_ready());
        assert!(open("file:///etc/passwd").is_err());
    }
}
