//! Lokale, geführte Vorschau. Eigene Zuordnungen, keine Systemzwischenablage.
use crate::core::Shared;
use crate::ui::{self, UiState, Weight, p};
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Key, Layout, Margin, RichText, TextFormat, Ui,
};
use std::sync::LazyLock;

pub(crate) const MAIL: &str = "Hallo Thomas,\n\nrufst du mich morgen unter\n0171 2345678 zurück?\n\nLiebe Grüße\nAnna Schneider";
pub(crate) const REPLY: &str =
    "Hallo [NAME_2],\n\nich rufe dich morgen unter\n[TELEFON_1] an.\n\nViele Grüße\n[NAME_1]";

static EXAMPLE: LazyLock<[String; 4]> = LazyLock::new(|| {
    let mut sh = Shared::new(Default::default(), false);
    let masked = sh.mask_text(MAIL).text;
    [MAIL.into(), masked, REPLY.into(), sh.vault.restore(REPLY).0]
});

const TITLES: [&str; 4] = [
    "Kopiere die Nachricht aus Gmail.",
    "Füge den Text in ChatGPT ein.",
    "Kopiere die Antwort mit Platzhaltern.",
    "Füge die Antwort in Gmail ein.",
];
const HINTS: [&str; 4] = [
    "Markiere die Mail und drücke Cmd+C. Tarnkappe läuft in der Menüleiste.",
    "Prüfe nach Cmd+V die Platzhalter. Bitte den Chat dann um eine Antwort.",
    "Die Beispielantwort enthält die gleichen Platzhalter. Kopiere sie mit Cmd+C.",
    "Bei Cmd+V setzt Tarnkappe die Originale ein. Lies die Mail vor dem Senden durch.",
];

fn body(ui: &mut Ui, text: &str, ink: Color32, size: f32) {
    let mut job = egui::text::LayoutJob::default();
    let mut rest = text;
    while !rest.is_empty() {
        let hit = [
            "Anna Schneider",
            "Thomas",
            "0171 2345678",
            "[NAME_1]",
            "[NAME_2]",
            "[TELEFON_1]",
        ]
        .iter()
        .filter_map(|v| rest.find(v).map(|pos| (pos, v.len())))
        .min();
        let (pos, len) = hit.unwrap_or((rest.len(), 0));
        let style = TextFormat::simple(FontId::proportional(size), p().text);
        job.append(&rest[..pos], 0.0, style.clone());
        if len > 0 {
            job.append(
                &rest[pos..pos + len],
                0.0,
                TextFormat {
                    color: ink,
                    background: ink.gamma_multiply(0.12),
                    ..style
                },
            );
        }
        rest = &rest[pos + len..];
    }
    ui.label(job);
}

pub fn draw(ui: &mut Ui, st: &mut UiState) {
    let step = st.demo.unwrap_or(0);
    let purple = if p().light {
        Color32::from_rgb(93, 48, 171)
    } else {
        Color32::from_rgb(207, 173, 255)
    };
    let teal = if p().light {
        Color32::from_rgb(0, 101, 89)
    } else {
        Color32::from_rgb(100, 223, 199)
    };
    let next = (step + 1) % 4;
    ui.ctx().input(|i| {
        if i.key_pressed(Key::Escape) {
            st.demo = None;
        } else if i.key_pressed(Key::ArrowRight) {
            st.demo = Some(next);
        } else if i.key_pressed(Key::ArrowLeft) {
            st.demo = Some(step.saturating_sub(1));
        }
    });
    egui::CentralPanel::default()
        .frame(Frame::new().fill(p().bg).inner_margin(Margin {left:36,right:36,top:42,bottom:16}))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui::logo(ui, 34.0);
                    ui.label(RichText::new("Tarnkappe").size(18.0).bold());
                    ui.label(RichText::new("  /  Lokale Demo mit Beispieldaten").size(15.0).color(p().muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::secondary(ui, "Schließen").clicked() { st.demo = None; }
                    });
                });
                ui.add_space(16.0);
                ui.label(RichText::new(format!("{} / 4     {}",step+1,TITLES[step])).size(27.0).bold().color(p().text));
                ui.label(RichText::new(HINTS[step]).size(17.0).color(p().muted));
                ui.add_space(18.0);
                let height = (ui.available_width()*0.26).clamp(244.0,270.0);
                let size = (ui.available_width()/43.0).clamp(18.0,24.0);
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.columns(2, |cols| {
                    for (side,col) in cols.iter_mut().enumerate() {
                        let idx = step/2*2+side;
                        let ink = if idx == 0 || idx == 3 {teal} else {purple};
                        Frame::new().fill(p().card).corner_radius(14)
                            .stroke(egui::Stroke::new(1.5, if idx==step {ink} else {p().edge}))
                            .inner_margin(20).show(col, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(height);
                                let title = ["Gmail  ·  Eingang", "ChatGPT  ·  Eingabe", "ChatGPT  ·  Beispielantwort", "Gmail  ·  Entwurf"][idx];
                                ui.label(RichText::new(title).size(18.0).semibold().color(ink));
                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(10.0);
                                if idx > step {
                                    ui.add_space(height*0.21);
                                    ui.vertical_centered(|ui| {
                                        ui.label(RichText::new("Cmd+V").size(26.0).bold().color(ink));
                                        ui.label(RichText::new(if idx==1 {"In den Chat einfügen"} else {"In die Mail einfügen"}).size(16.0).color(p().muted));
                                    });
                                } else {
                                    body(ui, &EXAMPLE[idx], ink, size);
                                }
                            });
                    }
                });
                ui.add_space(15.0);
                ui.label(RichText::new([
                    "Im Browser braucht Tarnkappe Zugriff auf die Adresse des aktiven Tabs.",
                    "Schreib dazu   „Bestätige den Rückruf. Behalte die Platzhalter bei.“",
                    "Die Zuordnung zwischen Platzhalter und Original bleibt auf deinem Mac.",
                    "Nur bekannte, unveränderte Platzhalter lassen sich zuverlässig zurückübersetzen."
                ][step]).size(16.0).color(p().text));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if step > 0 && ui::secondary(ui,"Zurück").clicked() { st.demo = Some(step-1); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let action = ["Im Chat einfügen", "Beispielantwort zeigen", "In Gmail einfügen", "Noch einmal"][step];
                        if ui.add(egui::Button::new(RichText::new(action).size(16.0).color(Color32::WHITE))
                            .min_size(egui::vec2(210.0,38.0)).fill(Color32::from_rgb(83,48,145)).corner_radius(9)).clicked() {
                            st.demo = Some(next);
                        }
                    });
                });
            });
        });
}

#[test]
fn demo_uses_real_roundtrip() {
    assert_eq!(
        EXAMPLE[1],
        "Hallo [NAME_1],\n\nrufst du mich morgen unter\n[TELEFON_1] zurück?\n\nLiebe Grüße\n[NAME_2]"
    );
    assert_eq!(
        EXAMPLE[3],
        "Hallo Anna Schneider,\n\nich rufe dich morgen unter\n0171 2345678 an.\n\nViele Grüße\nThomas"
    );
}
