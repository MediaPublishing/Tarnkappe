use crate::{
    core::AppSettings,
    pdf::{self, Page},
    platform,
    ui::{self, Weight, p},
};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Ui, pos2, vec2};
use std::{path::PathBuf, process::Command, sync::mpsc};

enum Done {
    Loaded(Vec<Page>),
    Saved(PathBuf),
    Cancelled,
}
type Outcome = Result<Done, String>;

#[derive(Default)]
pub struct Editor {
    pages: Vec<Page>,
    index: usize,
    texture: Option<egui::TextureHandle>,
    drag: Option<egui::Pos2>,
    pending: Option<mpsc::Receiver<Outcome>>,
    saved: Option<PathBuf>,
    message: String,
    zoom: usize,
    reveal: bool,
    confirm: bool,
    #[cfg(test)]
    test_rect: Option<egui::Rect>,
}

fn dialog(save: bool) -> Result<Option<PathBuf>, String> {
    let action = if save {
        r#"choose file name with prompt "Neue PDF speichern. Bitte einen freien Namen wählen." default name "Geschwärzt.pdf""#
    } else {
        r#"choose file with prompt "PDF zum Schwärzen auswählen" of type {"com.adobe.pdf"}"#
    };
    let script = format!("activate\nPOSIX path of ({action})");
    let res = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|_| "Dateidialog nicht verfügbar.")?;
    if !res.status.success() {
        if String::from_utf8_lossy(&res.stderr).contains("-128") {
            return Ok(None);
        }
        return Err("Dateidialog nicht verfügbar. Versuche es erneut.".into());
    }
    let value = String::from_utf8(res.stdout).map_err(|_| "Ungültiger Dateiname.")?;
    let mut path = PathBuf::from(value.strip_suffix('\n').unwrap_or(&value));
    if save
        && !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
    {
        path.as_mut_os_string().push(".pdf");
    }
    Ok(Some(path))
}

impl Editor {
    fn run(&mut self, ctx: &egui::Context, work: impl FnOnce() -> Outcome + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.message.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }
    pub fn import(&mut self, ctx: &egui::Context, path: Option<PathBuf>, settings: &AppSettings) {
        if self.pending.is_some() || !self.pages.is_empty() {
            self.message = "Schließe die aktuelle PDF, bevor du eine andere öffnest.".into();
            return;
        }
        let settings = settings.clone();
        self.run(ctx, move || {
            let path = match path {
                Some(p) => p,
                None => match dialog(false)? {
                    Some(p) => p,
                    None => return Ok(Done::Cancelled),
                },
            };
            pdf::load(&path, &settings).map(Done::Loaded)
        });
    }
    pub fn drop_files(
        &mut self,
        ctx: &egui::Context,
        mut paths: Vec<PathBuf>,
        settings: &AppSettings,
    ) {
        if paths.len() == 1
            && paths[0]
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
        {
            self.import(ctx, paths.pop(), settings);
        } else {
            self.message = "Bitte eine einzelne PDF hierher ziehen.".into();
        }
    }
    pub fn preview(path: PathBuf, settings: &AppSettings) -> Self {
        match pdf::load(&path, settings) {
            Ok(pages) => Self {
                pages,
                ..Default::default()
            },
            Err(message) => Self {
                message,
                ..Default::default()
            },
        }
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Verarbeitung abgebrochen.".into()),
            };
            self.pending = None;
            match result {
                Ok(Done::Loaded(pages)) => {
                    self.pages = pages;
                    self.index = 0;
                    self.texture = None;
                }
                Ok(Done::Saved(path)) => {
                    self.saved = Some(path);
                }
                Ok(Done::Cancelled) => {}
                Err(e) => self.message = e,
            }
        }
    }
    fn export(&mut self, ctx: &egui::Context) {
        let pages = self.pages.clone();
        self.run(ctx, move || {
            let Some(path) = dialog(true)? else {
                return Ok(Done::Cancelled);
            };
            pdf::save(&pages, &path)?;
            Ok(Done::Saved(path))
        });
    }
    pub fn draw(&mut self, ui: &mut Ui, settings: &AppSettings, live: bool) {
        self.poll();
        if !self.message.is_empty() {
            ui.label(RichText::new(&self.message).color(ui::RED));
        }
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if self.pages.is_empty() {
                    "PDF wird lokal geöffnet …"
                } else {
                    "Neue PDF wird erstellt …"
                });
            });
            return;
        }
        if let Some(path) = self.saved.clone() {
            ui::card(ui, |ui| {
                ui.label(
                    RichText::new("Geschwärzte Kopie gespeichert")
                        .size(19.)
                        .bold(),
                );
                ui.label("Öffne die Kopie zur Kontrolle. Das Original bleibt unverändert.");
                ui.horizontal(|ui| {
                    if ui::primary(ui, "Kopie öffnen").clicked() {
                        platform::open_path(&path);
                    }
                    if ui::secondary(ui, "Im Finder zeigen").clicked() {
                        platform::reveal_path(&path);
                    }
                    if ui::secondary(ui, "Fertig").clicked() {
                        *self = Self::default();
                    }
                });
            });
            return;
        }
        if self.pages.is_empty() {
            ui::card(ui, |ui| {
                ui.add_space(20.);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("PDF hierher ziehen").size(22.).bold());
                    ui.add_space(10.);
                    if ui::primary(ui, "PDF auswählen …").clicked() && live {
                        self.import(ui.ctx(), None, settings);
                    }
                });
                ui.add_space(24.);
            });
            ui::section(ui, "So schwärzt du eine PDF");
            ui::card(ui, |ui| {
                ui.label("1. Prüfe die vorgeschlagenen Stellen auf jeder Seite.");
                ui.label("2. Ziehe mit der Maus großzügig über weitere Angaben, auch auf Scans und Fotos.");
                ui.label("3. Bestätige jede Seite und speichere eine neue PDF.");
            });
            ui.add_space(12.);
            ui::muted(
                ui,
                "Die Kopie enthält nur Seitenbilder. Textsuche, Formulare, Kommentare, Anhänge und digitale Signaturen entfallen. Verschlüsselte PDFs werden nicht geöffnet.",
            );
            return;
        }
        if self.confirm {
            ui::card(ui, |ui| {
                ui.label("PDF schließen und Markierungen verwerfen?");
                ui.horizontal(|ui| {
                    if ui::secondary(ui, "Zurück").clicked() {
                        self.confirm = false;
                    }
                    if ui::secondary(ui, "Verwerfen").clicked() {
                        *self = Self::default();
                    }
                });
            });
            return;
        }
        let count = self.pages.len();
        let checked = self.pages.iter().filter(|p| p.checked).count();
        let marks: usize = self.pages.iter().map(|p| p.masks.len()).sum();
        let old = self.index;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.index > 0, egui::Button::new("Zurück"))
                .clicked()
            {
                self.index -= 1;
            }
            ui.label(RichText::new(format!("Seite {} von {count}", self.index + 1)).semibold());
            if ui
                .add_enabled(self.index + 1 < count, egui::Button::new("Weiter"))
                .clicked()
            {
                self.index += 1;
            }
            ui.separator();
            ui.selectable_value(&mut self.zoom, 0, "Einpassen");
            ui.selectable_value(&mut self.zoom, 1, "Breite");
            ui.selectable_value(&mut self.zoom, 2, "200 %");
            ui.separator();
            if ui::secondary(ui, "Schließen").clicked() {
                self.confirm = true;
            }
        });
        if old != self.index {
            self.texture = None;
            self.drag = None;
            self.reveal = false;
        }
        if self.texture.is_none() {
            let page = &self.pages[self.index];
            match page.rgb() {
                Ok(rgb) => {
                    self.texture = Some(ui.ctx().load_texture(
                        "pdf-preview",
                        egui::ColorImage::from_rgb([page.width, page.height], &rgb),
                        egui::TextureOptions::LINEAR,
                    ))
                }
                Err(error) => {
                    self.message = error;
                    return;
                }
            }
        }
        let page = &mut self.pages[self.index];
        ui.add_space(3.);
        ui::muted(
            ui,
            if page.has_text {
                "Vorschläge prüfen und fehlende Stellen großzügig überziehen. Klick entfernt den Balken."
            } else {
                "Kein auswertbarer Text. Ziehe selbst Balken über alle sensiblen Stellen."
            },
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::core::plural(
                page.masks.len(),
                "Markierung",
                "Markierungen",
            ));
            if ui
                .add_enabled(
                    !page.masks.is_empty(),
                    egui::Button::new("Letzte entfernen"),
                )
                .clicked()
            {
                page.masks.pop();
                page.checked = false;
            }
            ui.checkbox(&mut self.reveal, "Original unter Balken zeigen");
        });
        ui.add_space(6.);
        let h = (ui.ctx().content_rect().height() - 268.).clamp(310., 850.);
        let width = ui.available_width();
        let aspect = page.width as f32 / page.height as f32;
        let w = match self.zoom {
            0 => width.min(h * aspect),
            1 => width - 12.,
            _ => 2. * (width - 12.),
        };
        let id = self.texture.as_ref().unwrap().id();
        egui::ScrollArea::both()
            .id_salt(("pdf-page", self.index, self.zoom))
            .max_height(h)
            .min_scrolled_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let size = vec2(w, w / aspect);
                let (stage, _) =
                    ui.allocate_exact_size(vec2(width.max(w), h.max(size.y)), Sense::hover());
                ui.painter().rect_filled(stage, 5., p().edge);
                let area = egui::Rect::from_center_size(stage.center(), size);
                #[cfg(test)]
                {
                    self.test_rect = Some(area);
                }
                let response = ui
                    .interact(area, ui.scope_id().with("mark"), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Crosshair);
                ui.painter().image(
                    id,
                    area,
                    egui::Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::WHITE,
                );
                let pw = page.width as f32;
                let ph = page.height as f32;
                let to_pixel = |pt: egui::Pos2| {
                    pos2(
                        (pt.x - area.left()) * pw / size.x,
                        (pt.y - area.top()) * ph / size.y,
                    )
                };
                let to_screen = |x: usize, y: usize| {
                    area.min + vec2(x as f32 * size.x / pw, y as f32 * size.y / ph)
                };
                let mut remove = None;
                for (index, m) in page.masks.iter().enumerate() {
                    let rect = egui::Rect::from_min_max(
                        to_screen(m.left, m.top),
                        to_screen(m.right, m.bottom),
                    );
                    let fill = if self.reveal {
                        Color32::from_rgba_unmultiplied(168, 91, 255, 95)
                    } else {
                        Color32::BLACK
                    };
                    ui.painter().rect_filled(rect, 0., fill);
                    if response.clicked()
                        && response
                            .interact_pointer_pos()
                            .is_some_and(|pt| rect.contains(pt))
                    {
                        remove = Some(index);
                    }
                }
                if let Some(i) = remove {
                    page.masks.remove(i);
                    page.checked = false;
                }
                if response.drag_started() {
                    self.drag = ui.input(|i| i.pointer.press_origin()).map(to_pixel);
                }
                if let Some(start) = self.drag {
                    if let Some(pt) = ui.input(|i| i.pointer.latest_pos()) {
                        let rect = egui::Rect::from_two_pos(
                            to_screen(start.x as usize, start.y as usize),
                            pt,
                        )
                        .intersect(area);
                        ui.painter()
                            .rect_filled(rect, 0., Color32::from_black_alpha(205));
                        if response.drag_stopped() {
                            let end = to_pixel(pt);
                            page.add(
                                [start.x as f64, start.y as f64, end.x as f64, end.y as f64],
                                4,
                            );
                        }
                    }
                    if !ui.input(|i| i.pointer.primary_down()) {
                        self.drag = None;
                    }
                }
            });
        let mut export = false;
        ui.add_space(7.);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.reveal, |ui| {
                ui.checkbox(&mut page.checked, "Seite geprüft");
            });
            ui.label(format!("{checked} von {count} geprüft"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = live && checked == count && marks > 0 && !self.reveal && page.checked;
                if ui
                    .add_enabled_ui(ready, |ui| ui::primary(ui, "Kopie speichern …"))
                    .inner
                    .clicked()
                {
                    export = true;
                }
            });
        });
        if export {
            self.export(ui.ctx());
        }
        ui::muted(
            ui,
            "Nur Seitenbilder. Prüfe auch bisher verdeckte Inhalte. Formulare, Signaturen und Anhänge entfallen.",
        );
    }
}

// Exercise the real egui coordinate conversion and pointer handling on a scan.
#[cfg(test)]
pub fn exercise_scan_drag(mut page: Page) -> Page {
    page.checked = true;
    let mut editor = Editor {
        pages: vec![page],
        ..Default::default()
    };
    let ctx = egui::Context::default();
    let frame = |editor: &mut Editor, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), vec2(760., 760.))),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| editor.draw(ui, &AppSettings::default(), false))
            .textures_delta
            .clear();
    };
    for _ in 0..3 {
        frame(&mut editor, vec![]);
    }
    let rect = editor.test_rect.unwrap();
    let start = rect.min + rect.size() * vec2(0.062, 0.4);
    let end = rect.min + rect.size() * vec2(0.72, 0.54);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &mut editor,
        vec![egui::Event::PointerMoved(start), button(start, true)],
    );
    frame(&mut editor, vec![egui::Event::PointerMoved(end)]);
    frame(&mut editor, vec![button(end, false)]);
    let page = editor.pages.pop().unwrap();
    assert!(!page.checked);
    assert_eq!(page.masks.len(), 1);
    page
}
