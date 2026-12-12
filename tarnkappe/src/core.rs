//! Gemeinsamer Zustand, Einstellungen und die Zwischenablage-Automatik.

use crate::detect::Kind;
use crate::platform::{self, FrontApp, Snapshot, T_CONCEALED, T_HTML, T_PLAIN, T_RTF};
use crate::vault::{self, Vault};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Was Tarnkappe in einer App mit der Zwischenablage macht.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppMode {
    /// Nur Platzhalter (KI-Apps)
    Ai,
    /// Platzhalter werden zu Originalen (Mail & Co.)
    #[default]
    Normal,
    /// Tarnkappe greift nicht ein
    Off,
}

impl AppMode {
    pub const ALL: [AppMode; 3] = [AppMode::Ai, AppMode::Normal, AppMode::Off];
    pub fn label(self) -> &'static str {
        match self {
            AppMode::Ai => "Anonymisieren",
            AppMode::Normal => "Originale",
            AppMode::Off => "Nicht anfassen",
        }
    }
}

fn mode_ai() -> AppMode {
    AppMode::Ai
}
fn yes() -> bool {
    true
}

/// Regel für eine App (gespeichert als `ai_apps`, damit ältere Einstellungen gültig bleiben).
#[derive(Clone, Serialize, Deserialize)]
pub struct AiApp {
    pub name: String,
    pub bundle: String,
    /// Veraltet: früher Schalter „KI-App ja/nein“, wird beim Laden in `mode` übernommen.
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "mode_ai")]
    pub mode: AppMode,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub protection_on: bool,
    pub ai_apps: Vec<AiApp>,
    pub detect_browser_tabs: bool,
    pub ai_sites: Vec<String>,
    /// Websites, auf denen Tarnkappe nie eingreift
    pub off_sites: Vec<String>,
    /// Was in Apps ohne eigene Regel passiert
    pub other_apps: AppMode,
    pub opaque_browsers_are_ai: bool,
    pub enabled_kinds: HashSet<Kind>,
    pub custom_terms: Vec<String>,
    pub allow_terms: Vec<String>,
    pub mark_transient: bool,
    pub paste_guard: bool,
    pub hotkeys: bool,
    pub forget_hours: u32,
    pub watch_folder: bool,
    /// Dateien: nur die Begriffe aus `file_terms` ersetzen statt alles Persönliche
    pub file_only_terms: bool,
    /// Dateien: Begriffe, durch Komma oder Zeile getrennt (z. B. "Alfred, Müller AG")
    pub file_terms: String,
    pub onboarded: bool,
    /// Optional: lokale KI (Ollama / LM Studio) ergänzt die Erkennung
    pub local_ai: bool,
    /// Gewähltes Modell; leer = automatisch
    pub local_ai_model: String,
    /// "system", "light" oder "dark"
    pub appearance: String,
    /// Beim Anmelden still in der Menüleiste starten
    pub launch_at_login: bool,
    /// Einmal am Tag bei GitHub nach einer neuen Version fragen
    pub auto_update: bool,
    /// Letzte Update-Prüfung (Sekunden seit 1970)
    pub last_update_check: u64,
}

impl Default for AppSettings {
    fn default() -> Self {
        let app = |n: &str, b: &str| AiApp { name: n.into(), bundle: b.into(), enabled: true, mode: AppMode::Ai };
        AppSettings {
            protection_on: true,
            ai_apps: vec![
                app("ChatGPT", "com.openai.chat"),
                app("ChatGPT (neue App)", "com.openai.codex"),
                app("Claude", "com.anthropic.claudefordesktop"),
                app("Gemini", "com.google.GeminiMacOS"),
                app("Perplexity", "ai.perplexity.macv3"),
                app("Perplexity (alt)", "ai.perplexity.mac"),
                app("Microsoft Copilot", "com.microsoft.copilot-mac"),
                app("Le Chat (Mistral)", "ai.mistral.lechat"),
            ],
            detect_browser_tabs: true,
            ai_sites: [
                "chatgpt.com", "chat.openai.com", "chat.com", "claude.ai", "gemini.google.com", "aistudio.google.com",
                "notebooklm.google.com", "perplexity.ai", "copilot.microsoft.com", "m365.cloud.microsoft", "chat.mistral.ai",
                "chat.deepseek.com", "grok.com", "poe.com", "meta.ai", "huggingface.co/chat", "you.com",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            off_sites: vec![],
            other_apps: AppMode::Normal,
            opaque_browsers_are_ai: false,
            enabled_kinds: Kind::ALL.iter().copied().filter(|k| k.default_on()).collect(),
            custom_terms: vec![],
            allow_terms: vec![],
            mark_transient: true,
            paste_guard: true,
            hotkeys: true,
            forget_hours: 12,
            watch_folder: true,
            file_only_terms: false,
            file_terms: String::new(),
            onboarded: false,
            local_ai: false,
            local_ai_model: String::new(),
            appearance: "system".into(),
            launch_at_login: true,
            auto_update: true,
            last_update_check: 0,
        }
    }
}

pub fn data_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Tarnkappe")
}

#[cfg(test)]
thread_local! {
    pub static TEST_DROP_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn drop_root() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = TEST_DROP_ROOT.with(|root| root.borrow().clone()) {
        return path;
    }
    if let Ok(p) = std::env::var("TARNKAPPE_HOME") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    dirs::home_dir().unwrap_or_else(std::env::temp_dir).join("Tarnkappe")
}

impl AppSettings {
    /// Begriffe für "Nur bestimmte Begriffe" (Dateien)
    pub fn file_term_list(&self) -> Vec<String> {
        self.file_terms.split([',', ';', '\n']).map(|t| t.trim().to_string()).filter(|t| t.chars().count() >= 2).collect()
    }

    pub fn load() -> Self {
        let mut s: AppSettings = std::fs::read_to_string(data_dir().join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        s.migrate();
        s
    }
    /// Alte Einstellungen: ausgeschaltete KI-App = normale App mit Originalen.
    pub fn migrate(&mut self) {
        for a in &mut self.ai_apps {
            if !a.enabled {
                a.enabled = true;
                if a.mode == AppMode::Ai {
                    a.mode = AppMode::Normal;
                }
            }
        }
    }
    /// Eigene Regel für eine App (nach App-Kennung)
    pub fn rule_for(&self, bundle: &str) -> Option<&AiApp> {
        if bundle.is_empty() {
            return None;
        }
        self.ai_apps.iter().find(|a| a.bundle.eq_ignore_ascii_case(bundle))
    }
    pub fn save(&self) {
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), s);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogKind {
    Masked,
    Restored,
    Original,
    File,
    Info,
    Warn,
}

#[derive(Clone)]
pub struct LogEntry {
    pub at: SystemTime,
    pub kind: LogKind,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Normal,
    Ai,
    Raw,
}

/// Was gerade in der Zwischenablage liegt und welche Fassungen es gibt.
pub struct ClipCase {
    /// Laufende Nummer, damit späte KI-Ergebnisse zur richtigen Kopie passen
    pub id: u64,
    /// Klartext (ohne Platzhalter) für erneutes Anonymisieren
    pub source: Option<String>,
    pub normal: Snapshot,
    pub ai: Option<Snapshot>,
    /// Text, der beim ersten Bedarf anonymisiert wird
    pub mask_source: Option<String>,
    pub current: Form,
    pub from_ai_copy: bool,
    pub restored_recorded: bool,
    pub n_masked: usize,
    pub n_restored: usize,
    pub mask_summary: String,
    pub unknown_tokens: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Ai,
    Normal,
    /// Tarnkappe greift nicht ein
    Off,
}

impl From<AppMode> for Zone {
    fn from(m: AppMode) -> Zone {
        match m {
            AppMode::Ai => Zone::Ai,
            AppMode::Normal => Zone::Normal,
            AppMode::Off => Zone::Off,
        }
    }
}

#[derive(Clone, Default)]
pub struct FrontState {
    pub app: FrontApp,
    pub url_host: Option<String>,
    pub is_ai: bool,
    pub mode: AppMode,
    pub reason: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum GuardStatus {
    Off,
    Active,
    NeedsPermission(String),
    Unsupported,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub masked: u32,
    pub restored: u32,
    pub values: u32,
    pub files: u32,
}

pub struct Shared {
    pub settings: AppSettings,
    pub vault: Vault,
    pub log: VecDeque<LogEntry>,
    pub stats: Stats,
    pub front: FrontState,
    pub last_other: Option<FrontApp>,
    pub zone: Zone,
    pub clip: Option<ClipCase>,
    pub clip_ignored: Option<String>,
    pub last_cc: i64,
    pub suspend_until: Option<Instant>,
    pub guard: GuardStatus,
    pub own_pid: i32,
    browser_epoch: u64,
    pub browser_url_cache: std::collections::HashMap<String, String>,
    /// Browser → darf Tarnkappe die Tab-Adresse lesen? (false = Erlaubnis fehlt)
    pub browser_access: std::collections::HashMap<String, bool>,
    /// Zuletzt aktive fremde App inkl. Einstufung (für die Statusanzeige)
    pub last_other_state: Option<FrontState>,
    pub files: Vec<crate::files::FileJob>,
    pub show_window: bool,
    pub quit: bool,
    pub ctx: Option<eframe::egui::Context>,
    pub live: bool,
    /// Zusätzliche Funde der lokalen KI (werden überall wiedererkannt)
    pub ai_hints: Vec<(String, Kind)>,
    pub llm: LlmState,
    // Nur die Nummer vormerken, keine zweite Klartextkopie.
    llm_queue: Option<u64>,
    pub(crate) llm_epoch: u64,
    pub clip_seq: u64,
    /// Fenster ist zu (App läuft in der Menüleiste)
    pub window_hidden: bool,
    /// War zuletzt Tarnkappe selbst vorne? (für das Zurückholen per Klick)
    pub front_was_own: bool,
    pub update: crate::updater::UpdateStatus,
}

pub type SharedRef = Arc<Mutex<Shared>>;

/// Zustand der optionalen lokalen KI.
#[derive(Default, Clone)]
pub struct LlmState {
    pub servers: Vec<crate::llm::Server>,
    pub searched: bool,
    pub busy: bool,
    pub last: Option<String>,
    pub error: Option<String>,
    pub rescan: bool,
}

impl LlmState {
    /// Server + Modell, das benutzt wird (falls vorhanden).
    pub fn active(&self, wanted: &str) -> Option<(crate::llm::Server, String)> {
        self.servers.iter().find_map(|s| crate::llm::pick_model(&s.models, wanted).map(|m| (s.clone(), m)))
    }
}

impl Shared {
    pub fn new(settings: AppSettings, live: bool) -> Self {
        Shared {
            settings,
            vault: Vault::default(),
            log: VecDeque::new(),
            stats: Stats::default(),
            front: FrontState::default(),
            last_other: None,
            zone: Zone::Normal,
            clip: None,
            clip_ignored: None,
            last_cc: -1,
            suspend_until: None,
            guard: GuardStatus::Off,
            own_pid: std::process::id() as i32,
            browser_epoch: 0,
            browser_url_cache: Default::default(),
            browser_access: Default::default(),
            last_other_state: None,
            files: vec![],
            show_window: false,
            quit: false,
            ctx: None,
            live,
            update: Default::default(),
            ai_hints: vec![],
            llm: LlmState::default(),
            llm_queue: None,
            llm_epoch: 0,
            clip_seq: 0,
            window_hidden: false,
            front_was_own: false,
        }
    }

    pub fn log(&mut self, kind: LogKind, text: impl Into<String>) {
        self.log.push_front(LogEntry { at: SystemTime::now(), kind, text: text.into() });
        self.log.truncate(200);
        self.repaint();
    }

    pub fn repaint(&self) {
        if let Some(c) = &self.ctx {
            c.request_repaint();
        }
    }

    pub fn vs(&self) -> (HashSet<Kind>, Vec<String>, Vec<String>, Vec<(String, Kind)>) {
        let hints = if self.settings.local_ai { self.ai_hints.clone() } else { vec![] };
        (self.settings.enabled_kinds.clone(), self.settings.custom_terms.clone(), self.settings.allow_terms.clone(), hints)
    }

    pub fn mask_text(&mut self, text: &str) -> vault::MaskOutcome {
        let (k, c, a, x) = self.vs();
        let s = vault::Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &x, use_known: true };
        self.vault.mask(text, &s)
    }

    pub fn analyze(&self, text: &str) -> Vec<crate::detect::Span> {
        let (k, c, a, x) = self.vs();
        let s = vault::Settings { enabled: &k, custom_terms: &c, allow_terms: &a, extra: &x, use_known: true };
        self.vault.analyze(text, &s)
    }

    pub fn cancel_ai(&mut self) {
        self.llm_queue = None;
        self.llm_epoch += 1;
    }

    pub fn set_protection(&mut self, on: bool) {
        let resuming = on && !self.settings.protection_on;
        self.settings.protection_on = on;
        if resuming && self.live {
            let cc = platform::change_count();
            if cc != self.last_cc {
                // Pausierte Kopien beim Fortsetzen nur mit den festen Regeln schützen.
                self.last_cc = cc;
                ingest(self, false);
            }
        } else if !on {
            self.cancel_ai();
            if self.live && self.zone != Zone::Off && platform::change_count() == self.last_cc {
                enforce(self, Zone::Normal);
            }
        }
    }

    pub fn forget(&mut self, token: Option<&str>) {
        match token {
            Some(t) => self.vault.remove(t),
            None => self.vault.clear(),
        }
        self.invalidate_restoration();
    }

    fn invalidate_restoration(&mut self) {
        self.cancel_ai();
        self.ai_hints.clear();
        // Eine bereits berechnete Rückfassung kann vergessene Originale enthalten.
        // Nur die aktuelle Zwischenablage mit den verbleibenden Zuordnungen neu lesen.
        if self.clip.take().is_some() && self.live && self.last_cc == platform::change_count() {
            ingest(self, false);
        }
    }

    fn request_source(&self, id: u64, epoch: u64) -> Option<&str> {
        let clip = self.clip.as_ref()?;
        if clip.id != id || !self.settings.protection_on || !self.settings.local_ai
            || self.suspended() || self.zone == Zone::Off || self.llm_epoch != epoch
            || (self.live && self.last_cc != platform::change_count())
        {
            return None;
        }
        clip.source.as_deref()
    }

    /// Ist die lokale KI eingeschaltet und erreichbar?
    pub fn llm_ready(&self) -> Option<(crate::llm::Server, String)> {
        if !self.settings.local_ai {
            return None;
        }
        self.llm.active(&self.settings.local_ai_model)
    }

    /// Funde der lokalen KI übernehmen (ohne Doppelte, ohne Ausnahmen).
    pub fn add_hints(&mut self, found: Vec<(String, Kind)>) -> usize {
        let mut n = 0;
        for (t, k) in found {
            let allowed = self.settings.allow_terms.iter().any(|a| a.eq_ignore_ascii_case(&t));
            if allowed || self.ai_hints.iter().any(|(x, _)| x.eq_ignore_ascii_case(&t)) {
                continue;
            }
            self.ai_hints.push((t, k));
            n += 1;
        }
        let len = self.ai_hints.len();
        if len > 400 {
            self.ai_hints.drain(..len - 400);
        }
        n
    }

    pub fn suspended(&self) -> bool {
        self.suspend_until.map(|t| Instant::now() < t).unwrap_or(false)
    }

    /// Was gilt für diese App bzw. diesen Tab? (Modus, Website, Begründung)
    pub fn classify(&self, app: &FrontApp) -> (AppMode, Option<String>, String) {
        let s = &self.settings;
        // 1) Eigene Regel für die App hat immer Vorrang (auch für Browser)
        if let Some(a) = s.rule_for(&app.bundle) {
            let why = match a.mode {
                AppMode::Ai => format!("KI-App {}", a.name),
                AppMode::Normal => format!("{}: Regel Originale", a.name),
                AppMode::Off => format!("{}: Regel Nicht anfassen", a.name),
            };
            return (a.mode, None, why);
        }
        let other = s.other_apps;
        if platform::OPAQUE_BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(&app.bundle)) {
            return if s.opaque_browsers_are_ai {
                (AppMode::Ai, None, "Browser ohne Tab-Erkennung, als KI behandelt".into())
            } else {
                (other, None, "Browser ohne Tab-Erkennung (Tastenkürzel nutzen)".into())
            };
        }
        if s.detect_browser_tabs && platform::browser(&app.bundle).is_some() {
            if let Some(url) = self.browser_url_cache.get(&app.bundle) {
                let host = platform::host_of(url);
                let full = url.split("://").nth(1).unwrap_or(url).trim_start_matches("www.").to_lowercase();
                let matches = |list: &[String]| {
                    list.iter().any(|site| {
                        let site = site.trim().trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").to_lowercase();
                        !site.is_empty() && (host == site || host.ends_with(&format!(".{site}")) || (site.contains('/') && full.starts_with(&site)))
                    })
                };
                if matches(&s.off_sites) {
                    return (AppMode::Off, Some(host.clone()), format!("Website {host}: Nicht anfassen"));
                }
                if matches(&s.ai_sites) {
                    return (AppMode::Ai, Some(host.clone()), format!("KI-Website {host}"));
                }
                return (other, Some(host.clone()), format!("Website {host}"));
            }
            if self.browser_access.get(&app.bundle) == Some(&false) {
                return (AppMode::Ai, None, "Tab nicht lesbar, Erlaubnis fehlt. Vorsorglich maskiert.".into());
            }
            return (AppMode::Ai, None, "Tab unbekannt, vorsorglich maskiert".into());
        }
        let why = match other {
            AppMode::Ai => "Alle anderen Apps: Anonymisieren".to_string(),
            AppMode::Off => "Alle anderen Apps: Nicht anfassen".to_string(),
            AppMode::Normal => String::new(),
        };
        (other, None, why)
    }
}

fn plain_of(s: &Snapshot) -> String {
    s.text().unwrap_or_default()
}

/// Neue Zwischenablage übernehmen und Fassungen berechnen.
fn ingest(sh: &mut Shared, automatic: bool) {
    sh.llm_queue = None;
    sh.clip = None;
    sh.clip_ignored = None;
    let types = platform::types();
    if types.iter().any(|t| t == T_CONCEALED || t.to_lowercase().contains("onepassword") || t.contains("bitwarden")) {
        sh.clip_ignored = Some("Passwort / vertraulich – wird nicht angefasst".into());
        return;
    }
    if types.iter().any(|t| t == "public.file-url" || t == "NSFilenamesPboardType") {
        sh.clip_ignored = Some("Datei in der Zwischenablage – unverändert".into());
        return;
    }
    if !types.iter().any(|t| t == T_PLAIN || t == "NSStringPboardType" || t == "public.plain-text") {
        if !types.is_empty() {
            sh.clip_ignored = Some("Kein Text (z. B. Bild) – unverändert".into());
        }
        return;
    }
    let Some(raw) = platform::read_snapshot() else { return };
    let raw_text = plain_of(&raw);
    if raw_text.trim().is_empty() {
        return;
    }
    // 1) Platzhalter zurückführen
    let (restored_text, n_restored) = sh.vault.restore(&raw_text);
    let unknown = sh.vault.unknown_tokens(&raw_text).len();
    let normal = if n_restored > 0 { restore_snapshot(&sh.vault, &raw) } else { raw.clone() };
    // 2) Persönliche Daten nur erkennen; Platzhalter werden erst vergeben, wenn sie gebraucht werden
    let has_tokens = n_restored > 0;
    let spans_raw = sh.analyze(&raw_text);
    let (ai, mask_source, n_masked, summary) = if spans_raw.is_empty() {
        (if has_tokens { Some(raw.clone()) } else { None }, None, 0, String::new())
    } else {
        // Bereits maskierte Werte nie für die KI-Fassung auflösen.
        (None, Some(raw_text.clone()), spans_raw.len(), summarize(&spans_raw))
    };
    sh.clip_seq += 1;
    let id = sh.clip_seq;
    // Optional: lokale KI prüft den Klartext im Hintergrund (nur Kopien aus normalen Apps)
    if automatic && sh.settings.protection_on && sh.zone == Zone::Normal
        && !has_tokens && unknown == 0 && restored_text.len() <= 15000 && sh.llm_ready().is_some()
    {
        sh.llm_queue = Some(id);
    }
    let current = if has_tokens {
        if n_masked == 0 { Form::Ai } else { Form::Raw }
    } else {
        Form::Normal
    };
    if has_tokens {
        sh.vault.touch_restored(&raw_text);
    }
    sh.clip = Some(ClipCase {
        id,
        source: if has_tokens { None } else { Some(restored_text.clone()) },
        normal,
        ai,
        mask_source,
        current,
        from_ai_copy: has_tokens,
        restored_recorded: false,
        n_masked,
        n_restored,
        mask_summary: summary,
        unknown_tokens: unknown,
    });
}

pub fn restore_snapshot(v: &Vault, s: &Snapshot) -> Snapshot {
    let mut out = Snapshot::default();
    for (t, data) in &s.items {
        let text = String::from_utf8_lossy(data);
        let new = match t.as_str() {
            T_PLAIN => v.restore(&text).0,
            T_HTML => {
                let reps: Vec<_> = v
                    .restore_replacements(&text)
                    .into_iter()
                    .map(|mut r| {
                        r.text = vault::html_escape(&r.text);
                        r
                    })
                    .collect();
                vault::apply(&text, &reps)
            }
            T_RTF => {
                let reps: Vec<_> = v
                    .restore_replacements(&text)
                    .into_iter()
                    .map(|mut r| {
                        r.text = vault::rtf_escape(&r.text);
                        r
                    })
                    .collect();
                vault::apply(&text, &reps)
            }
            // Andere Formate (z. B. Web-Archiv) enthielten noch Platzhalter → weglassen
            _ => continue,
        };
        out.items.push((t.clone(), new.into_bytes()));
    }
    out
}

/// Ein Takt der Automatik: Zwischenablage an die aktive Umgebung anpassen.
pub fn tick(sh: &mut Shared) {
    if !sh.live {
        return;
    }
    if sh.suspended() || !sh.settings.protection_on {
        return;
    }
    let cc = platform::change_count();
    if cc != sh.last_cc {
        sh.last_cc = cc;
        ingest(sh, true);
        sh.repaint();
    }
    enforce(sh, sh.zone);
}

/// Anonymisierte Fassung erzeugen, falls noch nicht geschehen (vergibt Platzhalter).
pub fn ensure_ai(sh: &mut Shared) {
    let src = sh.clip.as_mut().and_then(|c| c.mask_source.take());
    if let Some(text) = src {
        let m = sh.mask_text(&text);
        if let Some(c) = sh.clip.as_mut() {
            c.n_masked = m.reps.len();
            c.mask_summary = m.kinds_summary();
            c.ai = Some(Snapshot::plain(&m.text));
        }
    }
}

pub fn summarize(spans: &[crate::detect::Span]) -> String {
    let mut counts: Vec<(Kind, usize)> = Vec::new();
    for sp in spans {
        if let Some(x) = counts.iter_mut().find(|(k, _)| *k == sp.kind) {
            x.1 += 1;
        } else {
            counts.push((sp.kind, 1));
        }
    }
    counts.sort();
    counts.iter().map(|(k, n)| format!("{n}× {}", k.short())).collect::<Vec<_>>().join(", ")
}

pub fn enforce(sh: &mut Shared, zone: Zone) {
    if zone == Zone::Off {
        // Regel „Nicht anfassen“: Zwischenablage bleibt, wie sie ist
        return;
    }
    if zone == Zone::Ai {
        ensure_ai(sh);
    }
    let transient_pref = sh.settings.mark_transient;
    let app_name = sh.front.app.name.clone();
    let Some(case) = sh.clip.as_mut() else { return };
    let mut msg: Option<(LogKind, String)> = None;
    match zone {
        Zone::Ai => {
            if case.current != Form::Ai {
                if let Some(ai) = case.ai.clone() {
                    sh.last_cc = platform::write(&ai, transient_pref);
                    sh.stats.masked += 1;
                    sh.stats.values += case.n_masked as u32;
                    msg = Some((LogKind::Masked, format!("{}: {} anonymisiert ({})", app_name, plural(case.n_masked, "Wert", "Werte"), case.mask_summary)));
                }
                case.current = Form::Ai;
            }
        }
        Zone::Normal => {
            if case.current != Form::Normal {
                let differs = case.from_ai_copy || case.ai.as_ref().map(|a| *a != case.normal).unwrap_or(false);
                if differs {
                    let record = case.from_ai_copy && !case.restored_recorded;
                    sh.last_cc = platform::write(&case.normal, transient_pref && !record);
                    if case.from_ai_copy {
                        case.restored_recorded = true;
                        sh.stats.restored += 1;
                        let extra = if case.unknown_tokens > 0 { format!(" · {} unbekannte Platzhalter", case.unknown_tokens) } else { String::new() };
                        msg = Some((LogKind::Restored, format!("{}: {} wiederhergestellt{}", app_name, plural(case.n_restored, "Originalwert", "Originalwerte"), extra)));
                    } else {
                        msg = Some((LogKind::Original, format!("{}: Original wieder in der Zwischenablage", app_name)));
                    }
                }
                case.current = Form::Normal;
            }
        }
        Zone::Off => {}
    }
    if let Some((k, m)) = msg {
        sh.log(k, m);
    }
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Aktive App bestimmen und Zone setzen.
pub fn update_front(sh: &mut Shared) {
    let Some(app) = platform::frontmost() else { return };
    set_front(sh, app);
}

fn set_front(sh: &mut Shared, app: FrontApp) {
    let own = app.pid == sh.own_pid;
    // Tarnkappe wurde aktiviert (Doppelklick, Dock) während das Fenster zu ist: Fenster zeigen
    if own && !sh.front_was_own && sh.window_hidden {
        sh.show_window = true;
        sh.repaint();
    }
    sh.front_was_own = own;
    if own {
        // Eigenes Fenster: Zone beibehalten
        sh.front.app = app;
        sh.front.reason = "Tarnkappe".into();
        return;
    }
    let (mode, host, reason) = sh.classify(&app);
    let is_ai = mode == AppMode::Ai;
    let changed = sh.front.app.bundle != app.bundle || sh.front.mode != mode;
    sh.last_other = Some(app.clone());
    sh.front = FrontState { app, url_host: host, is_ai, mode, reason };
    sh.last_other_state = Some(sh.front.clone());
    sh.zone = Zone::from(mode);
    if changed {
        sh.repaint();
    }
}

/// Hintergrund-Threads starten: Zwischenablage, Browser-Tabs, Ablage-Ordner, Einfüge-Wächter.
pub fn start_background(shared: SharedRef) {
    // Zwischenablage + aktive App (alle 120 ms)
    let s1 = shared.clone();
    std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || {
            let mut last_expire = Instant::now();
            loop {
                {
                    let mut sh = s1.lock().unwrap();
                    update_front(&mut sh);
                    tick(&mut sh);
                    if !sh.llm.busy && let Some(id) = sh.llm_queue.take() {
                        let epoch = sh.llm_epoch;
                        if sh.request_source(id, epoch).is_some() && let Some((srv, model)) = sh.llm_ready() {
                            sh.llm.busy = true;
                            let s = s1.clone();
                            std::thread::spawn(move || run_llm(s, srv, model, id, epoch));
                        }
                    }
                    if last_expire.elapsed() > Duration::from_secs(60) {
                        last_expire = Instant::now();
                        let h = sh.settings.forget_hours;
                        if h > 0 {
                            let n = sh.vault.expire(Duration::from_secs(h as u64 * 3600));
                            if n > 0 {
                                sh.invalidate_restoration();
                                sh.log(LogKind::Info, format!("{} nach {h} h vergessen", plural(n, "Zuordnung", "Zuordnungen")));
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(120));
            }
        })
        .ok();

    // Browser-Tab-URL (nur wenn ein Browser vorne ist)
    let s2 = shared.clone();
    std::thread::Builder::new()
        .name("browser-tabs".into())
        .spawn(move || loop {
            let (target, epoch) = {
                let sh = s2.lock().unwrap();
                (tab_target(&sh, &sh.front.app), sh.browser_epoch)
            };
            if let Some(b) = target {
                let url = platform::browser_url(b, false);
                let mut sh = s2.lock().unwrap();
                if sh.browser_epoch == epoch && sh.front.app.bundle == b.bundle {
                    record_tab(&mut sh, b.bundle, url);
                    update_front(&mut sh);
                }
            }
            std::thread::sleep(Duration::from_millis(350));
        })
        .ok();

    // Lokale KI automatisch finden (Ollama, LM Studio)
    let s5 = shared.clone();
    std::thread::Builder::new()
        .name("local-ai".into())
        .spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(3600);
            loop {
                let (want, rescan, have) = {
                    let sh = s5.lock().unwrap();
                    (sh.settings.local_ai, sh.llm.rescan, !sh.llm.servers.is_empty())
                };
                let every = if want && !have { 15 } else { 120 };
                if rescan || last.elapsed() > Duration::from_secs(every) {
                    last = Instant::now();
                    let found = crate::llm::discover();
                    let mut sh = s5.lock().unwrap();
                    sh.llm.servers = found;
                    sh.llm.searched = true;
                    sh.llm.rescan = false;
                    sh.repaint();
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        })
        .ok();

    // Updates: kurz nach dem Start, danach einmal am Tag (nur wenn eingeschaltet)
    let s6 = shared.clone();
    std::thread::Builder::new()
        .name("updates".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            loop {
                let due = {
                    let sh = s6.lock().unwrap();
                    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    sh.settings.auto_update && now.saturating_sub(sh.settings.last_update_check) > 24 * 3600 && matches!(sh.update, crate::updater::UpdateStatus::Idle | crate::updater::UpdateStatus::UpToDate | crate::updater::UpdateStatus::Error(_))
                };
                if due {
                    check_updates(s6.clone(), false);
                }
                std::thread::sleep(Duration::from_secs(1800));
            }
        })
        .ok();

    // Ablage-Ordner
    let s3 = shared.clone();
    std::thread::Builder::new()
        .name("drop-folder".into())
        .spawn(move || crate::files::watch_loop(s3))
        .ok();

    // Schnellaktion im Finder (Rechtsklick → Mit Tarnkappe anonymisieren)
    let s7 = shared.clone();
    std::thread::Builder::new()
        .name("quick-action".into())
        .spawn(move || crate::quick::watch_loop(s7))
        .ok();

    // Einfüge-Wächter
    let want_guard = shared.lock().unwrap().settings.paste_guard;
    if want_guard {
        start_guard(shared);
    }
}

fn tab_target(sh: &Shared, app: &FrontApp) -> Option<&'static platform::BrowserInfo> {
    if !sh.settings.detect_browser_tabs || sh.settings.rule_for(&app.bundle).is_some() {
        return None;
    }
    platform::browser(&app.bundle)
}

fn record_tab(sh: &mut Shared, bundle: &str, url: Result<Option<String>, String>) {
    sh.browser_url_cache.remove(bundle);
    match url {
        Ok(url) => {
            sh.browser_access.insert(bundle.into(), true);
            if let Some(url) = url {
                sh.browser_url_cache.insert(bundle.into(), url);
            }
        }
        Err(e) if e == "not_authorized" => {
            if sh.browser_access.insert(bundle.into(), false) != Some(false) {
                sh.log(LogKind::Warn, "Tab-Adresse nicht lesbar. Erlaube den Browserzugriff in macOS.");
            }
        }
        _ => {}
    }
}

fn prepare_paste(shared: &SharedRef) -> bool {
    let Some(app) = platform::frontmost() else { return false };
    let (target, granted) = {
        let sh = shared.lock().unwrap();
        if !sh.settings.paste_guard || !sh.settings.protection_on || sh.suspended() {
            return true;
        }
        (tab_target(&sh, &app), sh.browser_access.get(&app.bundle) == Some(&true))
    };
    // Die erste Berechtigungsabfrage bleibt beim Hintergrundthread.
    let fresh = target.filter(|_| granted).map(|b| platform::browser_url(b, true));
    let mut sh = shared.lock().unwrap();
    if !sh.settings.paste_guard || !sh.settings.protection_on || sh.suspended() {
        return true;
    }
    if platform::frontmost().as_ref() != Some(&app) { return false; }
    if let Some(b) = tab_target(&sh, &app) {
        // Späte Ergebnisse des vorherigen Hintergrundabrufs verwerfen.
        if let Some(result) = fresh {
            sh.browser_epoch += 1;
            record_tab(&mut sh, b.bundle, result);
        } else {
            sh.browser_url_cache.remove(b.bundle);
        }
    }
    set_front(&mut sh, app);
    tick(&mut sh);
    true
}

pub fn start_guard(shared: SharedRef) {
    let s4 = shared.clone();
    let res = platform::start_paste_guard(move || prepare_paste(&s4));
    let mut sh = shared.lock().unwrap();
    sh.guard = match res {
        Ok(()) => GuardStatus::Active,
        Err(e) if cfg!(target_os = "macos") => GuardStatus::NeedsPermission(e),
        Err(_) => GuardStatus::Unsupported,
    };
    sh.repaint();
}

/// Bei GitHub nach einer neuen Version fragen (blockiert, im Hintergrund aufrufen).
pub fn check_updates(shared: SharedRef, manual: bool) {
    {
        let mut sh = shared.lock().unwrap();
        sh.update = crate::updater::UpdateStatus::Checking;
        sh.repaint();
    }
    let res = crate::updater::check_latest();
    let mut sh = shared.lock().unwrap();
    sh.settings.last_update_check = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    sh.update = match res {
        Ok(Some(info)) => {
            sh.log(LogKind::Info, format!("Update verfügbar: Version {}", info.version));
            crate::updater::UpdateStatus::Available(info)
        }
        Ok(None) => crate::updater::UpdateStatus::UpToDate,
        Err(e) if manual => crate::updater::UpdateStatus::Error(e),
        Err(_) => crate::updater::UpdateStatus::Idle,
    };
    sh.repaint();
}

/// Neue Version laden, prüfen und für den Neustart bereitlegen.
pub fn install_update(shared: SharedRef, info: crate::updater::ReleaseInfo) {
    std::thread::spawn(move || {
        {
            shared.lock().unwrap().update = crate::updater::UpdateStatus::Downloading(0, None);
        }
        let s = shared.clone();
        let res = crate::updater::download_and_install(&info, move |done, total| {
            if let Ok(mut sh) = s.try_lock() {
                sh.update = crate::updater::UpdateStatus::Downloading(done, total);
                sh.repaint();
            }
        });
        let mut sh = shared.lock().unwrap();
        sh.update = match res {
            Ok(()) => {
                sh.log(LogKind::Info, format!("Version {} geprüft und bereit, startet beim Neustart", info.version));
                crate::updater::UpdateStatus::Ready
            }
            Err(e) => {
                sh.log(LogKind::Warn, format!("Update: {e}"));
                crate::updater::UpdateStatus::Error(e)
            }
        };
        sh.repaint();
    });
}

/// Tastenkürzel: Original (oder anonymisierte Fassung) einmalig einfügen.
pub fn paste_variant(shared: SharedRef, want_original: bool) {
    std::thread::spawn(move || {
        let mut before_off: Option<Snapshot> = None;
        let written;
        {
            let mut sh = shared.lock().unwrap();
            if sh.suspended() { return; }
            update_front(&mut sh);
            let cc = platform::change_count();
            if cc != sh.last_cc {
                sh.last_cc = cc;
                ingest(&mut sh, false);
            }
            if !want_original {
                ensure_ai(&mut sh);
            }
            let Some(case) = sh.clip.as_ref() else {
                sh.log(LogKind::Warn, "Kürzel: Zwischenablage enthält keinen Text");
                return;
            };
            let snap = if want_original { Some(case.normal.clone()) } else { case.ai.clone().or(Some(case.normal.clone())) };
            let Some(snap) = snap else { return };
            if sh.zone == Zone::Off {
                before_off = platform::read_snapshot();
            }
            sh.suspend_until = Some(Instant::now() + Duration::from_millis(900));
            written = platform::write(&snap, true);
            sh.last_cc = written;
            if let Some(c) = sh.clip.as_mut() {
                c.current = Form::Raw;
            }
            let app = sh.front.app.name.clone();
            if want_original {
                sh.log(LogKind::Original, format!("{app}: Original per Kürzel eingefügt"));
            } else {
                sh.stats.masked += 1;
                sh.log(LogKind::Masked, format!("{app}: anonymisiert per Kürzel eingefügt"));
            }
        }
        std::thread::sleep(Duration::from_millis(60));
        let ok = platform::change_count() == written && platform::post_paste();
        std::thread::sleep(Duration::from_millis(450));
        let mut sh = shared.lock().unwrap();
        sh.suspend_until = None;
        // Während des Kürzels neu kopierter Text hat Vorrang.
        if sh.last_cc != written || platform::change_count() != written { return; }
        if !ok {
            sh.log(LogKind::Warn, "Einfügen nicht möglich: Bedienungshilfen-Freigabe fehlt");
        }
        let zone = sh.zone;
        if zone == Zone::Off {
            // „Nicht anfassen“: vorherigen Inhalt zurücklegen
            if let Some(b) = before_off {
                sh.last_cc = platform::write(&b, true);
            }
        } else if sh.settings.protection_on {
            enforce(&mut sh, zone);
        } else if let Some(case) = sh.clip.as_ref() {
            let n = case.normal.clone();
            sh.last_cc = platform::write(&n, true);
        }
    });
}

/// Lokale KI befragen und Ergebnis in die aktuelle Kopie einarbeiten.
fn run_llm(shared: SharedRef, srv: crate::llm::Server, model: String, id: u64, epoch: u64) {
    let text = {
        let mut sh = shared.lock().unwrap();
        let Some(source) = sh.request_source(id, epoch) else {
            sh.llm.busy = false;
            sh.repaint();
            return;
        };
        source.to_owned()
    };
    let res = crate::llm::find(&srv, &model, &text);
    let mut sh = shared.lock().unwrap();
    sh.llm.busy = false;
    if sh.request_source(id, epoch).is_none() {
        sh.repaint();
        return;
    }
    match res {
        Ok((found, took)) => {
            sh.llm.error = None;
            let before = sh.analyze(&text).len();
            sh.add_hints(found);
            let extra = sh.analyze(&text).len().saturating_sub(before);
            sh.llm.last = Some(format!("{} · {:.1} s", if extra == 0 { "nichts Zusätzliches".to_string() } else { format!("+{}", plural(extra, "Wert", "Werte")) }, took.as_secs_f32()));
            if extra > 0 {
                apply_hints(&mut sh, id, extra);
            }
        }
        Err(e) => {
            sh.llm.error = Some(format!("{}: {e}", srv.provider.name()));
        }
    }
    sh.repaint();
}

/// Neue KI-Funde auf die aktuelle Kopie anwenden. Liegt schon die anonymisierte Fassung
/// in der Zwischenablage, wird sie sofort ergänzt.
pub fn apply_hints(sh: &mut Shared, id: u64, extra: usize) {
    let Some(case) = sh.clip.as_ref() else { return };
    if case.id != id || case.from_ai_copy {
        return;
    }
    let Some(src) = case.source.clone() else { return };
    let showing_ai = case.current == Form::Ai && sh.zone == Zone::Ai && sh.settings.protection_on;
    if showing_ai {
        let m = sh.mask_text(&src);
        let snap = Snapshot::plain(&m.text);
        let transient = sh.settings.mark_transient;
        if sh.live {
            if platform::change_count() != sh.last_cc { return; }
            sh.last_cc = platform::write(&snap, transient);
        }
        if let Some(c) = sh.clip.as_mut() {
            c.ai = Some(snap);
            c.n_masked = m.reps.len();
            c.mask_summary = m.kinds_summary();
        }
        sh.log(LogKind::Masked, format!("Lokale KI: {} zusätzlich anonymisiert", plural(extra, "Wert", "Werte")));
    } else {
        let spans = sh.analyze(&src);
        if let Some(c) = sh.clip.as_mut() {
            c.ai = None;
            c.mask_source = Some(src);
            c.n_masked = spans.len();
            c.mask_summary = summarize(&spans);
        }
    }
}

/// Manuelle Aktionen aus Fenster/Menüleiste
pub fn manual_mask_clipboard(sh: &mut Shared) {
    let cc = platform::change_count();
    if cc != sh.last_cc {
        sh.last_cc = cc;
        ingest(sh, false);
    }
    ensure_ai(sh);
    match sh.clip.as_ref().and_then(|c| c.ai.clone().map(|a| (a, c.n_masked, c.mask_summary.clone()))) {
        Some((ai, n, summary)) => {
            sh.last_cc = platform::write(&ai, sh.settings.mark_transient);
            if let Some(c) = sh.clip.as_mut() {
                c.current = Form::Ai;
            }
            sh.stats.masked += 1;
            sh.stats.values += n as u32;
            sh.log(LogKind::Masked, format!("Von Hand: {} anonymisiert ({summary})", plural(n, "Wert", "Werte")));
        }
        None => sh.log(LogKind::Info, "Von Hand: nichts zu anonymisieren gefunden"),
    }
}

pub fn manual_restore_clipboard(sh: &mut Shared) {
    let cc = platform::change_count();
    if cc != sh.last_cc {
        sh.last_cc = cc;
        ingest(sh, false);
    }
    match sh.clip.as_ref().map(|c| (c.normal.clone(), c.current)) {
        Some((n, cur)) if cur != Form::Normal => {
            sh.last_cc = platform::write(&n, false);
            if let Some(c) = sh.clip.as_mut() {
                c.current = Form::Normal;
                c.restored_recorded = true;
            }
            sh.stats.restored += 1;
            sh.log(LogKind::Restored, "Von Hand: Originalwerte in die Zwischenablage gelegt");
        }
        _ => sh.log(LogKind::Info, "Von Hand: Zwischenablage enthält bereits die Originale"),
    }
}

pub fn clip_status(sh: &Shared) -> (String, String) {
    if let Some(why) = &sh.clip_ignored {
        return ("Unverändert".into(), why.clone());
    }
    match &sh.clip {
        None => ("Leer".into(), "Kein Text in der Zwischenablage".into()),
        Some(c) => {
            let preview = |s: &Snapshot| {
                let t = plain_of(s).replace(['\n', '\r', '\t'], " ");
                let t: String = t.chars().take(90).collect();
                t
            };
            match c.current {
                Form::Ai if c.ai.is_some() => (format!("Anonymisiert · {}", if c.n_masked > 0 { plural(c.n_masked, "Wert", "Werte") } else { "Platzhalter".into() }), preview(c.ai.as_ref().unwrap())),
                Form::Ai | Form::Normal => {
                    if c.ai.is_some() || c.mask_source.is_some() {
                        (format!("Original · {} würden anonymisiert", plural(c.n_masked.max(c.n_restored), "Wert", "Werte")), preview(&c.normal))
                    } else {
                        ("Original · keine persönlichen Daten".into(), preview(&c.normal))
                    }
                }
                Form::Raw => ("Wird angepasst …".into(), preview(&c.normal)),
            }
        }
    }
}


/// Tests mit der Test-Zwischenablage laufen nacheinander (gemeinsame Umgebungsvariable).
#[cfg(test)]
pub static PB_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn local_ai_adds_names_rules_miss() {
        let port = crate::llm::tests::fake_ollama(r#"{"funde":[{"text":"Brandl","typ":"PERSON"},{"text":"Kanzlei Hofer & Partner","typ":"FIRMA"}]}"#);
        let mut sh = Shared::new(AppSettings::default(), false);
        let text = "Wie besprochen hat Brandl die Unterlagen an die Kanzlei Hofer & Partner geschickt.";
        // Ohne KI: Regeln finden hier nichts
        assert!(sh.analyze(text).is_empty());
        sh.llm.servers = vec![crate::llm::probe(crate::llm::Provider::Ollama, port).unwrap()];
        assert!(sh.llm_ready().is_none(), "aus, solange nicht eingeschaltet");
        sh.settings.local_ai = true;
        let (srv, model) = sh.llm_ready().expect("bereit");
        // Kopie liegt schon im Fenster einer KI-App, aber noch ohne KI-Funde
        sh.clip_seq = 7;
        sh.clip = Some(ClipCase { id: 7, source: Some(text.into()), normal: Snapshot::plain(text), ai: None, mask_source: None, current: Form::Normal, from_ai_copy: false, restored_recorded: false, n_masked: 0, n_restored: 0, mask_summary: String::new(), unknown_tokens: 0 });
        run_llm_sync(&mut sh, &srv, &model, 7, text);
        let c = sh.clip.as_ref().unwrap();
        assert_eq!(c.n_masked, 2);
        ensure_ai(&mut sh);
        let ai = sh.clip.as_ref().unwrap().ai.as_ref().unwrap().text().unwrap();
        println!("{ai}");
        assert!(!ai.contains("Brandl") && !ai.contains("Hofer"));
        // Rückweg: Platzhalter werden wieder zu Originalen
        assert_eq!(sh.vault.restore(&ai).0, text);
        // Ausgeschaltet: KI-Funde fließen nicht mehr in neue Texte ein
        sh.settings.local_ai = false;
        sh.vault.clear();
        assert!(sh.analyze("Wir treffen die Kanzlei Hofer & Partner.").is_empty());
    }

    fn run_llm_sync(sh: &mut Shared, srv: &crate::llm::Server, model: &str, id: u64, text: &str) {
        let (found, _) = crate::llm::find(srv, model, text).unwrap();
        let before = sh.analyze(text).len();
        sh.add_hints(found);
        let extra = sh.analyze(text).len() - before;
        apply_hints(sh, id, extra);
    }

    #[test]
    fn app_rules_decide_per_app() {
        let mut sh = Shared::new(AppSettings::default(), false);
        let app = |b: &str| FrontApp { name: b.into(), bundle: b.into(), pid: 1 };
        // Standard: ChatGPT anonymisiert, Mail bekommt Originale
        assert_eq!(sh.classify(&app("com.openai.chat")).0, AppMode::Ai);
        assert_eq!(sh.classify(&app("com.apple.mail")).0, AppMode::Normal);
        // Eigene Regeln
        sh.settings.ai_apps.push(AiApp { name: "Terminal".into(), bundle: "com.apple.Terminal".into(), enabled: true, mode: AppMode::Off });
        sh.settings.ai_apps.push(AiApp { name: "Slack".into(), bundle: "com.tinyspeck.slackmacgap".into(), enabled: true, mode: AppMode::Ai });
        assert_eq!(sh.classify(&app("com.apple.terminal")).0, AppMode::Off, "Kennung ohne Gross/Klein");
        assert_eq!(sh.classify(&app("com.tinyspeck.slackmacgap")).0, AppMode::Ai);
        // ChatGPT ausnahmsweise auf Originale
        sh.settings.ai_apps.iter_mut().find(|a| a.bundle == "com.openai.chat").unwrap().mode = AppMode::Normal;
        assert_eq!(sh.classify(&app("com.openai.chat")).0, AppMode::Normal);
        // Alle anderen Apps: nicht anfassen
        sh.settings.other_apps = AppMode::Off;
        assert_eq!(sh.classify(&app("com.apple.mail")).0, AppMode::Off);
        // Browser: KI-Website, gesperrte Website, normale Website
        sh.settings.other_apps = AppMode::Normal;
        sh.settings.off_sites = vec!["bank.example.ch".into()];
        let safari = app("com.apple.Safari");
        sh.browser_url_cache.insert("com.apple.Safari".into(), "https://claude.ai/new".into());
        assert_eq!(sh.classify(&safari).0, AppMode::Ai);
        sh.browser_url_cache.insert("com.apple.Safari".into(), "https://ebanking.bank.example.ch/login".into());
        assert_eq!(sh.classify(&safari).0, AppMode::Off);
        sh.browser_url_cache.insert("com.apple.Safari".into(), "https://example.org".into());
        assert_eq!(sh.classify(&safari).0, AppMode::Normal);
        // Regel für den Browser selbst hat Vorrang vor dem Tab
        sh.settings.ai_apps.push(AiApp { name: "Safari".into(), bundle: "com.apple.Safari".into(), enabled: true, mode: AppMode::Off });
        sh.browser_url_cache.insert("com.apple.Safari".into(), "https://claude.ai/new".into());
        assert_eq!(sh.classify(&safari).0, AppMode::Off);
    }

    #[test]
    fn browser_switches_and_unreadable_tabs() {
        let mut sh = Shared::new(Default::default(), false);
        let safari = FrontApp { bundle: "com.apple.Safari".into(), pid: 500, ..Default::default() };
        for (result, expected) in [
            (Ok(Some("https://mail.google.com/".to_owned())), AppMode::Normal),
            (Ok(Some("https://chatgpt.com/".to_owned())), AppMode::Ai),
            (Ok(Some("https://mail.google.com/".to_owned())), AppMode::Normal),
            (Err("timeout".into()), AppMode::Ai),
            (Ok(None), AppMode::Ai),
            (Err("not_authorized".into()), AppMode::Ai),
        ] {
            record_tab(&mut sh, &safari.bundle, result);
            set_front(&mut sh, safari.clone());
            assert_eq!(sh.front.mode, expected);
        }
        sh.settings.detect_browser_tabs = false;
        assert!(tab_target(&sh, &safari).is_none());
        assert_eq!(sh.classify(&safari).0, AppMode::Normal);
    }

    #[test]
    fn old_settings_migrate() {
        let json = r#"{"ai_apps":[{"name":"ChatGPT","bundle":"com.openai.chat","enabled":true},{"name":"Claude","bundle":"com.anthropic.claudefordesktop","enabled":false}]}"#;
        let mut s: AppSettings = serde_json::from_str(json).unwrap();
        s.migrate();
        assert_eq!(s.ai_apps[0].mode, AppMode::Ai);
        assert_eq!(s.ai_apps[1].mode, AppMode::Normal, "ausgeschaltete KI-App = Originale");
        assert_eq!(s.other_apps, AppMode::Normal);
    }

    #[test]
    fn astra_custom_does_not_shorten_email() {
        let mut sh = Shared::new(AppSettings::default(), false);
        sh.settings.custom_terms = vec!["example".into()];
        let input = "Übung: nordlicht@example.org";
        let masked = sh.mask_text(input).text;
        assert_eq!(masked, "Übung: [EMAIL_1]");
        assert_eq!(sh.vault.restore(&masked).0, input);
    }

    fn synthetic_session() -> Shared {
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let mut sh = Shared::new(AppSettings::default(), true);
        sh.settings.local_ai = true;
        sh.llm.servers.push(crate::llm::Server {
            provider: crate::llm::Provider::Ollama, port: 0, models: vec!["test".into()],
        });
        assert!(sh.llm_ready().is_some());
        sh
    }

    #[test]
    fn astra_only_normal_copies_reach_queue() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = synthetic_session();
        for (zone, on) in [(Zone::Normal, true), (Zone::Normal, false), (Zone::Off, true), (Zone::Ai, true)] {
            sh.zone = zone;
            sh.set_protection(on);
            platform::write(&Snapshot::plain("Testkopie"), false);
            tick(&mut sh);
            assert_eq!(sh.llm_queue.is_some(), on && zone == Zone::Normal, "{zone:?}, Schutz {on}");
        }
    }

    #[test]
    fn astra_ignored_copy_cancels_queue() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = synthetic_session();
        platform::write(&Snapshot::plain("Testkopie"), false);
        tick(&mut sh);
        assert!(sh.llm_queue.is_some());
        platform::write(&Snapshot::plain("  "), false);
        tick(&mut sh);
        assert!(sh.llm_queue.is_none());
    }

    #[test]
    fn astra_forget_prevents_cached_restore() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = synthetic_session();
        platform::write(&Snapshot::plain("nordlicht@example.org"), false);
        sh.zone = Zone::Ai;
        tick(&mut sh);
        let masked = platform::read_snapshot().unwrap();
        assert_eq!(masked.text().unwrap(), "[EMAIL_1]");
        sh.forget(None);
        sh.zone = Zone::Normal;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text(), masked.text());
    }

    #[test]
    fn astra_phone_keeps_next_line_and_version() {
        let mut sh = Shared::new(AppSettings::default(), false);
        let input = "Tel: 1234567\n2026 Version 0.2.4";
        assert_eq!(sh.mask_text(input).text, "Tel: [TELEFON_1]\n2026 Version 0.2.4");
    }

    #[test]
    fn astra_resume_and_late_requests() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = synthetic_session();
        platform::write(&Snapshot::plain("Erste Kopie"), false);
        tick(&mut sh);
        let id = sh.llm_queue.unwrap();
        let epoch = sh.llm_epoch;
        assert!(sh.request_source(id, epoch).is_some());
        platform::write(&Snapshot::plain("Zweite Kopie"), false);
        assert!(sh.request_source(id, epoch).is_none());
        sh.set_protection(false);
        platform::write(&Snapshot::plain("Pause test@example.org"), false);
        tick(&mut sh);
        sh.set_protection(true);
        tick(&mut sh);
        assert!(sh.request_source(id, epoch).is_none());
        assert!(sh.llm_queue.is_none());
        sh.zone = Zone::Ai;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text().unwrap(), "Pause [EMAIL_1]");
    }

    #[test]
    fn astra_forget_one_keeps_other_mapping() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = synthetic_session();
        platform::write(&Snapshot::plain("eins@example.org + zwei@example.org"), false);
        tick(&mut sh);
        let id = sh.llm_queue.unwrap();
        let epoch = sh.llm_epoch;
        sh.zone = Zone::Ai;
        tick(&mut sh);
        sh.add_hints(vec![("Nordlicht".into(), Kind::Company)]);
        sh.forget(Some("[EMAIL_1]"));
        assert!(sh.ai_hints.is_empty());
        assert!(sh.request_source(id, epoch).is_none());
        sh.zone = Zone::Normal;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text().unwrap(), "[EMAIL_1] + zwei@example.org");
    }

    #[test]
    fn off_zone_leaves_clipboard_alone() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let mut sh = Shared::new(AppSettings::default(), true);
        sh.front.app.name = "Test".into();
        let original = "Grüsse\nAnna Muster, anna.muster@beispiel.ch";
        platform::write(&Snapshot::plain(original), false);
        sh.zone = Zone::Normal;
        tick(&mut sh);
        // In einer App mit „Nicht anfassen“ bleibt das Original liegen
        sh.zone = Zone::Off;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text().unwrap(), original);
        // KI: anonymisiert. Danach „Nicht anfassen“: bleibt anonymisiert, kein Zurückschreiben
        sh.zone = Zone::Ai;
        tick(&mut sh);
        let masked = platform::read_snapshot().unwrap().text().unwrap();
        assert!(masked.contains("[EMAIL_1]"));
        sh.zone = Zone::Off;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text().unwrap(), masked);
        // Zurück in normale App: Original
        sh.zone = Zone::Normal;
        tick(&mut sh);
        assert_eq!(platform::read_snapshot().unwrap().text().unwrap(), original);
    }

    #[test]
    fn demo_with_browser_and_private_clipboard() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let mut sh = Shared::new(Default::default(), true);
        let browser = FrontApp { bundle: "com.apple.Safari".into(), pid: 500, ..Default::default() };
        let visit = |sh: &mut Shared, url: &str| {
            record_tab(sh, &browser.bundle, Ok(Some(url.into())));
            set_front(sh, browser.clone());
            tick(sh);
            platform::read_snapshot().unwrap().text().unwrap()
        };
        let gmail = "https://mail.google.com/";
        let chat = "https://chatgpt.com/";
        platform::write(&Snapshot::plain(crate::demo::MAIL), false);
        assert_eq!(visit(&mut sh, gmail), crate::demo::MAIL);
        let masked = visit(&mut sh, chat);
        assert!(masked.contains("[TELEFON_1]") && !masked.contains("Anna") && !masked.contains("Thomas"));
        platform::write(&Snapshot::plain(crate::demo::REPLY), false);
        assert_eq!(visit(&mut sh, chat), crate::demo::REPLY);
        let mail = visit(&mut sh, gmail);
        assert!(mail.contains("Anna Schneider") && mail.contains("Thomas") && mail.contains("0171 2345678"));
        // Eine gemischte Antwort enthält auch eine neue Adresse.
        platform::write(&Snapshot::plain("x[NAME_2]y und probe@example.org"), false);
        let mixed = visit(&mut sh, chat);
        assert_eq!(mixed, "x[NAME_2]y und [EMAIL_1]");
        assert_eq!(visit(&mut sh, gmail), "xAnna Schneidery und probe@example.org");
    }

    #[test]
    fn clipboard_flow_on_private_pasteboard() {
        let _g = PB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let mut sh = Shared::new(AppSettings::default(), true);
        sh.front.app.name = "Test".into();
        // 1) Kopie aus "Mail" mit Rich Text
        let original = "Hallo Thomas\nGrüsse\nAnna Muster, anna.muster@beispiel.ch, +41 79 123 45 67";
        let mut snap = Snapshot::plain(original);
        snap.items.push((T_HTML.into(), format!("<p>{}</p>", original).into_bytes()));
        platform::write(&snap, false);
        sh.zone = Zone::Normal;
        tick(&mut sh);
        assert_eq!(sh.vault.len(), 0, "im normalen Bereich keine Platzhalter vergeben");
        // 2) Wechsel in KI-App
        sh.zone = Zone::Ai;
        tick(&mut sh);
        let in_ai = platform::read_snapshot().unwrap().text().unwrap();
        println!("KI sieht: {in_ai}");
        assert!(!in_ai.contains("Anna") && !in_ai.contains("@beispiel") && in_ai.contains("[EMAIL_1]"));
        let types = platform::types();
        assert!(types.iter().any(|t| t == platform::T_TRANSIENT), "anonymisierte Fassung ist als vorübergehend markiert");
        assert!(!types.iter().any(|t| t == T_HTML), "kein HTML mit Originalwerten in der KI-Fassung");
        // 3) Zurück in normale App: Original inkl. HTML
        sh.zone = Zone::Normal;
        tick(&mut sh);
        let back = platform::read_snapshot().unwrap();
        assert_eq!(back.text().unwrap(), original);
        assert!(back.get(T_HTML).unwrap().contains("Anna Muster"));
        // 4) In der KI eine Antwort kopieren (mit Platzhaltern, HTML-Fassung)
        sh.zone = Zone::Ai;
        tick(&mut sh);
        let mut answer = Snapshot::plain("Liebe [NAME_2], ich rufe dich unter [TELEFON_1] an.");
        answer.items.push((T_HTML.into(), b"<p>Liebe <b>[NAME_2]</b>, ich rufe dich unter [TELEFON_1] an.</p>".to_vec()));
        platform::write(&answer, false);
        // Fremde Kopie simulieren: Markierung entfernen ist nicht nötig, Zähler hat sich geändert
        tick(&mut sh);
        let still = platform::read_snapshot().unwrap().text().unwrap();
        assert!(still.contains("[NAME_2]"), "in der KI bleiben Platzhalter");
        // 5) Wechsel in Mail: Originale
        sh.zone = Zone::Normal;
        tick(&mut sh);
        let restored = platform::read_snapshot().unwrap();
        println!("Mail bekommt: {}", restored.text().unwrap());
        assert_eq!(restored.text().unwrap(), "Liebe Anna Muster, ich rufe dich unter +41 79 123 45 67 an.");
        println!("HTML: {:?} / Typen: {:?}", restored.get(T_HTML), platform::types());
        assert!(restored.get(T_HTML).unwrap().contains("<b>Anna Muster</b>"));
        assert!(!platform::types().iter().any(|t| t == platform::T_TRANSIENT), "Endergebnis wird normal im Verlauf gespeichert");
        // 6) Schutz aus: nichts mehr verändern
        sh.settings.protection_on = false;
        sh.zone = Zone::Ai;
        tick(&mut sh);
        assert!(platform::read_snapshot().unwrap().text().unwrap().contains("Anna Muster"));
        for (k, m) in sh.log.iter().map(|l| (l.kind, l.text.clone())) {
            println!("{k:?}: {m}");
        }
    }
}
