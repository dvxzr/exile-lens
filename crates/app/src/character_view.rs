//! Окно персонажа: класс, восхождение и уровень. В нём же начинается новый пустой билд.

use eframe::egui::{self, Frame, Margin, RichText, Stroke};
use exile_lens_engine::Classes;

use crate::i18n::Tr;
use crate::ui::{display, DIM, LINE, PANEL, WARN};

#[derive(Default)]
pub struct Wish {
    /// Нужен список классов.
    pub load: bool,
    /// Начать новый билд: класс, восхождение, уровень.
    pub create: Option<(u32, u32, u32)>,
    /// Изменить открытый билд: восхождение и уровень.
    pub apply: Option<(u32, u32)>,
}

#[derive(Default)]
pub struct CharacterView {
    pub open: bool,
    /// Окно собирает новый билд, а не правит открытый.
    creating: bool,
    data: Option<Classes>,
    asked: bool,
    /// Выбор в окне ещё не заполнен из открытого билда.
    fill: bool,
    class: u32,
    ascendancy: u32,
    level: u32,
}

impl CharacterView {
    pub fn show(&mut self, creating: bool) {
        self.open = true;
        self.creating = creating;
        // Список читается заново: в нём же приходит класс и уровень открытого билда.
        self.asked = false;
        self.data = None;
        self.fill = true;
    }

    pub fn set(&mut self, data: Classes) {
        self.data = Some(data);
    }

    /// Окно дорисовано. Нужно для снимков окна.
    pub fn settled(&self) -> bool {
        !self.open || self.data.is_some()
    }

    pub fn ui(&mut self, ctx: &egui::Context, tr: &Tr, busy: bool) -> Wish {
        let mut wish = Wish::default();
        if !self.open {
            return wish;
        }
        if !self.asked && !busy {
            self.asked = true;
            wish.load = true;
        }
        if let Some(data) = self.data.as_ref().filter(|_| self.fill) {
            self.fill = false;
            self.class = data.class_id;
            // Новый билд начинается без восхождения: его выбирают осознанно.
            self.ascendancy = if self.creating { 0 } else { data.ascend_id };
            self.level = data.level.clamp(1, 100);
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("character")).frame(frame).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.horizontal(|ui| {
                let title = tr.t(if self.creating { "char.new" } else { "char.edit" });
                ui.label(RichText::new(title).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            let Some(data) = &self.data else {
                ui.add_space(8.0);
                ui.label(RichText::new(tr.t("char.loading")).color(DIM));
                return;
            };
            let note = tr.t(if self.creating { "char.new_note" } else { "char.class_note" });
            ui.label(RichText::new(note).size(13.0).color(DIM));
            ui.add_space(12.0);

            ui.label(RichText::new(tr.t("char.class")).size(13.0).color(DIM));
            ui.horizontal_wrapped(|ui| {
                for class in &data.classes {
                    let chosen = class.id == self.class;
                    // Класс открытого билда не меняется: остальные кнопки выключены.
                    let button = ui.add_enabled(self.creating || chosen, egui::Button::new(tr.name(&class.name)).selected(chosen));
                    if button.clicked() && !chosen {
                        self.class = class.id;
                        self.ascendancy = 0;
                    }
                }
            });
            ui.add_space(12.0);

            ui.label(RichText::new(tr.t("char.asc")).size(13.0).color(DIM));
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new(tr.t("char.no_asc")).selected(self.ascendancy == 0)).clicked() {
                    self.ascendancy = 0;
                }
                for ascendancy in data.classes.iter().filter(|c| c.id == self.class).flat_map(|c| &c.ascendancies) {
                    if ui.add(egui::Button::new(tr.name(&ascendancy.name)).selected(self.ascendancy == ascendancy.id)).clicked() {
                        self.ascendancy = ascendancy.id;
                    }
                }
            });
            if !self.creating && self.ascendancy != data.ascend_id && data.ascend_id != 0 {
                ui.label(RichText::new(tr.t("char.asc_note")).size(13.0).color(WARN));
            }
            ui.add_space(12.0);

            ui.label(RichText::new(tr.t("char.level")).size(13.0).color(DIM));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.add_enabled(self.level > 1, egui::Button::new("−").min_size(egui::Vec2::splat(28.0))).clicked() {
                    self.level -= 1;
                }
                ui.add(egui::DragValue::new(&mut self.level).range(1..=100).speed(0.2));
                if ui.add_enabled(self.level < 100, egui::Button::new("+").min_size(egui::Vec2::splat(28.0))).clicked() {
                    self.level += 1;
                }
            });
            ui.add_space(16.0);

            if self.creating {
                if ui.add_enabled(!busy && self.class != 0, egui::Button::new(tr.t("char.create"))).clicked() {
                    wish.create = Some((self.class, self.ascendancy, self.level));
                }
            } else {
                let changed = self.ascendancy != data.ascend_id || self.level != data.level;
                if ui.add_enabled(!busy && changed, egui::Button::new(tr.t("char.apply"))).clicked() {
                    wish.apply = Some((self.ascendancy, self.level));
                }
            }
        });
        if close || modal.should_close() || wish.create.is_some() || wish.apply.is_some() {
            self.open = false;
        }
        wish
    }
}
