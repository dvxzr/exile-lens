//! Заметки к билду. Они лежат внутри кода билда, как в Path of Building.

use eframe::egui::{self, Frame, Margin, RichText, Stroke};

use crate::i18n::Tr;
use crate::ui::{display, DIM, FIELD, LINE, PANEL};

#[derive(Default)]
pub struct NotesView {
    pub open: bool,
    text: String,
    /// Текст, с которым окно открыли: если он не менялся, сохранять нечего.
    original: String,
    focus: bool,
}

impl NotesView {
    pub fn show(&mut self, current: &str) {
        self.open = true;
        self.text = current.to_owned();
        self.original = current.to_owned();
        self.focus = true;
    }

    /// Рисует окно. При закрытии возвращает новый текст, если он изменился.
    pub fn ui(&mut self, ctx: &egui::Context, tr: &Tr, viewing: bool) -> Option<String> {
        if !self.open {
            return None;
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("notes")).frame(frame).show(ctx, |ui| {
            ui.set_width(680.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t("notes.title")).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            let hint = tr.t(if viewing { "notes.other" } else { "notes.hint" });
            ui.label(RichText::new(hint).size(13.0).color(DIM));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .hint_text(tr.t("notes.empty"))
                        .desired_rows(14)
                        .desired_width(f32::INFINITY)
                        .background_color(FIELD)
                        .margin(Margin::symmetric(12, 10)),
                );
                if std::mem::take(&mut self.focus) {
                    edit.request_focus();
                }
            });
        });
        if close || modal.should_close() {
            self.open = false;
            return (self.text != self.original).then(|| self.text.clone());
        }
        None
    }
}
