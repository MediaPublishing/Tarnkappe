//! Fenster im Mac-Stil: Übersicht, Dateien, Zuordnungen, Einstellungen.

use crate::feedback::{self, FeedbackKind};
use crate::updater;
use crate::core::{self, AiApp, AppMode, GuardStatus, LogKind, Shared, SharedRef};
use crate::detect::Kind;
use crate::files::{self, Mode};
use crate::platform;
use crate::vault;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2,
};
use std::time::{Instant, SystemTime};

/// Farben für Hell- und Dunkelmodus (wie macOS). Umschalten über `set_light`.
pub struct Pal {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub line: Color32,
    pub sep: Color32,
    pub field: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub button: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub edge: Color32,
    pub select: Color32,
    pub hover_row: Color32,
    pub off: Color32,
    pub dash: Color32,
    pub toast: Color32,
    pub light: bool,
}

pub const DARK: Pal = Pal {
    bg: Color32::from_rgb(0x1E, 0x1E, 0x20),
    sidebar: Color32::from_rgb(0x28, 0x28, 0x2B),
    card: Color32::from_rgb(0x2A, 0x2A, 0x2D),
    card2: Color32::from_rgb(0x3A, 0x3A, 0x3E),
    line: Color32::from_rgb(0x3A, 0x3A, 0x3E),
    sep: Color32::from_rgb(0x36, 0x36, 0x3A),
    field: Color32::from_rgb(0x1A, 0x1A, 0x1C),
    text: Color32::from_rgb(0xEC, 0xEC, 0xEE),
    muted: Color32::from_rgb(0x98, 0x98, 0x9D),
    button: Color32::from_rgb(0x4A, 0x4A, 0x4F),
    hover: Color32::from_rgb(0x55, 0x55, 0x5A),
    pressed: Color32::from_rgb(0x60, 0x60, 0x66),
    edge: Color32::from_rgba_premultiplied(10, 10, 10, 10),
    select: Color32::from_rgba_premultiplied(22, 22, 22, 22),
    hover_row: Color32::from_rgba_premultiplied(8, 8, 8, 8),
    off: Color32::from_rgb(0x4A, 0x4A, 0x4F),
    dash: Color32::from_rgb(0x55, 0x55, 0x5A),
    toast: Color32::from_rgb(0x3A, 0x3A, 0x3E),
    light: false,
};

pub const LIGHT: Pal = Pal {
    bg: Color32::from_rgb(0xF2, 0xF2, 0xF4),
    sidebar: Color32::from_rgb(0xE6, 0xE6, 0xE9),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    card2: Color32::from_rgb(0xE8, 0xE8, 0xEC),
    line: Color32::from_rgb(0xD8, 0xD8, 0xDC),
    sep: Color32::from_rgb(0xE5, 0xE5, 0xE8),
    field: Color32::from_rgb(0xF7, 0xF7, 0xF9),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    muted: Color32::from_rgb(0x6E, 0x6E, 0x73),
    button: Color32::from_rgb(0xE4, 0xE4, 0xE8),
    hover: Color32::from_rgb(0xD9, 0xD9, 0xDE),
    pressed: Color32::from_rgb(0xCC, 0xCC, 0xD2),
    edge: Color32::from_rgba_premultiplied(0, 0, 0, 16),
    select: Color32::from_rgba_premultiplied(0, 0, 0, 22),
    hover_row: Color32::from_rgba_premultiplied(0, 0, 0, 10),
    off: Color32::from_rgb(0xD5, 0xD5, 0xDA),
    dash: Color32::from_rgb(0xB8, 0xB8, 0xBE),
    toast: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    light: true,
};

static IS_LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Aktuelle Farben
pub fn p() -> &'static Pal {
    if IS_LIGHT.load(std::sync::atomic::Ordering::Relaxed) { &LIGHT } else { &DARK }
}

pub const ACCENT: Color32 = Color32::from_rgb(0x32, 0xD7, 0x4B);
pub const BLUE: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);
pub const VIOLET: Color32 = Color32::from_rgb(0xBF, 0x5A, 0xF2);
pub const AMBER: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x0A);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x45, 0x3A);

pub fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Name => Color32::from_rgb(0xBF, 0x5A, 0xF2),
        Kind::Email => Color32::from_rgb(0x0A, 0x84, 0xFF),
        Kind::Phone => Color32::from_rgb(0x32, 0xD7, 0x4B),
        Kind::Street => Color32::from_rgb(0xFF, 0x9F, 0x0A),
        Kind::City => Color32::from_rgb(0xFF, 0xD6, 0x0A),
        Kind::Iban => Color32::from_rgb(0xFF, 0x37, 0x5F),
        Kind::Card => Color32::from_rgb(0xFF, 0x45, 0x3A),
        Kind::SocialId => Color32::from_rgb(0xFF, 0x8C, 0x42),
        Kind::TaxId => Color32::from_rgb(0x66, 0xD4, 0xCF),
        Kind::Birthdate => Color32::from_rgb(0x64, 0xD2, 0xFF),
        Kind::Ip => Color32::from_rgb(0x8E, 0x8E, 0x93),
        Kind::Company => Color32::from_rgb(0x5E, 0x5C, 0xE6),
        Kind::Url => Color32::from_rgb(0x40, 0xC8, 0xE0),
        Kind::Custom => Color32::from_rgb(0xDA, 0x8F, 0xFF),
    }
}

/// Schriftstärken der Systemschrift (variable SF Pro)
pub trait Weight {
    fn semibold(self) -> RichText;
    fn medium(self) -> RichText;
    fn bold(self) -> RichText;
}

impl Weight for RichText {
    fn semibold(self) -> RichText {
        self.variation(b"wght", 600.0)
    }
    fn medium(self) -> RichText {
        self.variation(b"wght", 510.0)
    }
    fn bold(self) -> RichText {
        self.variation(b"wght", 700.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Redact,
    #[cfg(target_os = "macos")]
    Pdf,
    Files,
    Apps,
    Vault,
    Settings,
    Help,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Home => "Übersicht",
            Tab::Redact => "Text schwärzen",
            #[cfg(target_os = "macos")]
            Tab::Pdf => "PDF schwärzen",
            Tab::Files => "Dateien",
            Tab::Apps => "Apps",
            Tab::Vault => "Zuordnungen",
            Tab::Settings => "Einstellungen",
            Tab::Help => "Hilfe & Feedback",
        }
    }
}

pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");

pub const SAMPLE: &str = "Von: Anna Schneider <anna.schneider@beispiel.de>\nBetreff: Angebot Küchenumbau\n\nHallo Thomas\n\nvielen Dank für das Gespräch. Wie besprochen schicke ich dir die Unterlagen für den Umbau in der Hauptstraße 12, 10115 Berlin.\nDu erreichst mich unter 0171 2345678. Die Anzahlung bitte auf DE89 3704 0044 0532 0130 00.\n\nLiebe Grüße\nAnna Schneider";

/// Höhe der (unsichtbaren) Titelleiste mit den Fensterknöpfen
pub const TITLEBAR: f32 = 52.0;

pub struct UiState {
    pub tab: Tab,
    pub redact: crate::redact::Review,
    #[cfg(target_os = "macos")]
    pub pdf: crate::pdf_ui::Editor,
    /// Einführung: Schritt 0..1, None = normale Ansicht
    pub demo: Option<usize>,
    pub onboarding: Option<usize>,
    pub ob_ai: String,
    pub ob_mail: String,
    pub ob_answer: String,
    pub ob_copied: bool,
    pub reveal: bool,
    pub terms_buf: String,
    pub allow_buf: String,
    pub sites_buf: String,
    pub off_sites_buf: String,
    pub app_search: String,
    pub fb: feedback::Draft,
    pub toast: Option<(String, Instant)>,
    pub last_saved: String,
    pub last_save_check: Instant,
    pub preview_mode: bool,
}

impl UiState {
    pub fn new(sh: &Shared, preview_mode: bool, tab: Tab, onboarding: Option<usize>) -> Self {
        UiState {
            tab,
            #[cfg(target_os = "macos")]
            pdf: if preview_mode && tab == Tab::Pdf {
                std::env::var_os("TARNKAPPE_QA_PDF")
                    .map(|path|crate::pdf_ui::Editor::preview(path.into(),&sh.settings))
                    .unwrap_or_default()
            } else { Default::default() },
            redact: if preview_mode && tab == Tab::Redact { crate::redact::Review::example(sh) } else { Default::default() },
            demo: if preview_mode {
                std::env::var("TARNKAPPE_QA_DEMO").ok().and_then(|v| v.parse().ok()).filter(|n| *n < 4)
            } else { None },
            onboarding,
            ob_ai: String::new(),
            ob_mail: String::new(),
            ob_answer: String::new(),
            ob_copied: false,
            reveal: false,
            terms_buf: sh.settings.custom_terms.join("\n"),
            allow_buf: sh.settings.allow_terms.join("\n"),
            sites_buf: sh.settings.ai_sites.join("\n"),
            off_sites_buf: sh.settings.off_sites.join("\n"),
            app_search: String::new(),
            fb: feedback::Draft { include_tech: true, ..Default::default() },
            toast: None,
            last_saved: serde_json::to_string(&sh.settings).unwrap_or_default(),
            last_save_check: Instant::now(),
            preview_mode,
        }
    }
    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    pub fn restart_onboarding(&mut self) {
        self.onboarding = Some(0);
        self.ob_ai.clear();
        self.ob_mail.clear();
        self.ob_answer.clear();
        self.ob_copied = false;
    }
}

/// Systemschrift des Macs verwenden (wird nicht mitgeliefert, nur zur Laufzeit gelesen).
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, path: &str, family: egui::FontFamily| {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_string(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.entry(family).or_default().insert(0, name.to_string());
        }
    };
    add("sf", "/System/Library/Fonts/SFNS.ttf", egui::FontFamily::Proportional);
    add("sf-mono", "/System/Library/Fonts/SFNSMono.ttf", egui::FontFamily::Monospace);
    ctx.set_fonts(fonts);
}

pub fn apply_style(ctx: &egui::Context) {
    install_fonts(ctx);
    set_light(ctx, false);
}

/// Hell oder dunkel, passend zum System (oder zur Einstellung).
pub fn set_light(ctx: &egui::Context, light: bool) {
    IS_LIGHT.store(light, std::sync::atomic::Ordering::Relaxed);
    let c = p();
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = c.bg;
    v.window_fill = c.card;
    v.extreme_bg_color = c.field;
    v.faint_bg_color = c.card2;
    v.text_edit_bg_color = Some(c.field);
    v.override_text_color = Some(c.text);
    v.selection.bg_fill = BLUE.gamma_multiply(if light { 0.25 } else { 0.45 });
    v.selection.stroke = Stroke::new(1.0, BLUE);
    v.hyperlink_color = BLUE;
    v.window_stroke = Stroke::new(1.0, c.line);
    let r = CornerRadius::same(6);
    let edge = if light { Stroke::new(1.0, c.line) } else { Stroke::NONE };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.sep);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.inactive.bg_fill = c.button;
    v.widgets.inactive.weak_bg_fill = c.button;
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.bg_stroke = edge;
    v.widgets.inactive.fg_stroke.color = c.text;
    v.widgets.hovered.bg_fill = c.hover;
    v.widgets.hovered.weak_bg_fill = c.hover;
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.bg_stroke = edge;
    v.widgets.hovered.fg_stroke.color = c.text;
    v.widgets.active.bg_fill = c.pressed;
    v.widgets.active.weak_bg_fill = c.pressed;
    v.widgets.active.corner_radius = r;
    v.widgets.active.fg_stroke.color = c.text;
    v.widgets.open.corner_radius = r;
    ctx.set_theme(if light { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(11.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(22.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    });
}

// ---------- Bausteine ----------

/// Gruppierte Fläche wie in den Systemeinstellungen
pub(crate) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().edge))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(Layout::top_down(Align::Min), add).inner
        })
        .inner
}

/// Gruppe aus Zeilen (ohne Innenabstand oben/unten, Trennlinien über `sep`)
pub(crate) fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().edge))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.with_layout(Layout::top_down(Align::Min), add).inner
        })
        .inner
}

pub(crate) fn sep(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, p().sep));
}

/// Eine Zeile: links Titel (+ Untertitel), rechts Bedienelemente.
pub(crate) fn row(ui: &mut Ui, head: &str, sub: &str, right_w: f32, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(if sub.is_empty() { 40.0 } else { 50.0 });
        ui.vertical(|ui| {
            ui.add_space(if sub.is_empty() { 11.0 } else { 8.0 });
            ui.set_max_width((ui.available_width() - right_w).max(120.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(head).size(13.5).color(p().text));
            if !sub.is_empty() {
                ui.label(RichText::new(sub).size(11.5).color(p().muted));
            }
            ui.add_space(if sub.is_empty() { 9.0 } else { 8.0 });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
}

pub(crate) fn section(ui: &mut Ui, t: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(t).size(13.0).semibold().color(p().text));
    ui.add_space(4.0);
}


pub(crate) fn muted(ui: &mut Ui, t: impl Into<String>) {
    ui.label(RichText::new(t.into()).color(p().muted).size(12.0));
}

/// Kleines farbiges Etikett (gezeichnet, damit es in Zeilen nicht mitwächst)
pub(crate) fn chip(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.5), color);
    let size = galley.size() + vec2(12.0, 4.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(5), color.gamma_multiply(0.18));
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
}

pub(crate) fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE).medium()).fill(BLUE).corner_radius(CornerRadius::same(6)))
}

pub(crate) fn secondary(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(p().text)).fill(p().button).corner_radius(CornerRadius::same(6)))
}

/// Schalter im Mac-Stil
pub fn toggle(ui: &mut Ui, on: &mut bool, scale: f32) -> egui::Response {
    let h = 20.0 * scale;
    let size = vec2(h * 1.75, h);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let radius = 0.5 * rect.height();
    let bg = lerp(p().off, BLUE, t);
    ui.painter().rect_filled(rect, radius, bg);
    let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    ui.painter().circle_filled(pos2(cx, rect.center().y + 0.6), radius * 0.86, Color32::from_black_alpha(50));
    ui.painter().circle_filled(pos2(cx, rect.center().y), radius * 0.84, Color32::WHITE);
    resp
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub(crate) fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    if s < 5 {
        "gerade eben".into()
    } else if s < 60 {
        format!("vor {s} s")
    } else if s < 3600 {
        format!("vor {} min", s / 60)
    } else {
        format!("vor {} h", s / 3600)
    }
}

/// Logo aus dem App-Symbol
pub(crate) fn logo(ui: &mut Ui, size: f32) {
    let id = egui::Id::unique("app-logo-texture");
    let tex: Option<egui::TextureHandle> = ui.ctx().data(|d| d.get_temp(id));
    let tex = match tex {
        Some(t) => t,
        None => {
            let img = image::load_from_memory(ICON_PNG).map(|i| i.to_rgba8()).unwrap_or_default();
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            let t = ui.ctx().load_texture("app-logo", ci, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    // Symbol hat Rand (Apple-Raster): etwas größer zeichnen
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let r = rect.expand(size * 0.12);
    ui.painter().image(tex.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Farbiges Symbol-Quadrat wie in den Systemeinstellungen
#[derive(Clone, Copy)]
pub enum Icon {
    Shield,
    Folder,
    Key,
    Gear,
    Doc,
    Offline,
    Apps,
    Help,
}

/// Farbiges Symbol-Quadrat wie in den Systemeinstellungen, mit gezeichnetem weißem Symbol.
pub(crate) fn icon_tile(ui: &Ui, center: egui::Pos2, icon: Icon, col: Color32, size: f32) {
    let p = ui.painter();
    let r = egui::Rect::from_center_size(center, Vec2::splat(size));
    p.rect_filled(r, CornerRadius::same((size * 0.24) as u8), col);
    let s = size;
    let at = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    let w = Color32::WHITE;
    match icon {
        Icon::Shield => {
            let pts = vec![at(-0.27, -0.30), at(0.0, -0.36), at(0.27, -0.30), at(0.25, 0.04), at(0.0, 0.33), at(-0.25, 0.04)];
            p.add(egui::Shape::convex_polygon(pts, w, Stroke::NONE));
            p.line_segment([at(-0.11, -0.01), at(-0.02, 0.09)], Stroke::new(s * 0.07, col));
            p.line_segment([at(-0.02, 0.09), at(0.13, -0.11)], Stroke::new(s * 0.07, col));
        }
        Icon::Folder => {
            p.rect_filled(egui::Rect::from_min_max(at(-0.32, -0.26), at(-0.02, -0.12)), CornerRadius::same((s * 0.05) as u8), w);
            p.rect_filled(egui::Rect::from_min_max(at(-0.32, -0.18), at(0.32, 0.26)), CornerRadius::same((s * 0.06) as u8), w);
        }
        Icon::Key => {
            p.circle_stroke(at(-0.15, 0.0), s * 0.13, Stroke::new(s * 0.08, w));
            p.line_segment([at(-0.02, 0.0), at(0.33, 0.0)], Stroke::new(s * 0.08, w));
            p.line_segment([at(0.22, 0.0), at(0.22, 0.13)], Stroke::new(s * 0.08, w));
            p.line_segment([at(0.31, 0.0), at(0.31, 0.10)], Stroke::new(s * 0.08, w));
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::PI / 4.0;
                let (sn, cs) = a.sin_cos();
                p.line_segment([at(cs * 0.18, sn * 0.18), at(cs * 0.33, sn * 0.33)], Stroke::new(s * 0.11, w));
            }
            p.circle_filled(center, s * 0.24, w);
            p.circle_filled(center, s * 0.10, col);
        }
        Icon::Doc => {
            p.rect_filled(egui::Rect::from_min_max(at(-0.24, -0.32), at(0.24, 0.32)), CornerRadius::same((s * 0.06) as u8), w);
            for y in [-0.14, 0.0, 0.14] {
                p.line_segment([at(-0.13, y), at(0.13, y)], Stroke::new(s * 0.045, col));
            }
        }
        Icon::Apps => {
            for (x, y) in [(-0.15, -0.15), (0.15, -0.15), (-0.15, 0.15), (0.15, 0.15)] {
                p.rect_filled(egui::Rect::from_center_size(at(x, y), Vec2::splat(s * 0.22)), CornerRadius::same((s * 0.05) as u8), w);
            }
        }
        Icon::Help => {
            p.circle_stroke(center, s * 0.27, Stroke::new(s * 0.08, w));
            p.text(at(0.0, 0.01), egui::Align2::CENTER_CENTER, "?", FontId::proportional(s * 0.42), w);
        }
        Icon::Offline => {
            p.circle_stroke(center, s * 0.26, Stroke::new(s * 0.08, w));
            p.line_segment([at(-0.30, -0.30), at(0.30, 0.30)], Stroke::new(s * 0.08, w));
        }
    }
}

// ---------- Fenster ----------

pub fn draw(ui: &mut Ui, st: &mut UiState, shared: &SharedRef) {
    // Dateien per Drag & Drop
    let dropped: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    #[cfg(target_os = "macos")]
    let dropped = if st.tab == Tab::Pdf && !dropped.is_empty() {
        let sh = shared.lock().unwrap();
        if sh.live { st.pdf.drop_files(ui.ctx(), dropped, &sh.settings); }
        Vec::new()
    } else { dropped };
    if !dropped.is_empty() {
        if st.onboarding.is_none() {
            st.tab = Tab::Files;
        }
        let s = shared.clone();
        std::thread::spawn(move || {
            for p in dropped {
                files::process(&s, &p, None);
            }
        });
    }
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());

    let mut guard = shared.lock().unwrap();
    let sh: &mut Shared = &mut guard;

    if st.demo.is_some() {
        crate::demo::draw(ui, st);
    } else if st.onboarding.is_some() {
        crate::onboarding::draw(ui, st, sh);
    } else {
        main_view(ui, st, sh, shared, hovering);
    }

    if st.tab != Tab::Redact && !st.redact.is_empty() { st.redact.clear(ui.ctx()); }

    // Fenster an der (unsichtbaren) Titelleiste verschieben
    let full = ui.ctx().content_rect();
    let bar = egui::Rect::from_min_size(full.min, vec2(full.width(), 38.0));
    let resp = ui.interact(bar, egui::Id::unique("titlebar-drag"), Sense::click_and_drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }

    autosave_and_toast(ui, st, sh);
}

fn main_view(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef, hovering: bool) {
    egui::Panel::left("nav")
        .exact_size(212.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p().sidebar).inner_margin(Margin { left: 10, right: 10, top: TITLEBAR as i8, bottom: 14 }))
        .show(ui, |ui| sidebar(ui, st, sh));

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p().bg).inner_margin(Margin { left: 28, right: 28, top: 14, bottom: 8 }))
        .show(ui, |ui| {
            // Seitentitel in der Titelleiste
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 26.0), Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new(st.tab.title()).size(15.0).semibold().color(p().text));
            });
            ui.add_space(14.0);
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            // Nur für Bildschirmfotos: TARNKAPPE_QA_SCROLL=<Pixel> scrollt den Inhalt
            if let Some(y) = std::env::var("TARNKAPPE_QA_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                area = area.vertical_scroll_offset(y);
            }
            area.show(ui, |ui| {
                let w = ui.available_width().min(760.0);
                let pad = ((ui.available_width() - w) / 2.0).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        match st.tab {
                            Tab::Home => home(ui, st, sh, shared),
                            Tab::Redact => crate::redact::draw(ui, st, sh),
                            #[cfg(target_os = "macos")]
                            Tab::Pdf => st.pdf.draw(ui, &sh.settings, sh.live),
                            Tab::Files => files_view(ui, st, sh, hovering, shared),
                            Tab::Apps => apps_view(ui, st, sh),
                            Tab::Vault => vault_view(ui, st, sh),
                            Tab::Settings => settings_view(ui, st, sh, shared),
                            Tab::Help => help_view(ui, st, sh, shared),
                        }
                        ui.add_space(16.0);
                    });
                });
            });
        });
}

fn autosave_and_toast(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    // Einstellungen automatisch sichern
    if st.last_save_check.elapsed().as_secs_f32() > 1.0 && sh.live {
        st.last_save_check = Instant::now();
        let now = serde_json::to_string(&sh.settings).unwrap_or_default();
        if now != st.last_saved {
            sh.settings.save();
            st.last_saved = now;
        }
    }

    if let Some((msg, t)) = &st.toast {
        if t.elapsed().as_secs_f32() < 2.5 {
            let msg = msg.clone();
            egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(p().toast)
                    .stroke(Stroke::new(1.0, p().edge))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(16, 9))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(90) })
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(p().text));
                    });
            });
            ui.ctx().request_repaint();
        } else {
            st.toast = None;
        }
    }
}

fn sidebar(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        logo(ui, 26.0);
        ui.add_space(2.0);
        ui.label(RichText::new("Tarnkappe").size(15.0).semibold().color(p().text));
    });
    ui.add_space(16.0);
    let items = [
        (Tab::Home, Icon::Shield, Color32::from_rgb(0x30, 0xB0, 0x50), "Übersicht"),
        (Tab::Redact, Icon::Doc, Color32::from_rgb(102, 76, 189), "Text schwärzen"),
        #[cfg(target_os = "macos")]
        (Tab::Pdf, Icon::Doc, Color32::from_rgb(196, 55, 70), "PDF schwärzen"),
        (Tab::Files, Icon::Folder, BLUE, "Dateien"),
        (Tab::Apps, Icon::Apps, VIOLET, "Apps"),
        (Tab::Vault, Icon::Key, AMBER, "Zuordnungen"),
        (Tab::Settings, Icon::Gear, Color32::from_rgb(0x8E, 0x8E, 0x93), "Einstellungen"),
        (Tab::Help, Icon::Help, Color32::from_rgb(0x2D, 0xB5, 0xC8), "Hilfe & Feedback"),
    ];
    for (tab, glyph, col, label) in items {
        let selected = st.tab == tab;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let fill = if selected {
            p().select
        } else if resp.hovered() {
            p().hover_row
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
        icon_tile(ui, rect.left_center() + vec2(18.0, 0.0), glyph, col, 21.0);
        ui.painter().text(rect.left_center() + vec2(36.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(13.5), p().text);
        if tab == Tab::Help && matches!(sh.update, updater::UpdateStatus::Available(_) | updater::UpdateStatus::Ready) {
            ui.painter().circle_filled(rect.right_center() - vec2(14.0, 0.0), 4.5, BLUE);
        }
        if tab == Tab::Vault && sh.vault.len() > 0 {
            ui.painter().text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, sh.vault.len().to_string(), FontId::proportional(12.0), p().muted);
        }
        if resp.clicked() {
            st.tab = tab;
        }
        ui.add_space(1.0);
    }

    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(2.0);
        let on = sh.settings.protection_on;
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, if on { ACCENT } else { AMBER });
            ui.label(RichText::new(if on { "Schutz aktiv" } else { "Schutz pausiert" }).size(12.0).color(p().muted));
        });
        if sh.settings.local_ai {
            let txt = match sh.llm_ready() {
                Some((s, m)) => format!("Lokale KI: {} · {}", s.provider.name(), short_model(&m)),
                None => "Lokale KI: nicht erreichbar".into(),
            };
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(txt).size(11.5).color(p().muted));
            });
        }
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("🔒 Alles bleibt auf diesem Mac").size(11.5).color(p().muted));
        });
    });
}

fn short_model(m: &str) -> String {
    m.trim_end_matches(":latest").to_string()
}

pub(crate) fn set_protection(sh: &mut Shared, on: bool) {
    sh.set_protection(on);
    sh.log(LogKind::Info, if on { "Schutz eingeschaltet" } else { "Schutz pausiert, Zwischenablage bleibt unverändert" });
}

// ---------- Übersicht ----------

fn home(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef) {
    if st.preview_mode {
        muted(ui, "Vorschau mit Beispielwerten, die Zwischenablage bleibt unberührt.");
        ui.add_space(6.0);
    }

    // 1) Status mit einem Schalter
    let on = sh.settings.protection_on;
    let front = sh.last_other_state.as_ref().unwrap_or(&sh.front).clone();
    let ai_front = front.is_ai && !front.app.name.is_empty();
    let sub = if !on {
        "Tarnkappe passt die Zwischenablage gerade nicht an."
    } else {
        "Prüfe vor dem Senden, ob alle sensiblen Stellen ersetzt sind."
    };
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, p().edge))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(20, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                logo(ui, 54.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 80.0);
                    ui.add_space(4.0);
                    ui.label(RichText::new(if on { "Schutz aktiv" } else { "Pausiert" }).size(22.0).bold().color(if on { p().text } else { AMBER }));
                    ui.label(RichText::new(sub).size(13.0).color(p().muted));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut v = on;
                    if toggle(ui, &mut v, 1.3).changed() {
                        set_protection(sh, v);
                    }
                });
            });
        });

    // 2) Nur wenn etwas fehlt: Hinweise
    issues(ui, st, sh, shared);

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if secondary(ui, "Demo ansehen").clicked() { st.demo = Some(0); }
        muted(ui, "Von Gmail zu ChatGPT und zurück in vier Schritten");
    });
    section(ui, "Jetzt");
    group(ui, |ui| {
        let app = if front.app.name.is_empty() { "–".to_string() } else { front.app.name.clone() };
        let mut goto_apps = false;
        row(ui, "Letztes Ziel", &front.reason, 360.0, |ui| {
            if !front.app.name.is_empty() && ui.link(RichText::new("Regel ändern").size(12.0)).clicked() {
                goto_apps = true;
            }
            ui.add_space(6.0);
            if !on {
                chip(ui, "Pausiert", AMBER);
            } else if ai_front && front.reason.starts_with("Tab ") {
                chip(ui, "Tab unbekannt", AMBER);
            } else if ai_front {
                chip(ui, "KI · Platzhalter", VIOLET);
            } else if front.mode == AppMode::Off && !front.app.name.is_empty() {
                chip(ui, "Nicht angefasst", AMBER);
            } else if !front.app.name.is_empty() {
                chip(ui, "Originale", p().muted);
            }
            ui.label(RichText::new(app).color(p().text).medium());
        });
        if goto_apps {
            st.tab = Tab::Apps;
        }
        sep(ui);
        let (state, preview) = if st.preview_mode {
            ("Anonymisiert · 8 Werte".to_string(), "Von: [NAME_1] <[EMAIL_1]> … Hallo [NAME_2] …".to_string())
        } else {
            core::clip_status(sh)
        };
        row(ui, "Zwischenablage", &preview, 300.0, |ui| {
            ui.label(RichText::new(state).color(p().text).medium());
        });
        if sh.settings.local_ai {
            sep(ui);
            let (txt, col) = match (sh.llm_ready(), &sh.llm.error) {
                (Some(_), _) if sh.llm.busy => ("prüft gerade …".to_string(), BLUE),
                (Some(_), Some(e)) => (e.clone(), AMBER),
                (Some((_, m)), None) => (sh.llm.last.clone().map(|l| format!("{} · {l}", short_model(&m))).unwrap_or_else(|| format!("{} bereit", short_model(&m))), ACCENT),
                (None, _) if !sh.llm.searched => ("sucht …".to_string(), p().muted),
                (None, _) => ("nicht gefunden".to_string(), AMBER),
            };
            row(ui, "Lokale KI", "", 320.0, |ui| {
                ui.label(RichText::new(txt).color(col));
            });
        }
    });

    // 4) Verlauf
    section(ui, "Verlauf");
    group(ui, |ui| {
        if sh.log.is_empty() {
            row(ui, "Noch nichts passiert", "Kopiere einen Text mit Kontaktdaten und füge ihn in ChatGPT ein.", 0.0, |_| {});
        }
        for (i, e) in sh.log.iter().take(6).enumerate() {
            if i > 0 {
                sep(ui);
            }
            let col = match e.kind {
                LogKind::Masked => VIOLET,
                LogKind::Restored => ACCENT,
                LogKind::Original => BLUE,
                LogKind::File => AMBER,
                LogKind::Info => p().muted,
                LogKind::Warn => RED,
            };
            ui.horizontal(|ui| {
                ui.set_min_height(36.0);
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, col);
                ui.add_space(2.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(ago(e.at)).size(11.5).color(p().muted));
                    ui.add_space(8.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&e.text).color(p().text)).truncate()).on_hover_text(&e.text);
                    });
                });
            });
        }
    });
    ui.add_space(10.0);
    muted(ui, "Tipp: ⌃⌥⌘V fügt ausnahmsweise das Original ein. Fenster schließen: Tarnkappe läuft in der Menüleiste weiter.");
}

/// Fehlende Freigaben oder ausgeschalteter Schutz, nur wenn relevant.
fn issues(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef) {
    let blocked = blocked_browsers(sh);
    let needs_ax = matches!(sh.guard, GuardStatus::NeedsPermission(_));
    if let updater::UpdateStatus::Available(i) = &sh.update {
        let v = i.version.clone();
        ui.add_space(10.0);
        let mut go = false;
        group(ui, |ui| {
            row(ui, &format!("Neue Version {v} verfügbar"), "Geprüft und signiert, Installation mit einem Klick.", 120.0, |ui| {
                if primary(ui, "Ansehen").clicked() {
                    go = true;
                }
            });
        });
        if go {
            st.tab = Tab::Help;
        }
    }
    if blocked.is_empty() && !needs_ax {
        return;
    }
    ui.add_space(10.0);
    group(ui, |ui| {
        let mut first = true;
        if !blocked.is_empty() {
            first = false;
            warn_row(ui, &format!("{}: Tab-Adresse nicht lesbar", blocked.join(", ")), "Bis zur Freigabe maskiert Tarnkappe vorsorglich in allen Tabs.", "Erlaubnis geben", || platform::open_automation_settings());
        }
        if needs_ax {
            if !first {
                sep(ui);
            }
            let s = shared.clone();
            warn_row(ui, "Freigabe für sicheres Einfügen fehlt", "Bedienungshilfen → Tarnkappe einschalten.", "Öffnen", move || {
                platform::open_accessibility_settings();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(8));
                    core::start_guard(s);
                });
            });
        }
    });
}

fn warn_row(ui: &mut Ui, head: &str, sub: &str, button: &str, on_click: impl FnOnce()) {
    ui.horizontal(|ui| {
        ui.set_min_height(50.0);
        ui.label(RichText::new("⚠").size(16.0).color(AMBER));
        ui.vertical(|ui| {
            ui.add_space(8.0);
            ui.set_max_width((ui.available_width() - 150.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(head).color(p().text).medium());
            ui.label(RichText::new(sub).size(11.5).color(p().muted));
            ui.add_space(8.0);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if secondary(ui, button).clicked() {
                on_click();
            }
        });
    });
}

fn blocked_browsers(sh: &Shared) -> Vec<String> {
    sh.browser_access
        .iter()
        .filter(|(_, ok)| !**ok)
        .map(|(b, _)| platform::BROWSERS.iter().find(|x| x.bundle == b).map(|x| x.script_name.to_string()).unwrap_or_else(|| b.clone()))
        .collect()
}

/// Prüfung in Echtzeit für die Einführung: Schutz an? Wurde die zuletzt aktive App erkannt?
pub(crate) fn live_check(ui: &mut Ui, sh: &mut Shared) {
    let blocked = blocked_browsers(sh);
    ui.horizontal_wrapped(|ui| {
        if !sh.settings.protection_on {
            chip(ui, "Schutz ist aus", AMBER);
            if ui.small_button("Einschalten").clicked() {
                set_protection(sh, true);
            }
        }
        if !blocked.is_empty() {
            chip(ui, &format!("{}: Erlaubnis fehlt", blocked.join(", ")), AMBER);
            if ui.small_button("Erlaubnis geben").clicked() {
                platform::open_automation_settings();
            }
        }
        match sh.last_other_state.clone() {
            Some(f) => {
                let place = match &f.url_host {
                    Some(h) => format!("{} · {}", f.app.name, h),
                    None => f.app.name.clone(),
                };
                ui.label(RichText::new(format!("Zuletzt: {place}")).color(p().muted));
                if f.is_ai && f.url_host.is_none() && f.reason.starts_with("Tab ") {
                    chip(ui, "Tab unbekannt · Platzhalter", AMBER);
                } else if f.is_ai {
                    chip(ui, "✔ KI erkannt", ACCENT);
                } else if f.mode == AppMode::Off {
                    chip(ui, "Regel: nicht anfassen", AMBER);
                } else if f.reason.contains("Erlaubnis") {
                    chip(ui, "Tab nicht lesbar", AMBER);
                } else if platform::browser(&f.app.bundle).is_some() || platform::OPAQUE_BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(&f.app.bundle)) {
                    chip(ui, "keine KI-Website", p().muted);
                } else {
                    chip(ui, "normale App", p().muted);
                }
            }
            None => {
                ui.label(RichText::new("Wechsle zu ChatGPT und komm zurück, dann siehst du hier, ob es erkannt wurde.").color(p().muted));
            }
        }
    });
}

// ---------- Dateien ----------

fn files_view(ui: &mut Ui, _st: &mut UiState, sh: &mut Shared, hovering: bool, shared: &SharedRef) {
    // Ablagefläche
    let h = 168.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let col = if hovering { BLUE } else { p().dash };
    ui.painter().rect_filled(rect, CornerRadius::same(14), if hovering { BLUE.gamma_multiply(0.12) } else { p().card });
    let r = rect.shrink(1.0);
    let dash = |a: egui::Pos2, b: egui::Pos2| egui::Shape::dashed_line(&[a, b], Stroke::new(1.5, col), 7.0, 5.0);
    for s in [
        dash(r.left_top() + vec2(14.0, 0.0), r.right_top() - vec2(14.0, 0.0)),
        dash(r.left_bottom() + vec2(14.0, 0.0), r.right_bottom() - vec2(14.0, 0.0)),
        dash(r.left_top() + vec2(0.0, 14.0), r.left_bottom() - vec2(0.0, 14.0)),
        dash(r.right_top() + vec2(0.0, 14.0), r.right_bottom() - vec2(0.0, 14.0)),
    ] {
        ui.painter().extend(s);
    }
    icon_tile(ui, rect.center() - vec2(0.0, 30.0), Icon::Doc, BLUE, 40.0);
    ui.painter().text(rect.center() + vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, if hovering { "Loslassen" } else { "Dateien oder Ordner hierher ziehen" }, FontId::proportional(15.0), p().text);
    ui.painter().text(rect.center() + vec2(0.0, 34.0), egui::Align2::CENTER_CENTER, "Word, Excel, PowerPoint, PDF als Text, CSV, E-Mail", FontId::proportional(12.0), p().muted);
    ui.add_space(6.0);
    muted(ui, "Du bekommst eine anonymisierte Kopie zum Hochladen. Ein KI-Ergebnis mit Platzhaltern wird wieder zum Original. Bei Ordnern entsteht ein Ordner mit derselben Struktur.");

    #[cfg(target_os = "macos")]
    if ui.link("PDF mit Layout behalten oder Scan schwärzen? Zu „PDF schwärzen“").clicked() {
        _st.tab = Tab::Pdf;
    }
    section(ui, "Was ersetzt wird");
    group(ui, |ui| {
        let mut scope = if sh.settings.file_only_terms { "terms".to_string() } else { "auto".to_string() };
        let sub = if sh.settings.file_only_terms {
            "Nur deine Begriffe werden ersetzt, im Inhalt und im Dateinamen. Alles andere bleibt, wie es ist."
        } else {
            "Namen, Adressen, E-Mails, Telefonnummern und mehr werden automatisch erkannt."
        };
        row(ui, "Bei Dateien und Ordnern", sub, 290.0, |ui| {
            segmented(ui, &mut scope, &[("terms", "Nur bestimmte Begriffe"), ("auto", "Alles Persönliche")]);
        });
        sh.settings.file_only_terms = scope == "terms";
        if sh.settings.file_only_terms {
            sep(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.add(egui::TextEdit::singleline(&mut sh.settings.file_terms).hint_text("z. B. Alfred, Projekt Phoenix, Muster AG").desired_width(ui.available_width() - 14.0));
            });
            ui.add_space(4.0);
            let n = sh.settings.file_term_list().len();
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                if n == 0 {
                    chip(ui, "Noch kein Begriff: Dateien würden unverändert kopiert", AMBER);
                } else {
                    muted(ui, format!("{} · durch Komma trennen · Gross- und Kleinschreibung egal", core::plural(n, "Begriff", "Begriffe")));
                }
            });
            ui.add_space(8.0);
        }
    });

    section(ui, "Ablage-Ordner");
    group(ui, |ui| {
        let sub = format!("Alles in »{}« wird automatisch verarbeitet.", files::inbox().display());
        row(ui, "Ordner beobachten", &sub, 200.0, |ui| {
            let mut on = sh.settings.watch_folder;
            if toggle(ui, &mut on, 1.0).changed() {
                sh.settings.watch_folder = on;
            }
            if secondary(ui, "Im Finder zeigen").clicked() {
                files::ensure_dirs();
                platform::open_path(&core::drop_root());
            }
        });
    });

    section(ui, "Rechtsklick im Finder");
    group(ui, |ui| {
        let on = crate::quick::installed();
        let sub = if on {
            "Eingerichtet: Rechtsklick auf eine Datei → Schnellaktionen → »Mit Tarnkappe anonymisieren«. Der Text kommt anonymisiert in die Zwischenablage."
        } else {
            "Rechtsklick auf eine Text-, Word-, Excel-, PowerPoint- oder PDF-Datei legt ihren Text anonymisiert in die Zwischenablage."
        };
        row(ui, "Schnellaktion »Mit Tarnkappe anonymisieren«", sub, 200.0, |ui| {
            if on {
                if secondary(ui, "Entfernen").clicked() {
                    match crate::quick::uninstall() {
                        Ok(()) => sh.log(LogKind::Info, "Schnellaktion entfernt (liegt im Papierkorb)"),
                        Err(e) => sh.log(LogKind::Warn, format!("Schnellaktion: {e}")),
                    }
                }
            } else if primary(ui, "Einrichten").clicked() {
                match crate::quick::install() {
                    Ok(()) => sh.log(LogKind::Info, "Schnellaktion im Finder eingerichtet"),
                    Err(e) => sh.log(LogKind::Warn, format!("Schnellaktion: {e}")),
                }
            }
        });
    });
    muted(ui, "Wie bei jeder Kopie gilt danach die Automatik: In KI-Apps fügst du die anonymisierte Fassung ein, in anderen Apps die Originale. Erscheint der Eintrag nicht, in den Systemeinstellungen unter Tastatur → Tastaturkurzbefehle → Dienste einschalten.");

    section(ui, "Verarbeitet");
    let mut copy: Option<std::path::PathBuf> = None;
    group(ui, |ui| {
        if sh.files.is_empty() {
            row(ui, "Noch keine Dateien", "", 0.0, |_| {});
        }
        for (i, f) in sh.files.iter().enumerate() {
            if i > 0 {
                sep(ui);
            }
            let sub = if !f.ok {
                f.note.clone()
            } else {
                let mut s = format!("{} · {}", ago(f.at), core::plural(f.count, "Wert", "Werte"));
                if !f.note.is_empty() {
                    s.push_str(&format!(" · {}", f.note));
                }
                s
            };
            row(ui, &f.name, &sub, 260.0, |ui| {
                if let (true, Some(out)) = (f.ok, &f.output) {
                    if secondary(ui, "Zeigen").clicked() {
                        platform::reveal_path(out);
                    }
                    if !out.is_dir() && secondary(ui, "Kopieren").on_hover_text("Datei in die Zwischenablage, dann im Chat Cmd+V").clicked() {
                        copy = Some(out.clone());
                    }
                }
                match (f.ok, f.mode) {
                    (false, _) => chip(ui, "Fehler", RED),
                    (true, Mode::Anonymize) if f.output.is_none() => chip(ui, "in Zwischenablage", VIOLET),
                    (true, Mode::Anonymize) => chip(ui, "anonymisiert", VIOLET),
                    (true, Mode::Restore) => chip(ui, "wiederhergestellt", ACCENT),
                }
            });
        }
    });
    if let Some(p) = copy {
        let s = shared.clone();
        std::thread::spawn(move || {
            let ok = platform::copy_files(&[p]);
            let mut sh = s.lock().unwrap();
            sh.log(if ok { LogKind::File } else { LogKind::Warn }, if ok { "Datei kopiert, im Chat mit Cmd+V einfügen" } else { "Datei konnte nicht kopiert werden" });
        });
    }
    ui.add_space(8.0);
    muted(ui, "Dateien, die du direkt aus dem Finder in ChatGPT ziehst, sieht Tarnkappe nicht. Bilder und Scans werden nicht erkannt.");
}

// ---------- Zuordnungen ----------

fn vault_view(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    muted(ui, "Welcher Platzhalter für welchen Wert steht. Nur im Arbeitsspeicher, beim Beenden ist alles weg.");
    ui.add_space(8.0);
    group(ui, |ui| {
        row(ui, "Originalwerte anzeigen", "", 60.0, |ui| {
            toggle(ui, &mut st.reveal, 1.0);
        });
        sep(ui);
        row(ui, "Automatisch vergessen nach", "", 200.0, |ui| {
            let label = |h: u32| if h == 0 { "Beenden der App".to_string() } else { format!("{h} Stunden") };
            egui::ComboBox::from_id_salt("forget").selected_text(label(sh.settings.forget_hours)).show_ui(ui, |ui| {
                for h in [1, 4, 12, 24, 0] {
                    ui.selectable_value(&mut sh.settings.forget_hours, h, label(h));
                }
            });
        });
    });
    ui.add_space(14.0);
    group(ui, |ui| {
        if sh.vault.len() == 0 {
            row(ui, "Noch keine Zuordnungen", "Sie entstehen beim ersten Einfügen in eine KI-App.", 0.0, |_| {});
            return;
        }
        let mut remove: Option<String> = None;
        ui.add_space(8.0);
        egui::Grid::new("vault").num_columns(4).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
            for h in ["Platzhalter", "Originalwert", "Zuletzt", ""] {
                ui.label(RichText::new(h).size(11.5).color(p().muted));
            }
            ui.end_row();
            for e in sh.vault.entries() {
                ui.label(RichText::new(&e.token).monospace().color(kind_color(e.kind)));
                ui.label(RichText::new(if st.reveal { e.original.clone() } else { vault::obscure(&e.original) }).monospace());
                ui.label(RichText::new(ago(e.last_used)).size(11.5).color(p().muted));
                if ui.add(egui::Button::new(RichText::new("×").color(p().muted)).frame(false)).on_hover_text("Vergessen").clicked() {
                    remove = Some(e.token.clone());
                }
                ui.end_row();
            }
        });
        ui.add_space(8.0);
        if let Some(t) = remove {
            sh.forget(Some(&t));
        }
    });
    if sh.vault.len() > 0 {
        ui.add_space(10.0);
        if ui.add(egui::Button::new(RichText::new("Alle vergessen").color(RED)).fill(p().button)).clicked() {
            sh.forget(None);
            sh.log(LogKind::Info, "Alle Zuordnungen vergessen");
        }
    }
}

// ---------- Einstellungen ----------

fn settings_view(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef) {
    section_first(ui, "Allgemein");
    group(ui, |ui| {
        row(ui, "Schutz", "In KI-Apps nur Platzhalter, überall sonst Originale.", 60.0, |ui| {
            let mut v = sh.settings.protection_on;
            if toggle(ui, &mut v, 1.0).changed() {
                set_protection(sh, v);
            }
        });
        sep(ui);
        row(ui, "Tastenkürzel", "⌃⌥⌘V fügt das Original ein, ⌃⌥⌘A die anonymisierte Fassung.", 60.0, |ui| {
            toggle(ui, &mut sh.settings.hotkeys, 1.0);
        });
        sep(ui);
        let needs = matches!(sh.guard, GuardStatus::NeedsPermission(_));
        let before = sh.settings.paste_guard;
        row(ui, "Sicheres Einfügen", if needs { "Braucht die Freigabe unter Bedienungshilfen." } else { "Prüft jedes Cmd+V, auch aus dem Clipboard-Verlauf." }, if needs { 170.0 } else { 60.0 }, |ui| {
            toggle(ui, &mut sh.settings.paste_guard, 1.0);
            if needs && secondary(ui, "Freigeben").clicked() {
                platform::open_accessibility_settings();
            }
        });
        if !before && sh.settings.paste_guard && sh.guard != GuardStatus::Active && sh.live {
            let s = shared.clone();
            std::thread::spawn(move || core::start_guard(s));
        }
        sep(ui);
        row(ui, "Clipboard-Verlauf sauber halten", "Maccy, Paste, Raycast & Co. speichern keine Zwischenstände.", 60.0, |ui| {
            toggle(ui, &mut sh.settings.mark_transient, 1.0);
        });
        sep(ui);
        login_row(ui, sh);
        sep(ui);
        row(ui, "Darstellung", "", 240.0, |ui| {
            segmented(ui, &mut sh.settings.appearance, &[("system", "System"), ("light", "Hell"), ("dark", "Dunkel")]);
        });
    });

    local_ai_section(ui, sh);

    section(ui, "Was erkannt wird");
    group(ui, |ui| {
        let kinds: Vec<Kind> = Kind::ALL.iter().copied().filter(|k| *k != Kind::Custom).collect();
        let half = kinds.len().div_ceil(2);
        ui.columns(2, |c| {
            for (col, chunk) in kinds.chunks(half).enumerate() {
                let ui = &mut c[col];
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, k) in chunk.iter().enumerate() {
                    if i > 0 {
                        sep(ui);
                    }
                    ui.horizontal(|ui| {
                        ui.set_min_height(36.0);
                        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.5, kind_color(*k));
                        ui.label(RichText::new(k.title()).color(p().text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(if col == 0 { 12.0 } else { 0.0 });
                            let mut on = sh.settings.enabled_kinds.contains(k);
                            if toggle(ui, &mut on, 0.85).changed() {
                                if on {
                                    sh.settings.enabled_kinds.insert(*k);
                                } else {
                                    sh.settings.enabled_kinds.remove(k);
                                }
                            }
                        });
                    });
                }
            }
        });
    });

    section(ui, "Eigene Begriffe");
    ui.columns(2, |c| {
        card(&mut c[0], |ui| {
            ui.label(RichText::new("Immer verbergen").color(p().text).medium());
            muted(ui, "Kunden, Projekte, Firmen. Einer pro Zeile.");
            if ui.add(egui::TextEdit::multiline(&mut st.terms_buf).desired_rows(4).desired_width(f32::INFINITY).hint_text("Projekt Phoenix\nMuster GmbH")).changed() {
                sh.settings.custom_terms = lines(&st.terms_buf);
            }
        });
        card(&mut c[1], |ui| {
            ui.label(RichText::new("Nie verbergen").color(p().text).medium());
            muted(ui, "Z. B. deine eigene Firma. Einer pro Zeile.");
            if ui.add(egui::TextEdit::multiline(&mut st.allow_buf).desired_rows(4).desired_width(f32::INFINITY).hint_text("Meine Firma GmbH\nsupport@meinefirma.de")).changed() {
                sh.settings.allow_terms = lines(&st.allow_buf);
            }
        });
    });

    section(ui, "Updates");
    group(ui, |ui| update_rows(ui, st, sh, shared));

    section(ui, "Apps und Websites");
    group(ui, |ui| {
        let n_rules = sh.settings.ai_apps.len();
        let sub = format!("{} · Alle anderen Apps: {}", core::plural(n_rules, "eigene Regel", "eigene Regeln"), sh.settings.other_apps.label());
        row(ui, "Festlegen, wo Tarnkappe gilt", &sub, 110.0, |ui| {
            if secondary(ui, "Apps öffnen").clicked() {
                st.tab = Tab::Apps;
            }
        });
    });

    ui.add_space(18.0);
    ui.horizontal(|ui| {
        if secondary(ui, "Einführung wiederholen").clicked() {
            st.restart_onboarding();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            muted(ui, concat!("Tarnkappe ", env!("CARGO_PKG_VERSION")));
        });
    });
}

/// Beim Anmelden starten: Zeile mit Schalter (geht nur in der installierten App).
pub(crate) fn login_row(ui: &mut Ui, sh: &mut Shared) {
    let bundled = platform::app_bundle_path().is_some();
    let sub = if !bundled {
        "Wirkt, sobald Tarnkappe im Programme-Ordner liegt."
    } else {
        "Startet still in der Menüleiste."
    };
    row(ui, "Beim Anmelden öffnen", sub, 60.0, |ui| {
        if toggle(ui, &mut sh.settings.launch_at_login, 1.0).changed() && sh.live && bundled {
            if let Err(e) = platform::set_launch_at_login(sh.settings.launch_at_login) {
                sh.log(LogKind::Warn, format!("Startobjekt: {e}"));
            }
        }
    });
}

/// Segmentierte Auswahl im Mac-Stil (Einträge von links nach rechts)
fn segmented(ui: &mut Ui, value: &mut String, items: &[(&str, &str)]) {
    let font = FontId::proportional(12.5);
    let galleys: Vec<_> = items.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), p().text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 22.0).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(7), p().card2);
    let mut x = rect.left() + 2.0;
    for (i, ((key, _), g)) in items.iter().zip(galleys).enumerate() {
        let r = egui::Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(widths[i], 22.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i)), Sense::click());
        if value == key {
            ui.painter().rect_filled(r, CornerRadius::same(5), if p().light { Color32::WHITE } else { p().hover });
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(5), p().hover_row);
        }
        ui.painter().galley(r.center() - g.size() / 2.0, g, p().text);
        if resp.clicked() {
            *value = key.to_string();
        }
        x += widths[i];
    }
}

fn section_first(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).size(13.0).semibold().color(p().text));
    ui.add_space(4.0);
}

/// Optionale lokale KI: automatisch gefunden, mit einem Schalter aktivierbar.
pub(crate) fn local_ai_section(ui: &mut Ui, sh: &mut Shared) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Lokale KI").size(13.0).semibold().color(p().text));
        chip(ui, "optional", p().muted);
    });
    ui.add_space(4.0);
    let servers = sh.llm.servers.clone();
    let found = servers.iter().any(|s| !s.models.is_empty());
    group(ui, |ui| {
        let sub = if found {
            let names: Vec<&str> = servers.iter().filter(|s| !s.models.is_empty()).map(|s| s.provider.name()).collect();
            format!("{} gefunden. Erkennt zusätzlich Namen und Firmen mitten im Satz.", names.join(" und "))
        } else if servers.iter().any(|s| s.models.is_empty()) {
            "Ollama läuft, aber es ist noch kein Modell geladen (z. B. llama3.2).".to_string()
        } else if sh.llm.searched {
            "Nicht gefunden. Mit Ollama oder LM Studio wird sie automatisch erkannt.".to_string()
        } else {
            "Suche nach Ollama und LM Studio …".to_string()
        };
        row(ui, "Mit lokaler KI genauer erkennen", &sub, 60.0, |ui| {
            let before = sh.settings.local_ai;
            toggle(ui, &mut sh.settings.local_ai, 1.0);
            if before && !sh.settings.local_ai {
                sh.cancel_ai();
                sh.ai_hints.clear();
            }
            if !before && sh.settings.local_ai {
                sh.llm.rescan = true;
            }
        });
        if found {
            sep(ui);
            row(ui, "Modell", "", 260.0, |ui| {
                let models: Vec<String> = servers.iter().flat_map(|s| s.models.clone()).collect();
                let auto = crate::llm::pick_model(&models, "").unwrap_or_default();
                let cur = if sh.settings.local_ai_model.is_empty() { format!("Automatisch ({})", short_model(&auto)) } else { short_model(&sh.settings.local_ai_model) };
                egui::ComboBox::from_id_salt("llm-model").selected_text(cur).width(220.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut sh.settings.local_ai_model, String::new(), format!("Automatisch ({})", short_model(&auto)));
                    for m in &models {
                        ui.selectable_value(&mut sh.settings.local_ai_model, m.clone(), short_model(m));
                    }
                });
            });
        }
        if sh.settings.local_ai {
            sep(ui);
            let status = if sh.llm.busy {
                "Prüft gerade die letzte Kopie …".to_string()
            } else if let Some(e) = &sh.llm.error {
                format!("Fehler: {e}")
            } else if let Some(l) = &sh.llm.last {
                format!("Zuletzt: {l}")
            } else {
                "Bereit. Prüft jede Kopie im Hintergrund, meist in 1 bis 3 Sekunden.".to_string()
            };
            row(ui, "Status", &status, 130.0, |ui| {
                if secondary(ui, "Erneut suchen").clicked() {
                    sh.llm.rescan = true;
                    sh.llm.error = None;
                }
            });
        }
    });
    ui.add_space(4.0);
    muted(ui, "Läuft nur auf diesem Mac (127.0.0.1). Kein Text geht ins Internet.");
}

// ---------- Apps ----------

fn mode_color(m: AppMode) -> Color32 {
    match m {
        AppMode::Ai => VIOLET,
        AppMode::Normal => ACCENT,
        AppMode::Off => AMBER,
    }
}

/// Auswahl Anonymisieren / Originale / Nicht anfassen, die gewählte Stufe in ihrer Farbe.
fn mode_picker(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, mode: &mut AppMode) -> bool {
    let font = FontId::proportional(12.0);
    let modes = AppMode::ALL;
    let galleys: Vec<_> = modes.iter().map(|m| ui.painter().layout_no_wrap(m.label().to_string(), font.clone(), p().text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 18.0).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(7), p().card2);
    let base = ui.scope_id().with(("mode", salt));
    let mut x = rect.left() + 2.0;
    let mut changed = false;
    for (i, m) in modes.iter().enumerate() {
        let r = egui::Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(widths[i], 22.0));
        let resp = ui.interact(r, base.with(i), Sense::click());
        let sel = *mode == *m;
        let col = mode_color(*m);
        if sel {
            ui.painter().rect_filled(r, CornerRadius::same(5), if p().light { Color32::WHITE } else { p().hover });
            ui.painter().rect_filled(r, CornerRadius::same(5), col.gamma_multiply(0.20));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(5), p().hover_row);
        }
        let shown = if sel && p().light { lerp(col, Color32::BLACK, 0.28) } else if sel { col } else { p().muted };
        let txt = ui.painter().layout_no_wrap(m.label().to_string(), font.clone(), shown);
        ui.painter().galley(r.center() - txt.size() / 2.0, txt, p().text);
        if resp.clicked() && !sel {
            *mode = *m;
            changed = true;
        }
        x += widths[i];
    }
    changed
}

/// Rundes Buchstaben-Symbol für eine App (Farbe aus der App-Kennung)
fn app_avatar(ui: &mut Ui, name: &str, bundle: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    let h = bundle.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let palette = [BLUE, VIOLET, ACCENT, AMBER, Color32::from_rgb(0xFF, 0x5E, 0x7A), Color32::from_rgb(0x2D, 0xB5, 0xC8), Color32::from_rgb(0x8E, 0x8E, 0x93)];
    let col = palette[(h as usize) % palette.len()];
    ui.painter().rect_filled(r, CornerRadius::same(7), col);
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, letter, FontId::proportional(14.0), Color32::WHITE);
}

/// Zeile mit Symbol, Name und App-Kennung; rechts Bedienelemente.
fn app_row(ui: &mut Ui, name: &str, bundle: &str, right_w: f32, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(48.0);
        app_avatar(ui, name, bundle);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(7.0);
            ui.set_max_width((ui.available_width() - right_w).max(110.0));
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(RichText::new(name).size(13.5).color(p().text)).truncate());
            ui.add(egui::Label::new(RichText::new(bundle).size(11.0).color(p().muted)).truncate());
            ui.add_space(7.0);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
}

fn legend(ui: &mut Ui, m: AppMode, text: &str) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, mode_color(m));
            ui.label(RichText::new(m.label()).color(p().text).medium());
        });
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(p().muted)).wrap());
    });
}

/// Gerade geöffnete Apps, höchstens alle 2 Sekunden neu abgefragt.
fn running_cached() -> Vec<(String, String)> {
    static CACHE: std::sync::Mutex<Option<(Instant, Vec<(String, String)>)>> = std::sync::Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = c.as_ref() {
        if t.elapsed().as_secs_f32() < 2.0 {
            return v.clone();
        }
    }
    let v = crate::apps::running();
    *c = Some((Instant::now(), v.clone()));
    v
}

fn apps_view(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    section_first(ui, "Wo gilt Tarnkappe?");
    muted(ui, "Lege pro App fest, was beim Einfügen in der Zwischenablage liegt. Eigene Regeln haben immer Vorrang.");
    ui.add_space(8.0);
    ui.columns(3, |c| {
        legend(&mut c[0], AppMode::Ai, "Nur Platzhalter wie [NAME_1]. Für ChatGPT, Claude & Co.");
        legend(&mut c[1], AppMode::Normal, "Platzhalter werden wieder zu echten Werten. Für Mail, Word, CRM.");
        legend(&mut c[2], AppMode::Off, "Tarnkappe greift nicht ein. Z. B. Terminal oder Passwort-Manager.");
    });

    section(ui, "Alle anderen Apps");
    group(ui, |ui| {
        row(ui, "Apps ohne eigene Regel", "Gilt auch für Browser-Tabs, die keine KI-Website sind.", 300.0, |ui| {
            mode_picker(ui, "other", &mut sh.settings.other_apps);
        });
    });

    section(ui, "Eigene Regeln");
    group(ui, |ui| {
        if sh.settings.ai_apps.is_empty() {
            row(ui, "Noch keine eigenen Regeln", "Unten eine App suchen und hinzufügen.", 0.0, |_| {});
        }
        let mut remove = None;
        let n = sh.settings.ai_apps.len();
        let front_bundle = sh.front.app.bundle.clone();
        for (i, a) in sh.settings.ai_apps.iter_mut().enumerate() {
            let name = a.name.clone();
            let sub = if a.bundle.eq_ignore_ascii_case(&front_bundle) { format!("{} · gerade aktiv", a.bundle) } else { a.bundle.clone() };
            app_row(ui, &name, &sub, 330.0, |ui| {
                if ui.add(egui::Button::new(RichText::new("×").size(15.0).color(p().muted)).frame(false)).on_hover_text("Regel entfernen").clicked() {
                    remove = Some(i);
                }
                ui.add_space(4.0);
                mode_picker(ui, ("rule", i), &mut a.mode);
            });
            if i + 1 < n {
                sep(ui);
            }
        }
        if let Some(i) = remove {
            sh.settings.ai_apps.remove(i);
        }
    });

    section(ui, "App hinzufügen");
    card(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut st.app_search).hint_text("🔍  App suchen, z. B. Slack, Terminal, Outlook").desired_width(f32::INFINITY));
        ui.add_space(6.0);
        let q = st.app_search.trim().to_lowercase();
        let has_rule = |b: &str| sh.settings.rule_for(b).is_some();
        let mut cands: Vec<(String, String, &str)> = Vec::new();
        if q.is_empty() {
            if let Some(last) = sh.last_other.clone() {
                if !last.bundle.is_empty() && !has_rule(&last.bundle) {
                    cands.push((last.name.clone(), last.bundle.clone(), "zuletzt benutzt"));
                }
            }
            for (n, b) in running_cached() {
                if !has_rule(&b) && !cands.iter().any(|c| c.1.eq_ignore_ascii_case(&b)) {
                    cands.push((n, b, "geöffnet"));
                }
            }
        } else {
            for (n, b) in running_cached() {
                if (n.to_lowercase().contains(&q) || b.to_lowercase().contains(&q)) && !has_rule(&b) {
                    cands.push((n, b, "geöffnet"));
                }
            }
            match crate::apps::installed() {
                Some(list) => {
                    for a in list {
                        if (a.name.to_lowercase().contains(&q) || a.bundle.to_lowercase().contains(&q)) && !has_rule(&a.bundle) && !cands.iter().any(|c| c.1.eq_ignore_ascii_case(&a.bundle)) {
                            cands.push((a.name, a.bundle, "installiert"));
                        }
                    }
                }
                None => {
                    muted(ui, "Suche installierte Apps …");
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
            }
        }
        let total = cands.len();
        cands.truncate(if q.is_empty() { 5 } else { 7 });
        if cands.is_empty() {
            muted(ui, if q.is_empty() { "Keine weiteren geöffneten Apps." } else { "Keine passende App gefunden." });
        } else {
            muted(ui, if q.is_empty() { "Gerade geöffnet:" } else { "Gefunden:" });
            ui.add_space(2.0);
        }
        let mut add: Option<AiApp> = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (name, bundle, tag)) in cands.iter().enumerate() {
            if i > 0 {
                sep(ui);
            }
            let is_browser = platform::browser(bundle).is_some() || platform::OPAQUE_BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(bundle));
            let sub = if is_browser { format!("{bundle} · Browser: Regel gilt für alle Tabs") } else { format!("{bundle} · {tag}") };
            app_row(ui, name, &sub, 150.0, |ui| {
                ui.menu_button(RichText::new("Hinzufügen ▾").color(p().text), |ui| {
                    ui.label(RichText::new("In dieser App:").size(11.5).color(p().muted));
                    for m in AppMode::ALL {
                        if ui.button(RichText::new(m.label()).color(mode_color(m))).clicked() {
                            add = Some(AiApp { name: name.clone(), bundle: bundle.clone(), enabled: true, mode: m });
                            ui.close();
                        }
                    }
                });
            });
        }
        if total > cands.len() {
            ui.add_space(6.0);
            muted(ui, format!("… und {} weitere. Suche genauer.", total - cands.len()));
        }
        if let Some(a) = add {
            sh.log(LogKind::Info, format!("Regel: {} → {}", a.name, a.mode.label()));
            sh.settings.ai_apps.push(a);
            st.app_search.clear();
        }
    });

    section(ui, "Websites im Browser");
    group(ui, |ui| {
        row(ui, "KI-Websites im Browser erkennen", "Safari, Chrome, Arc, Brave, Edge und weitere. macOS fragt einmal pro Browser.", 60.0, |ui| {
            toggle(ui, &mut sh.settings.detect_browser_tabs, 1.0);
        });
        sep(ui);
        row(ui, "Firefox immer als KI behandeln", "Firefox verrät den Tab nicht. Sonst ⌃⌥⌘A zum anonymen Einfügen.", 60.0, |ui| {
            toggle(ui, &mut sh.settings.opaque_browsers_are_ai, 1.0);
        });
    });
    ui.add_space(8.0);
    ui.columns(2, |c| {
        card(&mut c[0], |ui| {
            ui.horizontal(|ui| {
                chip(ui, AppMode::Ai.label(), VIOLET);
                ui.label(RichText::new("KI-Websites").color(p().text).medium());
            });
            muted(ui, "Eine pro Zeile.");
            if ui.add(egui::TextEdit::multiline(&mut st.sites_buf).desired_rows(6).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed() {
                sh.settings.ai_sites = lines(&st.sites_buf);
            }
        });
        card(&mut c[1], |ui| {
            ui.horizontal(|ui| {
                chip(ui, AppMode::Off.label(), AMBER);
                ui.label(RichText::new("Websites").color(p().text).medium());
            });
            muted(ui, "Z. B. Online-Banking. Eine pro Zeile.");
            if ui.add(egui::TextEdit::multiline(&mut st.off_sites_buf).desired_rows(6).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("bank.example.ch\nintranet.firma.de")).changed() {
                sh.settings.off_sites = lines(&st.off_sites_buf);
            }
        });
    });
    ui.add_space(8.0);
    muted(ui, "Hat ein Browser eine eigene Regel, gilt sie für alle seine Tabs. Übrige Websites folgen »Alle anderen Apps«. ⌃⌥⌘V und ⌃⌥⌘A wirken überall.");
}


// ---------- Hilfe & Feedback ----------


const FAQ: &[(&str, &str)] = &[
    ("Wie funktioniert Tarnkappe?", "Du kopierst wie gewohnt. Ist eine KI-App oder eine KI-Website vorne, liegt in der Zwischenablage eine Fassung mit Platzhaltern wie [NAME_1]. Kopierst du die Antwort der KI und fügst sie in Mail, Word & Co. ein, setzt Tarnkappe die echten Werte wieder ein."),
    ("Ist Tarnkappe DSGVO-konform?", "Tarnkappe verarbeitet alles lokal auf deinem Mac: kein Konto, kein Server, kein Tracking, kein Text verlässt das Gerät. Die einzige Verbindung ins Internet ist die freiwillige Update-Prüfung bei GitHub, ohne Inhalte. Tarnkappe senkt das Risiko, ersetzt aber nicht deine eigene Prüfung: Rechtsgrundlage, Auftragsverarbeitungsvertrag (AVV) mit dem KI-Anbieter und Datenminimierung bleiben deine Aufgabe."),
    ("Anonymisiert oder pseudonymisiert?", "Streng genommen pseudonymisiert (Art. 4 Nr. 5 DSGVO): Die Zuordnung Platzhalter zu Original liegt auf deinem Mac. Der KI-Anbieter sieht nur Platzhalter. Aber Achtung: Auch der Zusammenhang kann Personen verraten (»die einzige Ärztin in Kleinstadt X«). Lies den Text kurz durch, bevor du ihn abschickst."),
    ("Welche Daten gehören trotzdem nicht in einen KI-Chat?", "Besondere Kategorien nach Art. 9 DSGVO wie Gesundheitsdaten, politische Meinungen, Religion oder biometrische Daten. Auch pseudonymisiert nur, wenn eure Regeln und der Vertrag mit dem Anbieter das ausdrücklich erlauben. Gleiches gilt für Geschäftsgeheimnisse."),
    ("Ich bin Berufsgeheimnisträger (Anwalt, Ärztin, Treuhand). Reicht das?", "Tarnkappe hilft bei der Datenminimierung, ist aber kein Freibrief. Für Berufsgeheimnisse gelten eigene Regeln (z. B. § 203 StGB, Berufsordnungen). Kläre mit deiner Kammer oder deinem Datenschutzbeauftragten, welche KI-Dienste ihr nutzen dürft."),
    ("Darf ich Kundendaten in ChatGPT, Claude oder Gemini einfügen?", "Das hängt von deinem Tarif und den Einstellungen ab. Business- und Team-Tarife bieten meist einen AVV und schließen das Training mit euren Daten aus. Tarnkappe sorgt dafür, dass möglichst wenig Personenbezug das Gerät verlässt, egal welcher Tarif."),
    ("Wo liegen die Zuordnungen und wie lange?", "Nur im Arbeitsspeicher. Sie werden nach der eingestellten Zeit (1 bis 24 Stunden) oder beim Beenden automatisch vergessen. Unter Zuordnungen kannst du sie jederzeit einzeln oder alle löschen."),
    ("Was erkennt Tarnkappe nicht?", "Bilder und Scans brauchen manuelle Balken unter „PDF schwärzen“. Die Automatik übersieht auch Dateien, die du direkt aus dem Finder in einen Chat ziehst, und Namen ohne Zusammenhang. Für Letztere helfen »Eigene Begriffe« oder die optionale lokale KI."),
    ("Funktioniert es mit Clipboard-Managern?", "Ja. Zwischenstände sind als vorübergehend markiert, damit Maccy, Paste, Raycast, Alfred & Co. sie nicht speichern. Das fertige Ergebnis mit den echten Werten landet normal im Verlauf. Sicheres Einfügen prüft auch Einfügen aus dem Verlauf."),
    ("Wie kommen Updates?", "Tarnkappe fragt einmal am Tag bei GitHub nach, ob es eine neue Version gibt (abschaltbar). Vor der Installation werden Prüfsumme, Apple-Notarisierung und Entwickler geprüft. Die neue Version startet beim nächsten Neustart."),
    ("Wie entferne ich Tarnkappe?", "Tarnkappe beenden, »Beim Anmelden öffnen« ausschalten und die App aus dem Programme-Ordner in den Papierkorb ziehen. Den Ordner ~/Tarnkappe mit deinen Dateien kannst du behalten oder löschen."),
];

/// Kleiner Hinweis unter der FAQ
const LEGAL_NOTE: &str = "Hinweis: Keine Rechtsberatung. Im Zweifel frag deinen Datenschutzbeauftragten.";

fn tech_info(sh: &Shared) -> feedback::Tech {
    feedback::Tech {
        version: updater::current_version().to_string(),
        os: feedback::os_version(),
        arch: std::env::consts::ARCH.to_string(),
        protection: sh.settings.protection_on,
        paste_guard: match sh.guard {
            GuardStatus::Active => "aktiv".into(),
            GuardStatus::NeedsPermission(_) => "Freigabe fehlt".into(),
            GuardStatus::Unsupported => "nicht verfügbar".into(),
            GuardStatus::Off => "aus".into(),
        },
        rules: sh.settings.ai_apps.len(),
        local_ai: sh.settings.local_ai,
    }
}

fn open_link(st: &mut UiState, target: &str) {
    match feedback::open(target) {
        Ok(()) => {}
        Err(e) => st.toast(format!("Öffnen fehlgeschlagen: {e}")),
    }
}

/// Update-Zeile (in Hilfe & Einstellungen)
pub(crate) fn update_rows(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef) {
    use updater::UpdateStatus as U;
    let status = sh.update.clone();
    let (head, sub) = match &status {
        U::Idle => (format!("Version {}", updater::current_version()), "Noch nicht geprüft.".to_string()),
        U::Checking => (format!("Version {}", updater::current_version()), "Suche nach neuer Version …".to_string()),
        U::UpToDate => (format!("Version {}", updater::current_version()), "Du hast die neueste Version.".to_string()),
        U::Available(i) => (format!("Version {} ist da", i.version), if i.notes.is_empty() { "Neu verfügbar.".to_string() } else { i.notes.lines().next().unwrap_or("").chars().take(110).collect() }),
        U::Downloading(d, t) => ("Lade Update …".to_string(), match t { Some(t) if *t > 0 => format!("{} %", d * 100 / t), _ => format!("{:.1} MB", *d as f64 / 1e6) }),
        U::Ready => ("Update bereit".to_string(), "Geprüft. Wird beim Neustart eingesetzt.".to_string()),
        U::Error(e) => (format!("Version {}", updater::current_version()), e.clone()),
    };
    row(ui, &head, &sub, 220.0, |ui| match &status {
        U::Available(i) => {
            let info = i.clone();
            if updater::can_self_update(&info) {
                if primary(ui, "Installieren").clicked() {
                    core::install_update(shared.clone(), info);
                }
            } else if secondary(ui, "Herunterladen").clicked() {
                open_link(st, &info.html_url);
            }
        }
        U::Ready => {
            if primary(ui, "Jetzt neu starten").clicked() {
                sh.quit = true;
            }
        }
        U::Checking | U::Downloading(..) => {
            ui.spinner();
        }
        _ => {
            if secondary(ui, "Jetzt prüfen").clicked() && sh.live {
                let s = shared.clone();
                std::thread::spawn(move || core::check_updates(s, true));
            }
        }
    });
    sep(ui);
    row(ui, "Automatisch nach Updates suchen", "Einmal am Tag bei GitHub. Es werden keine Inhalte übertragen.", 60.0, |ui| {
        toggle(ui, &mut sh.settings.auto_update, 1.0);
    });
}

fn help_view(ui: &mut Ui, st: &mut UiState, sh: &mut Shared, shared: &SharedRef) {
    section_first(ui, "Feedback geben");
    muted(ui, "Fehler gefunden oder eine Idee? Schreib uns. Du siehst vorher genau, was gesendet wird.");
    ui.add_space(6.0);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            for k in [FeedbackKind::Bug, FeedbackKind::Idea, FeedbackKind::Question] {
                let sel = st.fb.kind == k;
                let txt = RichText::new(k.label()).color(if sel { Color32::WHITE } else { p().text });
                if ui.add(egui::Button::new(txt).fill(if sel { BLUE } else { p().button }).corner_radius(CornerRadius::same(6))).clicked() {
                    st.fb.kind = k;
                }
            }
        });
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut st.fb.title).hint_text("Kurz in einem Satz, z. B. »Platzhalter bleiben in Slack stehen«").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        ui.add(egui::TextEdit::multiline(&mut st.fb.description).hint_text("Was hast du gemacht, was ist passiert, was hättest du erwartet?\nBitte keine echten Kundendaten einfügen.").desired_rows(5).desired_width(f32::INFINITY));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            toggle(ui, &mut st.fb.include_tech, 0.8);
            ui.label(RichText::new("Technische Angaben anhängen (Version, macOS, Einstellungen, keine Inhalte)").size(12.0).color(p().muted));
        });
        let tech = tech_info(sh);
        if st.fb.include_tech {
            ui.add_space(4.0);
            ui.label(RichText::new(tech.lines().join(" · ")).size(11.0).color(p().muted));
        }
        ui.add_space(8.0);
        let ready = st.fb.is_ready();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(ready, |ui| {
                if primary(ui, "✉  Per E-Mail senden").on_hover_text(feedback::FEEDBACK_EMAIL).clicked() {
                    let u = st.fb.mailto_url(Some(&tech));
                    open_link(st, &u);
                    st.toast("Entwurf in deinem Mail-Programm geöffnet");
                }
                if secondary(ui, "Als GitHub-Issue öffnen").on_hover_text("Öffentlich sichtbar, braucht ein GitHub-Konto").clicked() {
                    let u = st.fb.github_issue_url(Some(&tech));
                    open_link(st, &u);
                }
            });
            if !ready {
                ui.label(RichText::new("Titel und Beschreibung (mind. 10 Zeichen) ausfüllen").size(11.5).color(p().muted));
            }
        });
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        muted(ui, "Selbst etwas verbessern?");
        if ui.link(RichText::new("Code beitragen (Pull Request)").size(12.0)).clicked() {
            open_link(st, feedback::CONTRIBUTING_URL);
        }
        muted(ui, "·");
        if ui.link(RichText::new("Quellcode auf GitHub").size(12.0)).clicked() {
            open_link(st, updater::REPO_URL);
        }
        muted(ui, "·");
        if ui.link(RichText::new(feedback::FEEDBACK_EMAIL).size(12.0)).clicked() {
            open_link(st, &format!("mailto:{}", feedback::FEEDBACK_EMAIL));
        }
    });

    section(ui, "Updates");
    group(ui, |ui| update_rows(ui, st, sh, shared));

    section(ui, "Häufige Fragen");
    group(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (q, a)) in FAQ.iter().enumerate() {
            if i > 0 {
                sep(ui);
            }
            ui.add_space(4.0);
            egui::CollapsingHeader::new(RichText::new(*q).size(13.5).color(p().text)).id_salt(("faq", i)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(*a).size(12.5).color(p().muted)).wrap());
                ui.add_space(6.0);
            });
            ui.add_space(4.0);
        }
    });
    ui.add_space(6.0);
    muted(ui, LEGAL_NOTE);
}

fn lines(s: &str) -> Vec<String> {
    s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}
