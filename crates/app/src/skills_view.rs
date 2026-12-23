//! Экран умений: группы камней, что даёт каждый камень поддержки и какие стоит добавить.

use eframe::egui::{self, Color32, Frame, Margin, RichText, Stroke, Vec2};
use exile_lens_engine::{SkillGroup, Skills, SupportOption};

use crate::art::Art;
use crate::gains::changes;
use crate::i18n::Tr;
use crate::ui::{caps, card, display, DIM, EDGE, FIELD, INK, LINE, MID, PANEL, UP, WARN};
use crate::widgets::{pill, toggle, CHOSEN, HOVER};

/// Сколько вариантов камней показывать сразу. Остальные находятся поиском.
const SHOWN: usize = 14;

#[derive(Default)]
pub struct Wish {
    /// Прочитать группы; внутри номер группы для подробностей.
    pub load: Option<Option<u32>>,
    /// Подобрать камни поддержки для группы.
    pub options: Option<u32>,
    /// Прочитать названия всех активных умений.
    pub names: bool,
    pub add_support: Option<(u32, String)>,
    pub remove_gem: Option<(u32, u32)>,
    /// Группа, место камня и новый уровень.
    pub level: Option<(u32, u32, u32)>,
    /// Группа, место камня и новое качество.
    pub quality: Option<(u32, u32, u32)>,
    /// Группа, место камня и включён ли он.
    pub enabled: Option<(u32, u32, bool)>,
    pub add_skill: Option<String>,
    pub remove_group: Option<u32>,
    pub main: Option<u32>,
}

#[derive(Default)]
pub struct SkillsView {
    data: Option<Skills>,
    asked: bool,
    fresh: bool,
    /// Выбранная группа. Ноль значит «основное умение».
    pub selected: u32,
    options: Option<(u32, Vec<SupportOption>)>,
    options_asked: bool,
    search: String,
    /// Открыт выбор нового умения.
    picking: bool,
    names: Option<Vec<String>>,
    names_asked: bool,
    pick_search: String,
    /// Группа, для которой спросили «удалить умение?».
    confirm: Option<u32>,
}

impl SkillsView {
    /// Билд изменился: группы и подбор нужно прочитать заново.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
        self.options_asked = false;
    }

    /// Открыт другой билд.
    pub fn reset(&mut self) {
        let names = self.names.take();
        *self = SkillsView { names, ..Default::default() };
    }

    pub fn set(&mut self, data: Skills) {
        // Выбранной группы больше нет: показываем основное умение.
        if !data.groups.iter().any(|g| g.index == self.selected) {
            self.selected = data.groups.iter().find(|g| g.main).or(data.groups.first()).map_or(0, |g| g.index);
        }
        // Подробности пришли не для той группы, которая выбрана: спрашиваем ещё раз.
        let detailed = data.groups.iter().find(|g| g.index == self.selected).is_none_or(|g| g.dps.is_some());
        self.fresh = detailed;
        self.asked = detailed;
        self.data = Some(data);
    }

    pub fn set_options(&mut self, group: u32, options: Vec<SupportOption>) {
        self.options = Some((group, options));
    }

    pub fn set_names(&mut self, names: Vec<String>) {
        self.names = Some(names);
    }

    pub fn select(&mut self, group: u32) {
        if self.selected != group {
            self.selected = group;
            self.asked = false;
            self.options_asked = false;
            self.confirm = None;
        }
    }

    /// Экран дорисован: группы и подбор посчитаны для текущего билда.
    pub fn settled(&self) -> bool {
        self.asked && self.fresh && self.options.as_ref().is_some_and(|o| o.0 == self.selected) && self.options_asked
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, busy: bool) -> Wish {
        let mut wish = Wish::default();
        if !self.asked {
            self.asked = true;
            wish.load = Some((self.selected > 0).then_some(self.selected));
        }
        let Some(data) = &self.data else {
            ui.label(RichText::new(tr.t("sk.loading")).color(DIM));
            return wish;
        };
        if self.fresh && !self.options_asked && self.selected > 0 {
            self.options_asked = true;
            wish.options = Some(self.selected);
        }
        let mut select = None;
        let mut pick = false;

        egui::Panel::left("skill-groups")
            .exact_size(270.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 0, right: 18, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                card().inner_margin(Margin::same(6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("sk-groups").show(ui, |ui| {
                        for group in &data.groups {
                            let chosen = group.index == self.selected;
                            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::click());
                            if chosen || response.hovered() {
                                let fill = if chosen { CHOSEN } else { HOVER };
                                ui.painter().rect_filled(rect, 8.0, fill);
                            }
                            let mut row = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect.shrink2(Vec2::new(10.0, 7.0)))
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            art.gem(&mut row, &group.name, 36.0);
                            row.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let name = if group.name.is_empty() { tr.t("sk.empty_group") } else { tr.name(&group.name) };
                                ui.add(
                                    egui::Label::new(RichText::new(name).color(INK).variation("wght", 500.0)).truncate().selectable(false),
                                );
                                let supports = group.gems.iter().filter(|g| g.support).count();
                                let mut sub = tr.f("sk.supports", &[("n", &supports.to_string())]);
                                if group.main {
                                    sub = format!("{} · {sub}", tr.t("sk.main"));
                                }
                                ui.add(
                                    egui::Label::new(RichText::new(sub).size(13.0).color(if group.main { UP } else { DIM }))
                                        .truncate()
                                        .selectable(false),
                                );
                            });
                            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                select = Some(group.index);
                            }
                            ui.add_space(2.0);
                        }
                    });
                });
                ui.add_space(8.0);
                let add = egui::Button::new(tr.t("sk.add_skill")).min_size(Vec2::new(ui.available_width(), 34.0)).corner_radius(10.0);
                if ui.add_enabled(!busy, add).clicked() {
                    pick = true;
                }
            });

        let group = data.groups.iter().find(|g| g.index == self.selected);
        egui::ScrollArea::vertical().id_salt("sk-detail").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(760.0));
            let Some(group) = group else {
                ui.label(RichText::new(tr.t("sk.no_groups")).color(DIM));
                return;
            };
            card().inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                header(ui, tr, art, group, busy, &mut self.confirm, &mut wish);
            });
            ui.add_space(12.0);
            card().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 6 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                gems(ui, tr, art, group, busy, &mut wish);
            });
            ui.add_space(12.0);
            card().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 10 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                supports(ui, tr, art, group, busy, &mut self.search, self.options.as_ref(), &mut wish);
            });
            ui.add_space(20.0);
        });

        if let Some(index) = select {
            self.select(index);
        }
        if pick {
            self.picking = true;
            self.pick_search.clear();
        }
        self.pick_window(ui.ctx(), tr, art, &mut wish);
        wish
    }
}

fn header(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, group: &SkillGroup, busy: bool, confirm: &mut Option<u32>, wish: &mut Wish) {
    {
        ui.horizontal(|ui| {
            art.gem(ui, &group.name, 48.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let name = if group.name.is_empty() { tr.t("sk.empty_group") } else { tr.name(&group.name) };
                ui.label(RichText::new(name).family(display()).size(22.0).variation("wght", 500.0));
                let line = match group.dps {
                    Some(dps) => tr.f("sk.dps", &[("n", &tr.num(dps, 0))]),
                    None => tr.t("sk.loading").to_owned(),
                };
                ui.label(RichText::new(line).color(MID));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if *confirm == Some(group.index) {
                    if ui.button(tr.t("lib.keep")).clicked() {
                        *confirm = None;
                    }
                    if ui.add_enabled(!busy, egui::Button::new(RichText::new(tr.t("lib.yes")).color(WARN))).clicked() {
                        wish.remove_group = Some(group.index);
                        *confirm = None;
                    }
                } else if ui.add(egui::Button::new(RichText::new(tr.t("sk.remove_skill")).color(DIM)).frame(false)).clicked() {
                    *confirm = Some(group.index);
                }
                if group.main {
                    pill(ui, tr.t("sk.main"), UP);
                } else if ui.add_enabled(!busy, egui::Button::new(tr.t("sk.make_main"))).clicked() {
                    wish.main = Some(group.index);
                }
            });
        });
    }
}

/// Камни поддержки, которые можно добавить: поиск и список от самого выгодного по урону.
#[allow(clippy::too_many_arguments)]
fn supports(
    ui: &mut egui::Ui,
    tr: &Tr,
    art: &mut Art,
    group: &SkillGroup,
    busy: bool,
    search: &mut String,
    options: Option<&(u32, Vec<SupportOption>)>,
    wish: &mut Wish,
) {
    {
        caps(ui, tr.t("sk.add_support"));
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(search)
                .hint_text(tr.t("sk.search"))
                .desired_width(f32::INFINITY)
                .background_color(crate::ui::BG)
                .margin(Margin::symmetric(12, 8)),
        );
        ui.add_space(6.0);
        let Some((_, options)) = options.filter(|o| o.0 == group.index) else {
            ui.label(RichText::new(tr.t("sk.trying")).color(DIM));
            return;
        };
        let needle = search.trim().to_lowercase();
        let found: Vec<&SupportOption> = options
            .iter()
            .filter(|o| needle.is_empty() || o.name.to_lowercase().contains(&needle) || tr.name(&o.name).to_lowercase().contains(&needle))
            .collect();
        if found.is_empty() {
            ui.label(RichText::new(tr.t("sk.none")).color(DIM));
            return;
        }
        let shown = found.len().min(SHOWN);
        for (i, option) in found.iter().take(SHOWN).enumerate() {
            let (text, color) = gain_text(&option.changes, tr);
            let controls = Controls { button: Some(tr.t("sk.add")), ..Default::default() };
            if gem_row(ui, tr, art, &option.name, &text, color, &controls, busy, i + 1 < shown).clicked {
                wish.add_support = Some((group.index, option.name.clone()));
            }
        }
        if found.len() > SHOWN {
            ui.add_space(6.0);
            let note = tr.f("sk.shown", &[("n", &SHOWN.to_string()), ("total", &found.len().to_string())]);
            ui.label(RichText::new(note).size(13.0).color(DIM));
        }
    }
}

impl SkillsView {
    /// Окно выбора нового умения.
    fn pick_window(&mut self, ctx: &egui::Context, tr: &Tr, art: &mut Art, wish: &mut Wish) {
        if !self.picking {
            return;
        }
        if self.names.is_none() && !self.names_asked {
            self.names_asked = true;
            wish.names = true;
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(16));
        let mut picked = None;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("pick-skill")).frame(frame).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t("sk.pick")).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.pick_search)
                    .hint_text(tr.t("sk.pick_search"))
                    .desired_width(f32::INFINITY)
                    .background_color(FIELD)
                    .margin(Margin::symmetric(10, 7)),
            );
            ui.add_space(6.0);
            let Some(names) = &self.names else {
                ui.label(RichText::new(tr.t("sk.loading")).color(DIM));
                return;
            };
            let needle = self.pick_search.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for name in names
                    .iter()
                    .filter(|n| needle.is_empty() || n.to_lowercase().contains(&needle) || tr.name(n).to_lowercase().contains(&needle))
                {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::click());
                    // Картинки качаются только для строк, которые видно.
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 8.0, Color32::from_rgb(0x1e, 0x1e, 0x21));
                    }
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(Vec2::new(8.0, 4.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    art.gem(&mut row, name, 30.0);
                    row.add(egui::Label::new(RichText::new(tr.name(name)).color(INK)).truncate().selectable(false));
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        picked = Some(name.clone());
                    }
                }
            });
        });
        if let Some(name) = picked {
            wish.add_skill = Some(name);
            self.picking = false;
        } else if close || modal.should_close() {
            self.picking = false;
        }
    }
}

/// Первые изменения одной строкой и её цвет: зелёный для прибавки, тёплый для потери.
fn gain_text(list: &[exile_lens_engine::StatChange], tr: &Tr) -> (String, Color32) {
    let gains = changes(list, tr);
    if gains.is_empty() {
        return (tr.t("sk.no_gain").to_owned(), DIM);
    }
    let good = gains.first().is_none_or(|g| g.1);
    (gains.iter().take(2).map(|g| g.0.as_str()).collect::<Vec<_>>().join(", "), if good { UP } else { WARN })
}

/// Камни группы: активное умение и поддержки с их вкладом.
fn gems(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, group: &SkillGroup, busy: bool, wish: &mut Wish) {
    caps(ui, tr.t("sk.gems"));
    ui.add_space(2.0);
    let count = group.gems.len();
    for (i, gem) in group.gems.iter().enumerate() {
        let (text, color) = if !gem.enabled {
            (tr.t("sk.off").to_owned(), DIM)
        } else if gem.support {
            gain_text(&gem.changes, tr)
        } else {
            (tr.t("sk.active").to_owned(), DIM)
        };
        let controls = Controls {
            level: Some((gem.level, gem.max_level)),
            // У камней поддержки качества нет.
            quality: (!gem.support).then_some(gem.quality),
            enabled: Some(gem.enabled),
            button: gem.support.then(|| tr.t("sk.remove")),
        };
        let asked = gem_row(ui, tr, art, &gem.name, &text, color, &controls, busy, i + 1 < count);
        if asked.clicked {
            wish.remove_gem = Some((group.index, gem.slot));
        }
        if let Some(level) = asked.level {
            wish.level = Some((group.index, gem.slot, level));
        }
        if let Some(quality) = asked.quality {
            wish.quality = Some((group.index, gem.slot, quality));
        }
        if let Some(enabled) = asked.enabled {
            wish.enabled = Some((group.index, gem.slot, enabled));
        }
    }
}

/// Что можно менять в строке камня.
#[derive(Default)]
struct Controls<'a> {
    /// Уровень и его предел.
    level: Option<(u32, u32)>,
    quality: Option<u32>,
    enabled: Option<bool>,
    button: Option<&'a str>,
}

/// О чём попросили в строке камня.
#[derive(Default)]
struct Asked {
    clicked: bool,
    level: Option<u32>,
    quality: Option<u32>,
    enabled: Option<bool>,
}

/// Число с кнопками меньше и больше. Возвращает новое значение.
fn stepper(ui: &mut egui::Ui, label: &str, value: u32, min: u32, max: u32, step: u32, busy: bool) -> Option<u32> {
    let mut new = None;
    ui.spacing_mut().item_spacing.x = 4.0;
    if ui.add_enabled(!busy && value < max, egui::Button::new("+").min_size(Vec2::splat(26.0))).clicked() {
        new = Some((value + step).min(max));
    }
    ui.add_sized([26.0, 20.0], egui::Label::new(RichText::new(value.to_string()).color(INK)).selectable(false));
    if ui.add_enabled(!busy && value > min, egui::Button::new("−").min_size(Vec2::splat(26.0))).clicked() {
        new = Some(value.saturating_sub(step).max(min));
    }
    ui.label(RichText::new(label).size(13.0).color(DIM));
    ui.add_space(10.0);
    new
}

/// Строка камня: картинка, название, вклад и то, что в камне можно менять.
#[allow(clippy::too_many_arguments)]
fn gem_row(
    ui: &mut egui::Ui,
    tr: &Tr,
    art: &mut Art,
    name: &str,
    text: &str,
    color: Color32,
    controls: &Controls,
    busy: bool,
    line_below: bool,
) -> Asked {
    let mut asked = Asked::default();
    let on = controls.enabled.unwrap_or(true);
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        if let Some(mut enabled) = controls.enabled {
            let hint = tr.t(if enabled { "sk.turn_off" } else { "sk.turn_on" });
            if ui.add_enabled_ui(!busy, |ui| toggle(ui, &mut enabled)).inner.on_hover_text(hint).changed() {
                asked.enabled = Some(enabled);
            }
        }
        art.gem(ui, name, 32.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match controls.button {
                Some(label) => asked.clicked = ui.add_enabled(!busy, egui::Button::new(label)).clicked(),
                // Место под кнопку остаётся, чтобы уровни стояли в один столбец.
                None => {
                    ui.add_space(86.0);
                }
            }
            // У камня с одним уровнем менять нечего.
            if let Some((level, max)) = controls.level.filter(|l| l.1 > 1) {
                asked.level = stepper(ui, tr.t("sk.level_short"), level, 1, max, 1, busy);
            }
            if let Some(quality) = controls.quality {
                asked.quality = stepper(ui, tr.t("sk.quality"), quality, 0, 20, 5, busy);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(2.0);
                let title = RichText::new(tr.name(name)).color(if on { INK } else { DIM }).variation("wght", 500.0);
                ui.add(egui::Label::new(title).truncate());
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).truncate());
            });
        });
    });
    ui.add_space(5.0);
    if line_below {
        let line = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
        ui.painter().rect_filled(line, 0.0, EDGE);
    }
    asked
}
