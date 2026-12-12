//! Tarnkappe – anonymisiert die Zwischenablage für KI-Chats und stellt Originale wieder her.

mod apps;
mod feedback;
mod updater;
mod core;
mod detect;
mod demo;
mod files;
mod onboarding;
mod icon;
mod llm;
mod platform;
#[cfg(target_os = "macos")]
mod pdf;
#[cfg(target_os = "macos")]
mod pdf_ui;
mod quick;
mod redact;
mod tray;
mod ui;
mod vault;

use crate::core::{AppSettings, Shared, SharedRef};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct App {
    shared: SharedRef,
    st: ui::UiState,
    tray: Option<tray::Tray>,
    _hotkeys: Option<tray::Hotkeys>,
    screenshot: Option<PathBuf>,
    frames: u32,
    shot_requested: bool,
    hidden: bool,
    /// Aktuell hell gezeichnet? (None = noch nicht entschieden)
    light: Option<bool>,
    /// Für Screenshots: Darstellung erzwingen
    force_light: Option<bool>,
}

/// Startoptionen aus der Befehlszeile
struct Opts {
    screenshot: Option<PathBuf>,
    tab: ui::Tab,
    onboarding: Option<usize>,
    background: bool,
    force_light: Option<bool>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, o: Opts) -> Self {
        let Opts { screenshot, tab, onboarding: onboarding_arg, background, force_light } = o;
        ui::apply_style(&cc.egui_ctx);
        let live = screenshot.is_none();
        let settings = if live { AppSettings::load() } else { AppSettings::default() };
        let mut settings = settings;
        // Nur für Bildschirmfotos: TARNKAPPE_QA_FILE_TERMS=<Begriffe> zeigt den Modus "Nur bestimmte Begriffe"
        if !live {
            if let Ok(t) = std::env::var("TARNKAPPE_QA_FILE_TERMS") {
                settings.file_only_terms = true;
                settings.file_terms = t;
            }
        }
        let mut sh = Shared::new(settings, live);
        // Erster Start: Schutz ist an, damit der echte Test mit ChatGPT sofort klappt
        if live && !sh.settings.onboarded {
            sh.settings.protection_on = true;
        }
        sh.ctx = Some(cc.egui_ctx.clone());
        sh.window_hidden = background;
        // Startobjekt mit der Einstellung abgleichen (erst nach der Einführung)
        if live && sh.settings.onboarded {
            let _ = platform::set_launch_at_login(sh.settings.launch_at_login);
        }
        if !live {
            seed_preview(&mut sh);
        }
        // Einführung: beim ersten Start; --tab überspringt sie, --onboarding N zeigt Schritt N
        let onboarding = match onboarding_arg {
            Some(usize::MAX) => None,
            Some(n) => Some(n),
            None if !sh.settings.onboarded => Some(0),
            None => None,
        };
        let st = ui::UiState::new(&sh, !live, tab, onboarding);
        let shared: SharedRef = Arc::new(Mutex::new(sh));
        let (tray, hotkeys) = if live {
            if std::env::var("TARNKAPPE_DEBUG").is_ok() {
                eprintln!("start live");
            }
            crate::files::ensure_dirs();
            core::start_background(shared.clone());
            (tray::Tray::new(shared.clone()), tray::Hotkeys::new(shared.clone()))
        } else {
            (None, None)
        };
        App { shared, st, tray, _hotkeys: hotkeys, screenshot, frames: 0, shot_requested: false, hidden: background, light: None, force_light }
    }
}

/// Beispielzustand für den Vorschau-/Screenshot-Modus (keine echte Zwischenablage).
fn seed_preview(sh: &mut Shared) {
    use crate::core::LogKind;
    sh.settings.protection_on = true;
    sh.front.app.name = "ChatGPT".into();
    sh.front.is_ai = true;
    sh.front.mode = core::AppMode::Ai;
    sh.front.reason = "KI-App ChatGPT".into();
    let m = sh.mask_text(ui::SAMPLE);
    sh.stats.masked = 3;
    sh.stats.restored = 2;
    sh.stats.values = m.reps.len() as u32;
    sh.stats.files = 1;
    sh.log(LogKind::File, "Datei Angebot.docx: 9 Werte anonymisiert");
    sh.log(LogKind::Restored, "Mail: 4 Originalwerte wiederhergestellt");
    sh.log(LogKind::Masked, format!("ChatGPT: {} anonymisiert ({})", core::plural(m.reps.len(), "Wert", "Werte"), m.kinds_summary()));
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (show, quit, on, status) = {
            let mut sh = self.shared.lock().unwrap();
            let show = std::mem::take(&mut sh.show_window);
            let status = format!(
                "{} · {}",
                if sh.settings.protection_on { "Schutz aktiv" } else { "Schutz pausiert" },
                if sh.front.app.name.is_empty() { "–".to_string() } else { match sh.front.mode { core::AppMode::Ai => format!("{}: anonymisiert", sh.front.app.name), core::AppMode::Off => format!("{}: nicht angefasst", sh.front.app.name), core::AppMode::Normal => format!("{}: Originale", sh.front.app.name) } }
            );
            if show {
                sh.window_hidden = false;
            }
            (show, sh.quit, sh.settings.protection_on, status)
        };
        // Hell/Dunkel wie das System (oder laut Einstellung)
        let want_light = self.force_light.unwrap_or_else(|| {
            let pref = self.shared.lock().unwrap().settings.appearance.clone();
            match pref.as_str() {
                "light" => true,
                "dark" => false,
                _ => ctx.input(|i| i.raw.system_theme) == Some(egui::Theme::Light),
            }
        });
        if self.light != Some(want_light) {
            self.light = Some(want_light);
            ui::set_light(ctx, want_light);
        }
        if let Some(t) = self.tray.as_mut() {
            t.sync(on, status);
        }
        if show {
            self.hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // Fenster schließen = in die Menüleiste verkleinern (läuft weiter)
        if ctx.input(|i| i.viewport().close_requested()) && !quit && self.screenshot.is_none() && self.tray.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.st.redact.clear(ctx);
            #[cfg(target_os = "macos")]
            { self.st.pdf = Default::default(); }
            self.hidden = true;
            self.shared.lock().unwrap().window_hidden = true;
            platform::hide_app();
        }
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::draw(ui, &mut self.st, &self.shared);
        self.frames += 1;
        if let Some(path) = self.screenshot.clone() {
            ui.ctx().request_repaint();
            if self.frames >= 120 && !self.shot_requested {
                self.shot_requested = true;
                ui.ctx().request_screenshot(move |img| {
                    let [w, h] = img.resolution();
                    let bytes: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                        Some(buf) => {
                            if let Err(e) = buf.save(&path) {
                                eprintln!("Screenshot fehlgeschlagen: {e}");
                                std::process::exit(1);
                            }
                            std::process::exit(0);
                        }
                        None => std::process::exit(1),
                    }
                });
            }
        } else {
            // Anzeige aktuell halten (aktive App, Zwischenablage)
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<PathBuf> = None;
    let mut tab = ui::Tab::Home;
    let mut onboarding_arg: Option<usize> = None;
    let mut background = false;
    let mut force_light: Option<bool> = None;
    let mut size = [1120.0f32, 780.0];
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                screenshot = args.get(i + 1).map(PathBuf::from);
                i += 1;
            }
            "--make-icon" => {
                let dir = PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| "assets".into()));
                let _ = std::fs::create_dir_all(&dir);
                for sz in [16u32, 32, 64, 128, 256, 512, 1024] {
                    icon::save_png(&dir.join(format!("icon_{sz}.png")), sz, icon::app_icon(sz));
                }
                icon::save_png(&dir.join("tray_44.png"), 44, icon::template_icon(44));
                return Ok(());
            }
            "--tab" => {
                tab = match args.get(i + 1).map(|s| s.as_str()) {
                    #[cfg(target_os = "macos")]
                    Some("pdf") => ui::Tab::Pdf,
                    Some("redact") => ui::Tab::Redact,
                    Some("files") => ui::Tab::Files,
                    Some("vault") => ui::Tab::Vault,
                    Some("settings") => ui::Tab::Settings,
                    Some("apps") => ui::Tab::Apps,
                    Some("help") => ui::Tab::Help,
                    _ => ui::Tab::Home,
                };
                onboarding_arg = Some(usize::MAX);
                i += 1;
            }
            "--background" => background = true,
            "--light" => force_light = Some(true),
            "--dark" => force_light = Some(false),
            "--size" => {
                if let Some((w, h)) = args.get(i + 1).and_then(|v| v.split_once('x')) {
                    size = [w.parse().unwrap_or(1120.0), h.parse().unwrap_or(780.0)];
                }
                i += 1;
            }
            "--onboarding" => {
                onboarding_arg = Some(args.get(i + 1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1).min(1));
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let icon = {
        let img = image::load_from_memory(ui::ICON_PNG).map(|i| i.to_rgba8()).ok();
        match img {
            Some(i) => egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() },
            None => egui::IconData { rgba: icon::app_icon(64), width: 64, height: 64 },
        }
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Tarnkappe")
        .with_inner_size(size)
        .with_min_inner_size([900.0, 620.0])
        .with_icon(Arc::new(icon))
        .with_drag_and_drop(true)
        // Mac-Look: Inhalt bis unter die Fensterknöpfe, ohne sichtbare Titelleiste
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false);
    let shot = screenshot.is_some();
    if background && !shot {
        viewport = viewport.with_visible(false);
    }
    if shot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("Tarnkappe", options, Box::new(move |cc| Ok(Box::new(App::new(cc, Opts { screenshot, tab, onboarding: onboarding_arg, background: background && !shot, force_light })))))
}
