//! Einführung in zwei Schritten: 1. Ausprobieren, 2. Privat & fertig.

use crate::core::{GuardStatus, LogKind, Shared};
use crate::platform;
use crate::ui::{self, ACCENT, BLUE, UiState, VIOLET, Weight, p};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};
/// Was man in Schritt 1 kopiert: ein Prompt plus eine kurze Nachricht.
pub const PRACTICE_TEXT: &str = "Schreibe eine kurze, freundliche Antwort auf diese Nachricht:\n\nHallo Thomas\nkannst du mich bitte unter 0171 2345678 zurückrufen? Die Unterlagen gehen an Hauptstraße 12, 10115 Berlin.\nLiebe Grüße\nAnna Schneider\nanna.schneider@beispiel.de";

/// Die „KI-Antwort“ mit echten Werten; wird vor dem Anzeigen anonymisiert.
const ANSWER_ORIGINAL: &str = "Liebe Anna\n\nklar, ich rufe dich heute Nachmittag unter 0171 2345678 an. Die Unterlagen schicke ich an Hauptstraße 12, 10115 Berlin.\n\nHerzliche Grüße\nThomas";

const STEPS: usize = 2;

pub fn draw(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    let step = st.onboarding.unwrap_or(0).min(STEPS - 1);

    // Fußzeile: Zurück / Punkte / Weiter
    egui::Panel::bottom("ob-footer")
        .show_separator_line(false)
        .frame(Frame::new().fill(ui::p().bg).inner_margin(Margin { left: 40, right: 40, top: 12, bottom: 20 }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if step == 0 {
                    if ui.add(egui::Button::new(RichText::new("Überspringen").color(p().muted)).frame(false)).clicked() {
                        finish(st, sh);
                    }
                } else if ui::secondary(ui, "Zurück").clicked() {
                    st.onboarding = Some(step - 1);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui::primary(ui, if step + 1 < STEPS { "Weiter" } else { "Los geht’s" }).clicked() {
                        if step + 1 >= STEPS {
                            finish(st, sh);
                        } else {
                            st.onboarding = Some(step + 1);
                        }
                    }
                    // Punkte in der Mitte
                    let w = ui.available_width();
                    ui.add_space((w / 2.0 - 14.0).max(0.0));
                    for i in (0..STEPS).rev() {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, if i == step { p().text } else { p().dash });
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(Frame::new().fill(ui::p().bg).inner_margin(Margin { left: 40, right: 40, top: 34, bottom: 0 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width().min(900.0);
                let pad = ((ui.available_width() - w) / 2.0).max(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        match step {
                            0 => step_try(ui, st, sh),
                            _ => step_ready(ui, sh),
                        }
                    });
                });
            });
        });
}

fn finish(st: &mut UiState, sh: &mut Shared) {
    sh.settings.onboarded = true;
    if sh.live {
        let _ = platform::set_launch_at_login(sh.settings.launch_at_login);
    }
    sh.settings.protection_on = true;
    st.onboarding = None;
    st.tab = ui::Tab::Home;
    sh.log(LogKind::Info, "Einführung abgeschlossen, Schutz ist aktiv");
}

fn hero(ui: &mut Ui, head: &str, sub: &str) {
    ui.vertical_centered(|ui| {
        ui::logo(ui, 64.0);
        ui.add_space(14.0);
        ui.label(RichText::new(head).size(26.0).bold().color(p().text));
        ui.add_space(2.0);
        ui.label(RichText::new(sub).size(14.0).color(p().muted));
    });
    ui.add_space(22.0);
}

fn number(ui: &mut Ui, n: &str, done: bool, col: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    let c = if done { ACCENT } else { col };
    ui.painter().circle_filled(r.center(), 11.0, c);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if done { "✔" } else { n }, egui::FontId::proportional(12.0), Color32::WHITE);
}

fn step_card(ui: &mut Ui, n: &str, head: &str, hint: &str, done: bool, col: Color32, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p().card)
        .stroke(Stroke::new(1.0, if done { ACCENT.gamma_multiply(0.7) } else { p().edge }))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(322.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.horizontal(|ui| {
                    number(ui, n, done, col);
                    ui.label(RichText::new(head).size(14.0).semibold().color(p().text));
                });
                ui.label(RichText::new(hint).color(p().muted).size(12.0));
                ui.add_space(4.0);
                add(ui);
            });
        });
}

fn dark_box(ui: &mut Ui, min_h: f32, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(p().field).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(min_h);
        add(ui);
    });
}

fn copy_to_clipboard(sh: &mut Shared, text: &str) {
    if sh.live {
        // Normale Kopie: die Automatik übernimmt sie wie jede andere (auch für echtes ChatGPT).
        platform::write(&platform::Snapshot::plain(text), true);
    }
}

/// Schritt 1: kopieren → in „KI“ einfügen → Antwort kopieren → in „Mail“ einfügen.
fn step_try(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    hero(ui, "Willkommen bei Tarnkappe", "Übe mit Beispieldaten. Beim Einfügen in diese Felder wird nichts verschickt.");
    if ui.link("Gmail und ChatGPT in der Demo ansehen").clicked() { st.demo = Some(0); }
    ui.add_space(6.0);
    let ai_done = practice_masked(sh, &st.ob_ai);
    let mail_done = ai_done && practice_restored(&st.ob_mail);

    ui.columns(3, |c| {
        step_card(&mut c[0], "1", "Kopieren", "Ein Prompt mit Beispieldaten.", st.ob_copied, BLUE, |ui| {
            dark_box(ui, 210.0, |ui| {
                ui.label(RichText::new(PRACTICE_TEXT).size(12.0).color(p().text));
            });
            ui.add_space(6.0);
            if ui::primary(ui, if st.ob_copied { "Nochmals kopieren" } else { "Text kopieren" }).clicked() {
                copy_to_clipboard(sh, PRACTICE_TEXT);
                st.ob_copied = true;
                st.toast("Kopiert. Jetzt in Feld 2 klicken und Cmd+V drücken.");
                st.ob_answer.clear();
                st.ob_ai.clear();
                st.ob_mail.clear();
            }
        });

        step_card(&mut c[1], "2", "In die KI einfügen", "Hier Cmd+V. So sieht es ChatGPT:", ai_done, VIOLET, |ui| {
            let resp = ui.add(egui::TextEdit::multiline(&mut st.ob_ai).desired_rows(11).desired_width(f32::INFINITY).hint_text("Übungsfeld »ChatGPT«\nCmd+V drücken …"));
            if resp.changed() && !st.ob_ai.trim().is_empty() {
                let m = sh.mask_text(&st.ob_ai);
                if !m.reps.is_empty() {
                    sh.stats.masked += 1;
                    sh.stats.values += m.reps.len() as u32;
                    sh.log(LogKind::Masked, format!("Übung: {} anonymisiert ({})", crate::core::plural(m.reps.len(), "Wert", "Werte"), m.kinds_summary()));
                    st.ob_ai = m.text;
                }
            }
            if ai_done {
                ui.add_space(4.0);
                ui::chip(ui, "✔ Beispieldaten ersetzt", ACCENT);
            } else if !st.ob_ai.trim().is_empty() {
                ui.label("Kopiere den ganzen Text. Prüfe auch deine Erkennungsregeln.");
            }
        });

        step_card(&mut c[2], "3", "Antwort zurückholen", "Beispielantwort kopieren und einfügen", mail_done, ACCENT, |ui| {
            if ai_done {
                if st.ob_answer.is_empty() {
                    st.ob_answer = sh.mask_text(ANSWER_ORIGINAL).text;
                }
                dark_box(ui, 0.0, |ui| {
                    ui.label(RichText::new(&st.ob_answer).size(12.0).color(VIOLET));
                });
                ui.add_space(4.0);
                if ui::secondary(ui, "Antwort kopieren").clicked() {
                    copy_to_clipboard(sh, &st.ob_answer.clone());
                    st.toast("Kopiert. Jetzt ins Feld darunter einfügen.");
                }
                ui.add_space(4.0);
                let resp = ui.add(egui::TextEdit::multiline(&mut st.ob_mail).desired_rows(4).desired_width(f32::INFINITY).hint_text("Übungsfeld »Mail«: Cmd+V"));
                if resp.changed() {
                    let (r, n) = sh.vault.restore(&st.ob_mail);
                    if n > 0 {
                        sh.stats.restored += 1;
                        sh.log(LogKind::Restored, format!("Übung: {} wiederhergestellt", crate::core::plural(n, "Originalwert", "Originalwerte")));
                        st.ob_mail = r;
                    }
                }
            } else {
                dark_box(ui, 210.0, |ui| {
                    ui.label(RichText::new("Erscheint nach Schritt 2.").size(12.0).color(p().muted));
                });
            }
        });
    });

    ui.add_space(14.0);
    if mail_done {
        ui::card(ui, |ui| {
            ui.label(RichText::new("✔  In der Beispielantwort stehen wieder die ursprünglichen Daten.").color(ACCENT).medium());
        });
        ui.add_space(10.0);
    }
    ui::card(ui, |ui| {
        ui.label(RichText::new("Gleich mit echtem ChatGPT testen").size(14.0).semibold().color(p().text));
        ui.label(RichText::new("Text kopieren, in ChatGPT einfügen. Fragt macOS, ob Tarnkappe den Browser steuern darf, bitte »OK« wählen.").size(12.0).color(p().muted));
        ui.add_space(4.0);
        ui::live_check(ui, sh);
    });
}

fn practice_masked(sh: &Shared, text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && ["Thomas", "0171", "2345678", "Hauptstraße", "10115", "Berlin", "Anna", "Schneider", "beispiel.de"]
        .iter().all(|value| !text.contains(value))
        && sh.vault.restore(text).0.replace("\r\n", "\n") == PRACTICE_TEXT
}

fn practice_restored(text: &str) -> bool {
    text.trim().replace("\r\n", "\n") == ANSWER_ORIGINAL
}

#[test]
fn practice_checks_the_entire_roundtrip() {
    let mut sh = Shared::new(Default::default(), false);
    let masked = sh.mask_text(PRACTICE_TEXT).text;
    assert!(practice_masked(&sh, &masked), "{masked}");
    assert!(!practice_masked(&sh, &masked.replace("[TELEFON_1]", "0171 2345678")));
    assert!(!practice_masked(&sh, "[NAME_1]"));
    assert!(!practice_restored("0171 2345678"));
    assert!(!practice_restored(PRACTICE_TEXT));
    let reply = sh.mask_text(ANSWER_ORIGINAL).text;
    assert!(practice_restored(&sh.vault.restore(&reply).0));
}

/// Schritt 2: Wie es privat bleibt, optionale lokale KI, eine Freigabe.
fn step_ready(ui: &mut Ui, sh: &mut Shared) {
    hero(ui, "Alles bleibt auf deinem Mac", "Kein Konto, keine Cloud, nichts einzurichten.");

    ui.columns(3, |c| {
        fact(&mut c[0], ui::Icon::Gear, BLUE, "Regeln auf dem Mac", "Feste Muster für Namen, Adressen, Telefon, IBAN, Steuer-ID und mehr.");
        fact(&mut c[1], ui::Icon::Offline, Color32::from_rgb(0x30, 0xB0, 0x50), "Kein Server", "Nichts wird verschickt. Funktioniert auch offline.");
        fact(&mut c[2], ui::Icon::Key, ui::AMBER, "Nur im Arbeitsspeicher", "Die Zuordnungen verschwinden nach 12 Stunden oder beim Beenden.");
    });

    ui::local_ai_section(ui, sh);

    ui.add_space(14.0);
    ui::group(ui, |ui| {
        ui::login_row(ui, sh);
        ui::sep(ui);
        let ok = sh.guard == GuardStatus::Active;
        ui::row(ui, "Sicheres Einfügen", if ok { "Freigegeben." } else { "Empfohlen: Bedienungshilfen → Tarnkappe einschalten." }, 140.0, |ui| {
            if ok {
                ui::chip(ui, "✔ Aktiv", ACCENT);
            } else if ui::secondary(ui, "Freigeben").clicked() {
                platform::open_accessibility_settings();
            }
        });
    });
    ui.add_space(14.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Tarnkappe sitzt danach als Maske in der Menüleiste.").size(12.5).color(p().muted));
    });
}

fn fact(ui: &mut Ui, icon: ui::Icon, col: Color32, head: &str, body: &str) {
    ui::card(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        ui::icon_tile(ui, r.center(), icon, col, 32.0);
        ui.add_space(4.0);
        ui.label(RichText::new(head).size(14.0).semibold().color(p().text));
        ui.label(RichText::new(body).color(p().muted).size(12.0));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::AppSettings;

    #[test]
    fn practice_round_trip() {
        let mut sh = Shared::new(AppSettings::default(), false);
        let ai = sh.mask_text(PRACTICE_TEXT);
        println!("{}", ai.text);
        for v in ["Anna Schneider", "0171 2345678", "Hauptstraße 12", "10115 Berlin", "anna.schneider@beispiel.de", "Thomas"] {
            assert!(!ai.text.contains(v), "KI sieht noch: {v}");
        }
        let answer = sh.mask_text(ANSWER_ORIGINAL).text;
        println!("{answer}");
        assert!(!answer.contains("Anna") && !answer.contains("0171"));
        let (mail, n) = sh.vault.restore(&answer);
        assert_eq!(mail, ANSWER_ORIGINAL);
        assert!(n >= 4);
    }
}
