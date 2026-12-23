//! Окно «Мои билды»: сохранить открытый билд под именем, открыть или удалить сохранённый.

use eframe::egui::{self, Frame, Margin, RichText, Stroke};

use crate::i18n::Tr;
use crate::library::Saved;
use crate::ui::{display, DIM, FIELD, INK, LINE, MID, PANEL, UP, WARN};

/// Что сейчас открыто в программе.
pub struct Current<'a> {
    /// Номер открытого билда в библиотеке, если он сохранён.
    pub saved_id: Option<&'a str>,
    pub name: &'a str,
    /// Имя, которое стоит предложить несохранённому билду.
    pub suggestion: &'a str,
    /// Открыт чужой билд для просмотра: сохранять его в свои нельзя, пока он не стал своим.
    pub viewing: bool,
    pub busy: bool,
}

#[derive(Default)]
pub struct Wish {
    pub save_as: Option<String>,
    pub rename: Option<String>,
    pub open: Option<String>,
    pub delete: Option<String>,
}

#[derive(Default)]
pub struct LibraryView {
    pub open: bool,
    name: String,
    /// Имя ещё не подставлено в поле: это делается при первом кадре после открытия.
    fill_name: bool,
    /// Билд, для которого спросили «удалить насовсем?».
    confirm: Option<String>,
    pub builds: Vec<Saved>,
    pub error: Option<String>,
}

impl LibraryView {
    pub fn show(&mut self, builds: Vec<Saved>) {
        self.open = true;
        self.builds = builds;
        self.fill_name = true;
        self.confirm = None;
        self.error = None;
    }

    pub fn ui(&mut self, ctx: &egui::Context, tr: &Tr, current: &Current) -> Wish {
        let mut wish = Wish::default();
        if !self.open {
            return wish;
        }
        if std::mem::take(&mut self.fill_name) {
            self.name = if current.saved_id.is_some() { current.name } else { current.suggestion }.to_owned();
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("library")).frame(frame).show(ctx, |ui| {
            ui.set_width(640.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t("lib.title")).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);

            // Открытый билд: сохранить под именем или переименовать.
            if current.viewing {
                ui.label(RichText::new(tr.t("lib.viewing")).size(13.0).color(DIM));
            } else {
                let saved = current.saved_id.is_some();
                ui.horizontal(|ui| {
                    let name = self.name.trim().to_owned();
                    let (label, ready) =
                        if saved { ("lib.rename", !name.is_empty() && name != current.name) } else { ("lib.save", !name.is_empty()) };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(ready && !current.busy, egui::Button::new(tr.t(label))).clicked() {
                            if saved {
                                wish.rename = Some(name);
                            } else {
                                wish.save_as = Some(name);
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.name)
                                .hint_text(tr.t("lib.name_hint"))
                                .desired_width(f32::INFINITY)
                                .background_color(FIELD)
                                .margin(Margin::symmetric(10, 7)),
                        );
                    });
                });
                let (note, color) = if saved { ("lib.saved_note", UP) } else { ("lib.unsaved_note", WARN) };
                ui.label(RichText::new(tr.t(note)).size(13.0).color(color));
            }
            if let Some(error) = &self.error {
                ui.label(RichText::new(tr.f("lib.failed", &[("detail", error)])).size(13.0).color(WARN));
            }
            ui.add_space(10.0);
            ui.separator();

            if self.builds.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(tr.t("lib.empty")).color(DIM));
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for build in &self.builds {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let is_current = current.saved_id == Some(build.id.as_str()) && !current.viewing;
                            if self.confirm.as_deref() == Some(build.id.as_str()) {
                                if ui.button(tr.t("lib.keep")).clicked() {
                                    self.confirm = None;
                                }
                                if ui.button(RichText::new(tr.t("lib.yes")).color(WARN)).clicked() {
                                    wish.delete = Some(build.id.clone());
                                    self.confirm = None;
                                }
                                ui.label(RichText::new(tr.t("lib.confirm")).size(13.0).color(MID));
                            } else {
                                if ui.add(egui::Button::new(RichText::new(tr.t("lib.delete")).color(DIM)).frame(false)).clicked() {
                                    self.confirm = Some(build.id.clone());
                                }
                                if is_current {
                                    ui.label(RichText::new(tr.t("lib.current")).size(13.0).color(UP));
                                } else if ui.add_enabled(!current.busy, egui::Button::new(tr.t("lib.open"))).clicked() {
                                    wish.open = Some(build.id.clone());
                                }
                            }
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add(egui::Label::new(RichText::new(&build.name).color(INK).variation("wght", 500.0)).truncate());
                                let class = if build.ascendancy.is_empty() || build.ascendancy == "None" {
                                    tr.name(&build.class).to_owned()
                                } else {
                                    format!("{}, {}", tr.name(&build.ascendancy), tr.name(&build.class))
                                };
                                let mut line = tr.f("app.level", &[("class", &class), ("level", &build.level.to_string())]);
                                if !build.skill.is_empty() {
                                    line = format!("{line} · {} · {}", tr.name(&build.skill), tr.num(build.dps, 0));
                                }
                                ui.add(egui::Label::new(RichText::new(line).size(13.0).color(DIM)).truncate());
                            });
                        });
                    });
                    ui.add_space(4.0);
                    ui.separator();
                }
            });
        });
        if close || modal.should_close() {
            self.open = false;
        }
        wish
    }
}
