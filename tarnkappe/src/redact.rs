//! A separate plain-text copy for sharing. Never allocate reversible tokens here.
use crate::{
    core::Shared,
    platform,
    ui::{self, UiState, Weight, p},
    vault,
};
use eframe::egui::{self, Align, Layout, RichText, TextEdit, Ui};
use std::collections::HashMap;

const SAMPLE: &str = "Rückfrage zu Projekt Nordlicht\n\nAnna Schneider bittet um Rückruf unter 0171 2345678.\n\nKontakt: anna@example.org";
const MASK: &str = "████";
const INPUT: &str = "redact-source";
const EXTRA: &str = "redact-terms";

#[derive(Default)]
pub struct Review {
    text: String,
    terms: String,
    groups: Vec<Group>,
    ranges: Vec<(usize, usize, usize)>,
}
struct Group {
    value: String,
    label: &'static str,
    count: usize,
    selected: bool,
    locked: bool,
}

impl Review {
    pub fn example(sh: &Shared) -> Self {
        let mut review = Self {
            text: SAMPLE.into(),
            terms: "Projekt Nordlicht".into(),
            ..Self::default()
        };
        review.scan(sh);
        review
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.terms.is_empty() && self.groups.is_empty()
    }

    pub fn clear(&mut self, ctx: &egui::Context) {
        *self = Self::default();
        for id in [INPUT, EXTRA] {
            egui::text_edit::TextEditState::default().store(ctx, egui::Id::unique(id));
        }
    }

    fn too_long(&self) -> bool {
        self.text.chars().count() > 12000 || self.terms.chars().count() > 500
    }

    fn scan(&mut self, sh: &Shared) {
        self.groups.clear();
        self.ranges.clear();
        if self.too_long() || self.text.trim().is_empty() {
            return;
        }
        let mut hits: Vec<_> = sh
            .analyze(&self.text)
            .into_iter()
            .map(|s| (s.start, s.end, s.kind.short(), false))
            .collect();
        // Never let a chat token reach a destination that might restore it.
        hits.extend(
            vault::token_regex()
                .find_iter(&self.text)
                .map(|m| (m.start(), m.end(), "Platzhalter", true)),
        );
        let mut terms = std::collections::HashSet::new();
        for term in self.terms.lines().map(str::trim).filter(|s| !s.is_empty()) {
            if !terms.insert(term.to_lowercase()) {
                continue;
            }
            let regex =
                regex::Regex::new(&format!("(?i){}", regex::escape(term))).expect("literal term");
            hits.extend(
                regex
                    .find_iter(&self.text)
                    .map(|m| (m.start(), m.end(), "Eigener Begriff", false)),
            );
        }
        hits.sort_unstable_by_key(|h| (h.0, h.1));
        // A manually selected substring must never shorten a detected email or name.
        let mut merged: Vec<(usize, usize, &str, bool)> = vec![];
        for (start, end, label, locked) in hits {
            if let Some(last) = merged.last_mut()
                && start < last.1
            {
                last.1 = last.1.max(end);
                last.3 |= locked;
            } else {
                merged.push((start, end, label, locked));
            }
        }
        let mut seen = HashMap::new();
        for (start, end, label, locked) in merged {
            let value = &self.text[start..end];
            let index = *seen.entry(value.to_lowercase()).or_insert_with(|| {
                let idx = self.groups.len();
                self.groups.push(Group {
                    value: value.into(),
                    label,
                    count: 0,
                    selected: true,
                    locked,
                });
                idx
            });
            self.groups[index].count += 1;
            self.groups[index].locked |= locked;
            self.ranges.push((start, end, index));
        }
    }

    fn output(&self) -> (String, usize) {
        if self.too_long() {
            return (String::new(), 0);
        }
        let mut text = String::new();
        let mut pos = 0;
        let mut count = 0;
        for &(start, end, index) in &self.ranges {
            let group = &self.groups[index];
            if group.selected || group.locked {
                text.push_str(&self.text[pos..start]);
                text.push_str(MASK);
                count += 1;
                pos = end;
            }
        }
        text.push_str(&self.text[pos..]);
        (text, count)
    }

    fn copy(&self, sh: &mut Shared) -> bool {
        let (text, count) = self.output();
        if !sh.live || count == 0 || vault::token_regex().is_match(&text) {
            return false;
        }
        // Detach the previous clipboard case so changing apps cannot restore it.
        sh.last_cc = platform::write(&platform::Snapshot::plain(&text), true);
        sh.clip = None;
        sh.clip_ignored = Some("Geschwärzte Textkopie".into());
        platform::read_snapshot().and_then(|s| s.text()) == Some(text)
    }
}

pub fn draw(ui: &mut Ui, st: &mut UiState, sh: &mut Shared) {
    let r = &mut st.redact;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Eine Kopie zum Weitergeben")
                .size(20.0)
                .bold()
                .color(p().text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if r.is_empty() {
                if ui::secondary(ui, "Beispiel laden").clicked() {
                    *r = Review::example(sh);
                }
            } else if ui::secondary(ui, "Felder leeren").clicked() {
                r.clear(ui.ctx());
            }
        });
    });
    ui::muted(
        ui,
        "Markierte Angaben werden in der Kopie durch Balken ersetzt. Sie bleiben auch in Mail geschwärzt.",
    );
    ui.add_space(12.0);
    let mut changed = false;
    ui.columns(2, |cols| {
        ui::card(&mut cols[0], |ui| {
            ui.label(RichText::new("Original").size(15.0).semibold());
            ui.add_space(5.0);
            egui::ScrollArea::vertical()
                .id_salt("redact-in")
                .min_scrolled_height(122.0)
                .max_height(122.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    changed = ui
                        .add(
                            TextEdit::multiline(&mut r.text)
                                .id(egui::Id::unique(INPUT))
                                .desired_width(f32::INFINITY)
                                .desired_rows(6)
                                .hint_text("Text einfügen oder Beispiel laden …"),
                        )
                        .changed();
                });
        });
        if changed {
            r.scan(sh);
        }
        let (output, n) = r.output();
        ui::card(&mut cols[1], |ui| {
            ui.label(
                RichText::new(format!("Vorschau   ·   {n} geschwärzt"))
                    .size(15.0)
                    .semibold(),
            );
            ui.add_space(5.0);
            egui::ScrollArea::vertical()
                .id_salt("redact-out")
                .min_scrolled_height(122.0)
                .max_height(122.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if output.is_empty() {
                        ui::muted(ui, "Hier siehst du die Textkopie.");
                    } else {
                        ui.add(egui::Label::new(RichText::new(output).color(p().text)).wrap());
                    }
                });
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Zusätzlich schwärzen").semibold());
        ui::muted(ui, "Ein Begriff pro Zeile, nur für diesen Text");
    });
    if ui
        .add(
            TextEdit::multiline(&mut r.terms)
                .id(egui::Id::unique(EXTRA))
                .desired_width(f32::INFINITY)
                .desired_rows(2)
                .hint_text("Zum Beispiel Projektname oder Aktenzeichen, ein Begriff pro Zeile"),
        )
        .changed()
    {
        r.scan(sh);
        changed = true;
    }
    if r.too_long() {
        ui.label("Bitte kürzen. Maximal 12.000 Zeichen im Original und 500 bei den Begriffen.");
        return;
    }
    ui.add_space(8.0);
    let mut toggled = false;
    if !r.groups.is_empty() {
        ui.label(RichText::new("Welche Angaben sollen verschwinden?").semibold());
        ui::card(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("redact-hits")
                .min_scrolled_height(112.0)
                .max_height(122.0)
                .show(ui, |ui| {
                    for group in &mut r.groups {
                        ui.horizontal(|ui| {
                            let count = if group.count > 1 {
                                format!(" × {}", group.count)
                            } else {
                                String::new()
                            };
                            let name = format!("{}{}", group.value, count);
                            let response = ui.add_enabled(
                                !group.locked,
                                egui::Checkbox::new(&mut group.selected, name),
                            );
                            toggled |= response.changed();
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui::muted(ui, group.label);
                            });
                        });
                    }
                });
        });
    } else if !r.text.trim().is_empty() {
        ui.label("Keine Treffer. Ergänze fehlende Angaben im Feld darüber.");
    }
    if changed || toggled {
        ui.ctx().request_repaint();
    }
    ui.add_space(10.0);
    let mut copy = false;
    ui.horizontal(|ui| {
        let ready = !changed && !toggled && r.groups.iter().any(|g| g.selected);
        ui.add_enabled_ui(ready, |ui| {
            copy = ui::primary(ui, "Geschwärzten Text kopieren").clicked();
        });
        ui::muted(
            ui,
            if r.groups.iter().any(|g| !g.selected) {
                "Nicht markierte Angaben bleiben sichtbar."
            } else {
                "Prüfe auch, ob der übrige Text jemanden erkennbar macht."
            },
        );
    });
    ui.add_space(5.0);
    ui::muted(
        ui,
        "Nur Klartext. Beim Verlassen dieses Bereichs werden die Felder geleert.",
    );
    if copy {
        let ok = r.copy(sh);
        st.toast(if ok {
            "Geschwärzte Kopie in der Zwischenablage."
        } else {
            "Kopieren fehlgeschlagen. Prüfe die Zwischenablage."
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn examples_and_corrections_do_not_create_mappings() {
        let sh = Shared::new(Default::default(), false);
        let mut r = Review::example(&sh);
        let (out, count) = r.output();
        assert_eq!(count, 4, "{out}");
        assert_eq!(
            out,
            "Rückfrage zu ████\n\n████ bittet um Rückruf unter ████.\n\nKontakt: ████"
        );
        r.groups
            .iter_mut()
            .find(|g| g.value == "Projekt Nordlicht")
            .unwrap()
            .selected = false;
        assert!(r.output().0.contains("Projekt Nordlicht"));
        assert_eq!(sh.vault.len(), 0);
    }
    #[test]
    fn overlapping_terms_unicode_and_placeholders() {
        let sh = Shared::new(Default::default(), false);
        let mut r = Review {
            text: "Öl+ ÖL+ / anna@example.org / [NAME_1]".into(),
            terms: "Öl+\nexample".into(),
            ..Default::default()
        };
        r.scan(&sh);
        assert_eq!(r.output(), ("████ ████ / ████ / ████".into(), 4));
        assert_eq!(r.groups[0].count, 2);
        for group in &mut r.groups {
            group.selected = false;
        }
        assert!(!r.output().0.contains("[NAME_1]"));
        r.text = "a".repeat(12001);
        r.scan(&sh);
        assert_eq!(r.output(), (String::new(), 0));
    }
    #[test]
    fn repeated_terms_and_clearing() {
        let sh = Shared::new(Default::default(), false);
        let mut r = Review {
            text: "Code ABC-27 und abc-27".into(),
            terms: "ABC-27".into(),
            ..Default::default()
        };
        r.scan(&sh);
        assert_eq!(r.output(), ("Code ████ und ████".into(), 2));
        r.clear(&egui::Context::default());
        assert!(r.is_empty());
        assert_eq!(r.output(), (String::new(), 0));
    }

    #[test]
    fn copy_survives_switch_to_mail_without_rich_content() {
        let _g = crate::core::PB_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TARNKAPPE_PASTEBOARD", "ch.tarnkappe.test") };
        let mut sh = Shared::new(Default::default(), true);
        platform::write(&platform::Snapshot::plain("anna@example.org"), false);
        sh.zone = crate::core::Zone::Ai;
        crate::core::tick(&mut sh);
        assert!(sh.clip.is_some());
        let r = Review::example(&sh);
        assert!(r.copy(&mut sh));
        sh.zone = crate::core::Zone::Normal;
        crate::core::tick(&mut sh);
        let result = platform::read_snapshot().unwrap();
        assert_eq!(result.text().unwrap(), r.output().0);
        assert!(result.get(platform::T_HTML).is_none() && result.get(platform::T_RTF).is_none());
    }
}
