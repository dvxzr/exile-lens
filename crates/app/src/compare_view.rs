//! Экран сравнения: свой билд слева, другой справа, показатели посередине, ниже путь к другому билду.

use eframe::egui::{self, Color32, Frame, Margin, Rect, RichText, Stroke, Vec2};
use exile_lens_engine::{BuildSide, Comparison, PathStep, SideItem};

use crate::art::Art;
use crate::gains::changes;
use crate::i18n::Tr;
use crate::items_view::{rarity, slot_key};
use crate::ui::{display, DIM, FIELD, INK, LINE, MID, PANEL, UP, WARN};

const TRACK: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x21);
/// Цвет другого билда во всём экране.
const OTHER: Color32 = WARN;

#[derive(Default)]
pub struct Wish {
    pub compare: Option<String>,
    pub take: Option<String>,
}

#[derive(Default)]
pub struct CompareView {
    pub input: String,
    /// Код, с которым идёт сравнение.
    pub code: Option<String>,
    data: Option<Comparison>,
    asked: bool,
    /// Показанное сравнение посчитано для текущего состояния своего билда.
    fresh: bool,
}

impl CompareView {
    pub fn with_code(code: Option<String>) -> CompareView {
        CompareView { code, ..Default::default() }
    }

    /// Свой билд изменился: сравнение нужно пересчитать.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
    }

    pub fn set(&mut self, data: Comparison) {
        self.data = Some(data);
        self.fresh = true;
    }

    /// Сравнить не получилось: возвращаемся к вводу кода.
    pub fn failed(&mut self) {
        if self.data.is_none() {
            self.code = None;
        }
    }

    pub fn settled(&self) -> bool {
        self.code.is_none() || (self.asked && self.fresh)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, busy: bool) -> Wish {
        let mut wish = Wish::default();
        let Some(code) = self.code.clone() else {
            self.ask_code(ui, tr);
            if let Some(code) = &self.code {
                self.asked = true;
                wish.compare = Some(code.clone());
            }
            return wish;
        };
        if !self.asked {
            self.asked = true;
            wish.compare = Some(code);
        }
        let Some(c) = &self.data else {
            ui.label(RichText::new(tr.t("cmp.loading")).color(DIM));
            return wish;
        };
        let mut reset = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(940.0));
            let width = ui.available_width();
            let side = ((width - 300.0) / 2.0 - 16.0).max(180.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let column = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(Vec2::new(side, 0.0), column, |ui| side_card(ui, tr, &c.mine, "cmp.mine", INK));
                ui.allocate_ui_with_layout(Vec2::new(300.0, 0.0), column, |ui| stats(ui, tr, c));
                ui.allocate_ui_with_layout(Vec2::new(side, 0.0), column, |ui| side_card(ui, tr, &c.other, "cmp.other", OTHER));
            });
            ui.add_space(6.0);
            if ui.add(egui::Button::new(RichText::new(tr.t("cmp.change")).color(MID)).frame(false)).clicked() {
                reset = true;
            }

            ui.add_space(20.0);
            ui.label(RichText::new(tr.t("cmp.path")).family(display()).size(22.0).variation("wght", 500.0));
            if c.steps.is_empty() {
                ui.label(RichText::new(tr.t("cmp.same")).color(DIM));
            } else {
                ui.label(RichText::new(tr.t("cmp.path_sub")).color(DIM));
                ui.add_space(8.0);
                let max = c.steps.iter().map(|s| s.dps).fold(c.mine.dps(), f64::max).max(1.0);
                path_row(ui, tr, None, tr.t("cmp.now").to_owned(), String::new(), None, c.mine.dps(), c.mine.dps(), max, busy, &mut wish);
                let mut before = c.mine.dps();
                for (i, s) in c.steps.iter().enumerate() {
                    let (title, sub, color) = step_title(tr, c, s);
                    path_row(ui, tr, Some((i + 1, s)), title, sub, color, before, s.dps, max, busy, &mut wish);
                    before = s.dps;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add_enabled(!busy, egui::Button::new(tr.t("cmp.take_all"))).clicked() {
                        wish.take = Some("all".into());
                    }
                    if !c.residual.is_empty() {
                        ui.label(RichText::new(tr.t("cmp.residual")).size(13.0).color(DIM));
                    }
                });
            }

            let slots: Vec<&str> =
                c.steps.iter().map(|s| s.part.as_str()).filter(|p| !matches!(*p, "tree" | "skills" | "config")).collect();
            if !slots.is_empty() {
                section(ui, tr.t("cmp.items"));
                for slot in slots {
                    ui.columns(2, |cols| {
                        item_card(&mut cols[0], tr, art, slot, c.mine.item(slot));
                        item_card(&mut cols[1], tr, art, slot, c.other.item(slot));
                    });
                    ui.add_space(8.0);
                }
            }

            section(ui, tr.t("cmp.skills"));
            ui.columns(2, |cols| {
                skills(&mut cols[0], tr, &c.mine);
                skills(&mut cols[1], tr, &c.other);
            });

            section(ui, tr.t("cmp.tree"));
            ui.columns(2, |cols| {
                names(&mut cols[0], tr, "cmp.only_mine", &c.only_mine, INK);
                names(&mut cols[1], tr, "cmp.only_other", &c.only_other, OTHER);
            });
            ui.add_space(20.0);
        });
        if reset {
            self.code = None;
            self.data = None;
            self.asked = false;
        }
        wish
    }

    fn ask_code(&mut self, ui: &mut egui::Ui, tr: &Tr) {
        ui.set_max_width(ui.available_width().min(640.0));
        ui.label(RichText::new(tr.t("cmp.title")).family(display()).size(22.0).variation("wght", 500.0));
        ui.label(RichText::new(tr.t("cmp.hint")).color(DIM));
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::multiline(&mut self.input).desired_rows(4).desired_width(f32::INFINITY).hint_text(tr.t("import.placeholder")),
        );
        ui.add_space(4.0);
        if ui.add_enabled(!self.input.trim().is_empty(), egui::Button::new(tr.t("cmp.go"))).clicked() {
            self.code = Some(self.input.trim().to_owned());
            self.data = None;
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(22.0);
    ui.label(RichText::new(title).size(17.0).variation("wght", 500.0));
    ui.add_space(6.0);
}

fn class_line(tr: &Tr, b: &BuildSide) -> String {
    let class =
        if b.ascendancy.is_empty() { tr.name(&b.class).to_owned() } else { format!("{}, {}", tr.name(&b.ascendancy), tr.name(&b.class)) };
    tr.f("app.level", &[("class", &class), ("level", &b.level.to_string())])
}

fn side_card(ui: &mut egui::Ui, tr: &Tr, b: &BuildSide, title: &str, color: Color32) {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(10).inner_margin(Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(tr.t(title)).color(color).variation("wght", 500.0));
        ui.label(RichText::new(class_line(tr, b)).size(13.0).color(DIM));
        ui.add_space(10.0);
        ui.label(RichText::new(tr.num(b.dps(), 0)).family(display()).size(44.0).variation("wght", 500.0));
        let skill = if b.skill.is_empty() { tr.t("side.no_skill") } else { tr.name(&b.skill) };
        ui.label(RichText::new(format!("{skill}{}", tr.t("side.dps"))).size(13.0).color(DIM));
        ui.add_space(8.0);
        for item in &b.items {
            ui.label(RichText::new(tr.name(&item.name)).size(13.0).color(rarity(&item.rarity).1));
        }
    });
}

/// Показатели двух билдов друг напротив друга. Большее значение яркое, полоска тянется к тому, у кого больше.
fn stats(ui: &mut egui::Ui, tr: &Tr, c: &Comparison) {
    const ROWS: &[(&str, &str, usize, &str)] = &[
        ("step.result", "CombinedDPS", 0, ""),
        ("stat.avg_hit", "AverageHit", 0, ""),
        ("stat.rate", "Speed", 2, ""),
        ("stat.crit", "CritChance", 1, "%"),
        ("stat.life", "Life", 0, ""),
        ("stat.es", "EnergyShield", 0, ""),
        ("stat.mana", "Mana", 0, ""),
        ("stat.spirit", "Spirit", 0, ""),
        ("stat.armour", "Armour", 0, ""),
        ("stat.evasion", "Evasion", 0, ""),
        ("res.fire", "FireResist", 0, "%"),
        ("res.cold", "ColdResist", 0, "%"),
        ("res.lightning", "LightningResist", 0, "%"),
        ("res.chaos", "ChaosResist", 0, "%"),
    ];
    for (label, key, decimals, unit) in ROWS {
        let (a, b) = if *key == "CombinedDPS" { (c.mine.dps(), c.other.dps()) } else { (c.mine.stat(key), c.other.stat(key)) };
        if a == 0.0 && b == 0.0 {
            continue;
        }
        let same = (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
        let (ca, cb) = if same {
            (DIM, DIM)
        } else if a > b {
            (INK, DIM)
        } else {
            (DIM, OTHER)
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 30.0), egui::Sense::hover());
        let p = ui.painter();
        let font = egui::FontId::proportional(15.0);
        let y = rect.top() + 10.0;
        p.text(egui::pos2(rect.left(), y), egui::Align2::LEFT_CENTER, format!("{}{unit}", tr.num(a, *decimals)), font.clone(), ca);
        p.text(egui::pos2(rect.center().x, y), egui::Align2::CENTER_CENTER, tr.t(label), egui::FontId::proportional(13.5), MID);
        p.text(egui::pos2(rect.right(), y), egui::Align2::RIGHT_CENTER, format!("{}{unit}", tr.num(b, *decimals)), font, cb);
        let track = Rect::from_min_size(egui::pos2(rect.left() + 70.0, rect.bottom() - 6.0), Vec2::new(160.0, 3.0));
        p.rect_filled(track, 1.5, TRACK);
        if !same {
            // Для процентов важна разница в пунктах, для остального относительная.
            let share = if *unit == "%" { (a - b).abs() / 100.0 } else { (a - b).abs() / a.abs().max(b.abs()) };
            let w = (share as f32).clamp(0.03, 1.0) * 80.0;
            let (x, color) = if a > b { (track.center().x - w, INK) } else { (track.center().x, OTHER) };
            p.rect_filled(Rect::from_min_size(egui::pos2(x, track.top()), Vec2::new(w, 3.0)), 1.5, color);
        }
    }
}

fn step_title(tr: &Tr, c: &Comparison, s: &PathStep) -> (String, String, Option<Color32>) {
    match s.part.as_str() {
        "tree" => {
            let sub = tr.f("cmp.part_tree_d", &[("take", &c.only_other.len().to_string()), ("drop", &c.only_mine.len().to_string())]);
            (tr.t("cmp.part_tree").into(), sub, None)
        }
        "skills" => (tr.t("cmp.part_skills").into(), tr.t("cmp.as_other").into(), None),
        "config" => (tr.t("cmp.part_config").into(), tr.t("cmp.as_other").into(), None),
        slot => match &s.item {
            Some(item) => (tr.name(&item.name).to_owned(), tr.t(slot_key(slot)).into(), Some(rarity(&item.rarity).1)),
            None => (tr.t("items.empty").into(), tr.t(slot_key(slot)).into(), None),
        },
    }
}

/// Строка пути: номер, что взять, что это даст, урон после шага и кнопка.
#[allow(clippy::too_many_arguments)]
fn path_row(
    ui: &mut egui::Ui,
    tr: &Tr,
    step: Option<(usize, &PathStep)>,
    title: String,
    sub: String,
    color: Option<Color32>,
    before: f64,
    after: f64,
    max: f64,
    busy: bool,
    wish: &mut Wish,
) {
    ui.separator();
    ui.horizontal(|ui| {
        ui.add_sized([22.0, 20.0], egui::Label::new(RichText::new(step.map_or(String::new(), |s| s.0.to_string())).color(DIM)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match step {
                Some((_, s)) => {
                    if ui.add_enabled(!busy, egui::Button::new(tr.t("cmp.take"))).clicked() {
                        wish.take = Some(s.part.clone());
                    }
                }
                None => {
                    ui.add_space(86.0);
                }
            }
            ui.add_sized(
                [70.0, 20.0],
                egui::Label::new(RichText::new(tr.num(after, 0)).size(17.0).variation("wght", 500.0)).halign(egui::Align::RIGHT),
            );
            // Полоска: светлая часть это урон до шага, цветная это прибавка, тёмная это потеря.
            let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 16.0), egui::Sense::hover());
            let track = Rect::from_center_size(rect.center(), Vec2::new(180.0, 5.0));
            ui.painter().rect_filled(track, 2.5, TRACK);
            let x = |v: f64| track.left() + 180.0 * (v / max).clamp(0.0, 1.0) as f32;
            let low = before.min(after);
            ui.painter().rect_filled(Rect::from_min_max(track.min, egui::pos2(x(low), track.bottom())), 2.5, INK);
            if (after - before).abs() > 1e-9 {
                let change = if after > before { OTHER } else { Color32::from_rgb(0x55, 0x53, 0x4f) };
                ui.painter().rect_filled(
                    Rect::from_min_max(egui::pos2(x(low), track.top()), egui::pos2(x(before.max(after)), track.bottom())),
                    2.5,
                    change,
                );
            }
            if let Some((_, s)) = step {
                let gains = changes(&s.changes, tr);
                let text = gains.iter().take(2).map(|g| g.0.as_str()).collect::<Vec<_>>().join(", ");
                let (text, gain_color) =
                    if text.is_empty() { (tr.t("cmp.no_change").to_owned(), DIM) } else { (text, if gains[0].1 { UP } else { WARN }) };
                ui.label(RichText::new(text).size(13.0).color(gain_color));
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).color(color.unwrap_or(INK)));
                if !sub.is_empty() {
                    ui.label(RichText::new(sub).size(13.0).color(DIM));
                }
            });
        });
    });
}

fn item_card(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, slot: &str, item: Option<&SideItem>) {
    Frame::new().fill(FIELD).corner_radius(8).inner_margin(Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            art.item(ui, item.map_or("", |i| i.base.as_str()), Vec2::new(46.0, 62.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(tr.t(slot_key(slot))).size(13.0).color(DIM));
                match item {
                    None => {
                        ui.label(RichText::new(tr.t("items.empty")).color(MID));
                    }
                    Some(item) => {
                        let (rarity_key, color) = rarity(&item.rarity);
                        ui.label(RichText::new(tr.name(&item.name)).color(color).variation("wght", 500.0));
                        ui.label(RichText::new(format!("{}, {}", tr.name(&item.base), tr.t(rarity_key))).size(13.0).color(DIM));
                        ui.add_space(4.0);
                        for line in &item.lines {
                            ui.label(RichText::new(tr.stat(line)).color(MID));
                        }
                    }
                }
            });
        });
    });
}

fn skills(ui: &mut egui::Ui, tr: &Tr, b: &BuildSide) {
    if b.groups.is_empty() {
        ui.label(RichText::new(tr.t("cmp.none")).color(DIM));
    }
    for group in &b.groups {
        let mut gems = group.gems.iter();
        if let Some(first) = gems.next() {
            let color = if group.main { INK } else { MID };
            ui.label(
                RichText::new(format!("{} {}", tr.name(&first.name), first.level))
                    .color(color)
                    .variation("wght", if group.main { 500.0 } else { 400.0 }),
            );
        }
        let rest = gems.map(|g| tr.name(&g.name)).collect::<Vec<_>>().join(", ");
        if !rest.is_empty() {
            ui.label(RichText::new(rest).size(13.0).color(DIM));
        }
        ui.add_space(4.0);
    }
}

fn names(ui: &mut egui::Ui, tr: &Tr, title: &str, list: &[String], color: Color32) {
    ui.label(RichText::new(format!("{}: {}", tr.t(title), list.len())).color(color));
    if list.is_empty() {
        ui.label(RichText::new(tr.t("cmp.none")).size(13.0).color(DIM));
    }
    for name in list {
        ui.label(RichText::new(tr.name(name)).color(MID));
    }
}
