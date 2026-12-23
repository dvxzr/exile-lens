//! Сборка своей вещи: база, свойства с уровнями и что даст каждое.

use eframe::egui::{self, Color32, Frame, Margin, RichText, Stroke};
use exile_lens_engine::{CraftBase, CraftFamily, CraftPick, Crafted, ItemDetail};

use crate::art::Art;
use crate::gains::changes;
use crate::i18n::Tr;
use crate::items_view::card;
use crate::ui::{DIM, FIELD, INK, LINE, MID, PANEL, UP, WARN};

const GOLD: Color32 = Color32::from_rgb(0xe3, 0xd5, 0x8a);

/// Что панель просит у движка после кадра.
#[derive(Default)]
pub struct Wish {
    pub bases: Option<String>,
    pub craft: Option<(String, String, Vec<CraftPick>)>,
    pub fill: Option<(String, String)>,
    pub equip: Option<(String, String)>,
}

#[derive(Default)]
pub struct CraftPanel {
    slot: String,
    bases: Option<Vec<CraftBase>>,
    bases_asked: bool,
    filter: String,
    pub base: Option<String>,
    picks: Vec<CraftPick>,
    data: Option<Crafted>,
    trial: Option<ItemDetail>,
    asked: bool,
    fresh: bool,
    /// Сразу после загрузки свойств заполнить вещь по урону. Нужно для снимков окна.
    pub fill_now: bool,
    /// Движок подбирает свойства по урону, ответа ещё нет.
    filling: bool,
}

impl CraftPanel {
    /// Билд изменился: прибавки нужно пересчитать.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
    }

    pub fn set_bases(&mut self, slot: &str, bases: Vec<CraftBase>) {
        if slot == self.slot {
            self.bases = Some(bases);
        }
    }

    pub fn set_crafted(&mut self, slot: &str, data: Crafted, trial: ItemDetail) {
        if slot == self.slot {
            self.data = Some(data);
            self.trial = Some(trial);
            self.fresh = true;
        }
    }

    pub fn set_picks(&mut self, slot: &str, picks: Vec<CraftPick>) {
        if slot == self.slot {
            self.picks = picks;
            self.filling = false;
            self.invalidate();
        }
    }

    pub fn settled(&self) -> bool {
        self.bases.is_some() && (self.base.is_none() || (self.asked && self.fresh)) && !self.fill_now && !self.filling
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, slot: &str, busy: bool) -> Wish {
        let mut wish = Wish::default();
        if slot != self.slot {
            let (base, fill_now) = if self.slot.is_empty() { (self.base.take(), self.fill_now) } else { (None, false) };
            *self = CraftPanel { slot: slot.to_owned(), base, fill_now, ..Default::default() };
        }
        if !self.bases_asked {
            self.bases_asked = true;
            wish.bases = Some(self.slot.clone());
        }
        let Some(base) = self.base.clone() else {
            self.pick_base(ui, tr, art);
            return wish;
        };
        if !self.asked {
            self.asked = true;
            wish.craft = Some((self.slot.clone(), base.clone(), self.picks.clone()));
        }

        let mut change_base = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr.f("craft.base", &[("name", tr.name(&base))])).size(17.0).variation("wght", 500.0));
            if ui.add(egui::Button::new(RichText::new(tr.t("craft.change")).color(MID)).frame(false)).clicked() {
                change_base = true;
            }
        });
        ui.label(RichText::new(tr.t("craft.hint")).size(13.0).color(DIM));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy && !self.filling, egui::Button::new(tr.t("craft.fill"))).clicked() {
                self.filling = true;
                wish.fill = Some((self.slot.clone(), base.clone()));
            }
            if ui.add_enabled(!self.picks.is_empty(), egui::Button::new(tr.t("craft.clear"))).clicked() {
                self.picks.clear();
                self.invalidate();
            }
        });
        // Итог сборки сразу под кнопками: что вещь даст вместо надетой, и кнопка «Надеть».
        if let (Some(trial), Some(data)) = (&self.trial, &self.data) {
            ui.add_space(8.0);
            Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(10).inner_margin(Margin::symmetric(14, 10)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ready = self.fresh && !busy && !trial.unreadable && !trial.wrong_slot;
                            if ui.add_enabled(ready, egui::Button::new(tr.t("items.equip"))).clicked() {
                                wish.equip = Some((self.slot.clone(), data.raw.clone()));
                            }
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(tr.t("items.trial_title")).size(13.0).color(DIM));
                                let gains = changes(&trial.changes, tr);
                                if gains.is_empty() {
                                    ui.label(RichText::new(tr.t("items.same")).color(DIM));
                                }
                                for (text, good) in gains.iter().take(4) {
                                    ui.label(RichText::new(text).color(if *good { UP } else { WARN }));
                                }
                            });
                        });
                    });
                },
            );
        }
        if self.fill_now && self.data.is_some() {
            self.fill_now = false;
            self.filling = true;
            wish.fill = Some((self.slot.clone(), base.clone()));
        }

        let mut changed = false;
        match &self.data {
            None => {
                ui.add_space(8.0);
                ui.label(RichText::new(tr.t("craft.loading")).color(DIM));
            }
            Some(data) => {
                for prefix in [true, false] {
                    let count = data.families.iter().filter(|f| f.prefix == prefix && f.chosen.is_some()).count();
                    ui.add_space(14.0);
                    let key = if prefix { "craft.prefixes" } else { "craft.suffixes" };
                    ui.label(RichText::new(tr.f(key, &[("n", &count.to_string())])).variation("wght", 500.0));
                    for family in data.families.iter().filter(|f| f.prefix == prefix) {
                        ui.separator();
                        changed |= family_row(ui, tr, family, &mut self.picks);
                    }
                }
            }
        }
        if changed {
            self.invalidate();
        }

        if let Some(trial) = self.trial.as_ref().filter(|_| self.data.is_some()) {
            ui.add_space(18.0);
            Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(10).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                card(ui, tr, art, trial, "items.trial_title", "items.same");
            });
        }
        if change_base {
            self.base = None;
            self.picks.clear();
            self.data = None;
            self.trial = None;
            self.invalidate();
        }
        wish
    }

    fn pick_base(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art) {
        ui.label(RichText::new(tr.t("craft.base_title")).size(17.0).variation("wght", 500.0));
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr.t("craft.base_search")).desired_width(f32::INFINITY));
        ui.add_space(6.0);
        let Some(bases) = &self.bases else {
            ui.label(RichText::new(tr.t("craft.loading")).color(DIM));
            return;
        };
        let needle = self.filter.trim().to_lowercase();
        let mut picked = None;
        for b in bases
            .iter()
            .filter(|b| {
                needle.is_empty()
                    || b.name.to_lowercase().contains(&needle)
                    || b.kind.to_lowercase().contains(&needle)
                    || tr.name(&b.name).to_lowercase().contains(&needle)
            })
            .take(60)
        {
            let mut facts = vec![b.kind.clone(), tr.f("craft.req", &[("level", &b.level.to_string())])];
            if let (Some(a), Some(z)) = (b.phys_min, b.phys_max) {
                facts.push(format!("{}: {}–{}", tr.t("prop.phys"), tr.num(a, 0), tr.num(z, 0)));
            }
            for (value, label) in [(b.armour, "stat.armour"), (b.evasion, "stat.evasion"), (b.energy_shield, "stat.es")] {
                if let Some(v) = value.filter(|v| *v > 0.0) {
                    facts.push(format!("{}: {}", tr.t(label), tr.num(v, 0)));
                }
            }
            let inner = Frame::new().fill(FIELD).corner_radius(8).inner_margin(Margin::symmetric(12, 7)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    art.item(ui, "", &b.name, egui::vec2(30.0, 40.0));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(tr.name(&b.name)).color(INK));
                        ui.label(RichText::new(facts.join(", ")).size(13.0).color(DIM));
                        if let Some(implicit) = &b.implicit {
                            let lines: Vec<String> = implicit.lines().map(|l| tr.stat(l)).collect();
                            ui.label(RichText::new(lines.join(", ")).size(13.0).color(MID));
                        }
                    });
                });
            });
            let response = inner.response.interact(egui::Sense::click());
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                picked = Some(b.name.clone());
            }
            ui.add_space(2.0);
        }
        if let Some(name) = picked {
            self.base = Some(name);
            self.invalidate();
        }
    }
}

/// Строка семейства свойств: текст, прибавка, кнопки уровней и ползунок значения. Возвращает, изменился ли выбор.
fn family_row(ui: &mut egui::Ui, tr: &Tr, family: &CraftFamily, picks: &mut Vec<CraftPick>) -> bool {
    let mut changed = false;
    let at = picks.iter().position(|p| family.tiers.iter().any(|t| t.id == p.id));
    let shown = at.and_then(|i| family.tiers.iter().find(|t| t.id == picks[i].id)).unwrap_or(&family.tiers[0]);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if at.is_none() {
                if family.blocked {
                    ui.label(RichText::new(tr.t("craft.full")).size(13.0).color(DIM));
                } else if let Some((gain, good)) = changes(&family.gain, tr).into_iter().next() {
                    ui.label(RichText::new(tr.f("craft.best", &[("gain", &gain)])).size(13.0).color(if good { UP } else { WARN }));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
                let color = if at.is_some() {
                    INK
                } else if family.blocked {
                    DIM
                } else {
                    MID
                };
                let text: Vec<String> = shown.text.split(" / ").map(|l| tr.stat(l)).collect();
                ui.label(RichText::new(text.join(" / ")).color(color));
            });
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
        for (i, tier) in family.tiers.iter().enumerate() {
            let on = at.is_some_and(|a| picks[a].id == tier.id);
            let text = RichText::new(format!("T{}", i + 1)).size(13.0).color(if on { Color32::from_rgb(0x17, 0x15, 0x0c) } else { MID });
            let mut button = egui::Button::new(text);
            if on {
                button = button.fill(GOLD);
            }
            let hint = tr.f("craft.req", &[("level", &tier.level.to_string())]);
            if ui.add_enabled(at.is_some() || !family.blocked, button).on_hover_text(hint).clicked() {
                match at {
                    Some(a) if on => {
                        picks.remove(a);
                    }
                    Some(a) => picks[a].id = tier.id.clone(),
                    None => picks.push(CraftPick { id: tier.id.clone(), range: 0.5 }),
                }
                changed = true;
            }
        }
        // Значение внутри диапазона уровня: от худшего к лучшему.
        if let Some(a) = at {
            ui.add_space(10.0);
            let slider = ui.add(egui::Slider::new(&mut picks[a].range, 0.0..=1.0).show_value(false));
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                changed = true;
            }
        }
    });
    changed
}
