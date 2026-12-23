//! Экран сравнения: свой билд слева, другой справа, показатели посередине, ниже путь к другому билду.

use eframe::egui::{self, Color32, Frame, Margin, Rect, RichText, Stroke, Vec2};
use exile_lens_engine::{BuildSide, Comparison, ItemDetail, PathStep, SideItem};

use crate::art::{unique_name, Art};
use crate::gains::changes;
use crate::i18n::Tr;
use crate::items_view::{card, rarity, slot_key};
use crate::ui::{display, DIM, FIELD, INK, LINE, MID, PANEL, UP, WARN};
use crate::widgets::hairline;

const TRACK: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x21);
/// Цвет другого билда во всём экране.
const OTHER: Color32 = WARN;

#[derive(Default)]
pub struct Wish {
    pub compare: Option<String>,
    pub take: Option<String>,
    /// Открыть вещи: слот своей слева и слот чужой справа.
    pub cards: Option<(Option<String>, Option<String>)>,
    /// Открыть дерево окном с наложением двух билдов.
    pub open_tree: bool,
    /// Открыть другой билд целиком, без сравнения.
    pub view: Option<String>,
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
    other_art: Option<egui::TextureHandle>,
    art_coming: bool,
    /// Какие слоты открыты слева и справа и карточки для них.
    open: (Option<String>, Option<String>),
    cards: (Option<ItemDetail>, Option<ItemDetail>),
    cards_asked: bool,
    /// К какому разделу прокрутить в этом кадре.
    jump: Option<usize>,
    /// Открыть дерево сразу после сравнения. Нужно для снимков окна.
    pub tree_now: bool,
}

impl CompareView {
    pub fn with_code(code: Option<String>) -> CompareView {
        CompareView { code, ..Default::default() }
    }

    /// Свой билд изменился: сравнение нужно пересчитать.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
        self.cards_asked = false;
    }

    pub fn set(&mut self, data: Comparison, art_coming: bool) {
        self.data = Some(data);
        self.fresh = true;
        self.art_coming = art_coming;
    }

    pub fn set_other_art(&mut self, ctx: &egui::Context, width: u32, height: u32, rgba: &[u8]) {
        let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba);
        self.other_art = Some(ctx.load_texture("other-class-art", image, egui::TextureOptions::LINEAR));
        self.art_coming = false;
    }

    pub fn set_cards(&mut self, left: Option<ItemDetail>, right: Option<ItemDetail>) {
        self.cards = (left, right);
    }

    /// Открывает слот с обеих сторон. Нужно для снимков окна.
    pub fn open_slot(&mut self, slot: String) {
        self.open = (Some(slot.clone()), Some(slot));
        self.cards_asked = false;
    }

    /// Узлы дерева другого билда: для наложения в окне дерева.
    pub fn other_nodes(&self) -> Option<std::collections::HashSet<u32>> {
        self.data.as_ref().map(|c| c.other.alloc.iter().copied().collect())
    }

    /// Сравнить не получилось: возвращаемся к вводу кода.
    pub fn failed(&mut self) {
        if self.data.is_none() {
            self.code = None;
        }
    }

    pub fn settled(&self) -> bool {
        let cards = (self.open.0.is_none() || self.cards.0.is_some()) && (self.open.1.is_none() || self.cards.1.is_some());
        self.code.is_none() || (self.asked && self.fresh && !self.art_coming && cards && !self.tree_now)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, my_art: Option<&egui::TextureHandle>, busy: bool) -> Wish {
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
        if self.fresh && !self.cards_asked && (self.open.0.is_some() || self.open.1.is_some()) {
            self.cards_asked = true;
            wish.cards = Some(self.open.clone());
        }
        if self.tree_now && self.fresh {
            self.tree_now = false;
            wish.open_tree = true;
        }

        // Закреплённая шапка: оба билда и переходы по разделам.
        let sections = ["cmp.nav_stats", "cmp.nav_path", "cmp.skills", "tab.items", "tab.tree"];
        ui.horizontal(|ui| {
            dot(ui, INK);
            ui.label(RichText::new(tr.t("cmp.mine")).variation("wght", 500.0));
            ui.label(RichText::new(tr.num(c.mine.dps(), 0)).family(display()).size(17.0));
            ui.add_space(24.0);
            for (i, key) in sections.iter().enumerate() {
                if ui.add(egui::Button::new(RichText::new(tr.t(key)).color(MID)).frame(false)).clicked() {
                    self.jump = Some(i);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                dot(ui, OTHER);
                ui.label(RichText::new(tr.t("cmp.other")).color(OTHER).variation("wght", 500.0));
                ui.label(RichText::new(tr.num(c.other.dps(), 0)).family(display()).size(17.0));
            });
        });
        ui.separator();
        ui.add_space(6.0);

        let differing: Vec<&str> =
            c.steps.iter().map(|s| s.part.as_str()).filter(|p| !matches!(*p, "tree" | "skills" | "config")).collect();
        let jump = self.jump.take();
        let landing = |ui: &mut egui::Ui, index: usize| {
            if jump == Some(index) {
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
        };
        let mut reset = false;
        let mut view = false;
        let mut clicked: Option<(bool, String)> = None;
        let mut close: Option<bool> = None;
        let open = self.open.clone();
        let cards = &self.cards;
        let other_art = self.other_art.as_ref();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width((ui.available_width() - 12.0).min(1000.0));
            landing(ui, 0);
            let width = ui.available_width();
            let side = ((width - 300.0) / 2.0 - 16.0).max(200.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let column = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(Vec2::new(side, 0.0), column, |ui| {
                    hero_card(ui, tr, my_art, &c.mine, "cmp.mine", INK);
                    if let Some(slot) = icons(ui, tr, art, &c.mine, &differing, open.0.as_deref(), INK) {
                        clicked = Some((true, slot));
                    }
                    ui.label(RichText::new(tr.t("cmp.click_hint")).size(13.0).color(DIM));
                });
                ui.allocate_ui_with_layout(Vec2::new(300.0, 0.0), column, |ui| stats(ui, tr, c));
                ui.allocate_ui_with_layout(Vec2::new(side, 0.0), column, |ui| {
                    hero_card(ui, tr, other_art, &c.other, "cmp.other", OTHER);
                    if let Some(slot) = icons(ui, tr, art, &c.other, &differing, open.1.as_deref(), OTHER) {
                        clicked = Some((false, slot));
                    }
                    if ui.add(egui::Button::new(RichText::new(tr.t("cmp.view")).size(13.0).color(MID)).frame(false)).clicked() && !busy {
                        view = true;
                    }
                    if ui.add(egui::Button::new(RichText::new(tr.t("cmp.change")).size(13.0).color(MID)).frame(false)).clicked() {
                        reset = true;
                    }
                });
            });
            // Открытые вещи стоят парой во всю ширину: своя слева, чужая справа.
            if open.0.is_some() || open.1.is_some() {
                ui.columns(2, |cols| {
                    if let Some(card) = cards.0.as_ref().filter(|_| open.0.is_some()) {
                        if opened(&mut cols[0], tr, art, card, "items.gives", "items.nothing", |_| {}) {
                            close = Some(true);
                        }
                    }
                    if let (Some(slot), Some(card)) = (&open.1, &cards.1) {
                        let differs = differing.contains(&slot.as_str());
                        let footer = |ui: &mut egui::Ui| {
                            if differs {
                                if ui.add_enabled(!busy, egui::Button::new(tr.t("cmp.take"))).clicked() {
                                    wish.take = Some(slot.clone());
                                }
                            } else {
                                ui.label(RichText::new(tr.t("cmp.same_item")).color(DIM));
                            }
                        };
                        if opened(&mut cols[1], tr, art, card, "items.trial_title", "items.same", footer) {
                            close = Some(false);
                        }
                    }
                });
            }

            ui.add_space(20.0);
            landing(ui, 1);
            ui.label(RichText::new(tr.t("cmp.path")).family(display()).size(22.0).variation("wght", 500.0));
            if c.steps.is_empty() {
                ui.label(RichText::new(tr.t("cmp.same")).color(DIM));
            } else {
                ui.label(RichText::new(tr.t("cmp.path_sub")).color(DIM));
                ui.add_space(8.0);
                let max = c.steps.iter().map(|s| s.dps).fold(c.mine.dps(), f64::max).max(1.0);
                crate::ui::card().inner_margin(Margin { left: 12, right: 14, top: 6, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    path_row(
                        ui,
                        tr,
                        None,
                        tr.t("cmp.now").to_owned(),
                        String::new(),
                        None,
                        c.mine.dps(),
                        c.mine.dps(),
                        max,
                        busy,
                        &mut wish,
                    );
                    let mut before = c.mine.dps();
                    for (i, s) in c.steps.iter().enumerate() {
                        let (title, sub, color) = step_title(tr, c, s);
                        hairline(ui);
                        path_row(ui, tr, Some((i + 1, s)), title, sub, color, before, s.dps, max, busy, &mut wish);
                        before = s.dps;
                    }
                    hairline(ui);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!busy, egui::Button::new(tr.t("cmp.take_all"))).clicked() {
                            wish.take = Some("all".into());
                        }
                        if !c.residual.is_empty() {
                            ui.label(RichText::new(tr.t("cmp.residual")).size(13.0).color(DIM));
                        }
                    });
                });
            }

            landing(ui, 2);
            section(ui, tr.t("cmp.skills"));
            ui.columns(2, |cols| {
                for (col, side) in [&c.mine, &c.other].into_iter().enumerate() {
                    crate::ui::card().show(&mut cols[col], |ui| {
                        ui.set_width(ui.available_width());
                        skills(ui, tr, side);
                    });
                }
            });

            landing(ui, 3);
            if !differing.is_empty() {
                section(ui, tr.t("cmp.items"));
                for slot in &differing {
                    ui.columns(2, |cols| {
                        item_card(&mut cols[0], tr, art, slot, c.mine.item(slot));
                        item_card(&mut cols[1], tr, art, slot, c.other.item(slot));
                    });
                    ui.add_space(8.0);
                }
            }

            landing(ui, 4);
            section(ui, tr.t("cmp.tree"));
            if ui.button(tr.t("cmp.open_tree")).clicked() {
                wish.open_tree = true;
            }
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                for (col, title, list, color) in [(0, "cmp.only_mine", &c.only_mine, INK), (1, "cmp.only_other", &c.only_other, OTHER)] {
                    crate::ui::card().show(&mut cols[col], |ui| {
                        ui.set_width(ui.available_width());
                        names(ui, tr, title, list, color);
                    });
                }
            });
            ui.add_space(20.0);
        });
        if view {
            wish.view = self.code.clone();
        }
        if reset {
            self.code = None;
            self.data = None;
            self.asked = false;
            self.open = (None, None);
            self.cards = (None, None);
        }
        // Нажатие на вещь открывает её на своей стороне. Если другая сторона пуста, там открывается тот же слот.
        if let Some((mine, slot)) = clicked {
            let (this, that) = if mine { (&mut self.open.0, &mut self.open.1) } else { (&mut self.open.1, &mut self.open.0) };
            if this.as_deref() == Some(slot.as_str()) {
                *this = None;
            } else {
                if that.is_none() {
                    *that = Some(slot.clone());
                }
                *this = Some(slot);
            }
            self.refresh_cards();
        }
        if let Some(mine) = close {
            if mine {
                self.open.0 = None;
            } else {
                self.open.1 = None;
            }
            self.refresh_cards();
        }
        wish
    }

    /// Открытые слоты изменились: убираем карточки закрытых и просим новые.
    fn refresh_cards(&mut self) {
        if self.open.0.as_deref() != self.cards.0.as_ref().map(|c| c.slot.as_str()) {
            self.cards.0 = None;
        }
        if self.open.1.as_deref() != self.cards.1.as_ref().map(|c| c.slot.as_str()) {
            self.cards.1 = None;
        }
        self.cards_asked = false;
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

fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

/// Плашка билда: картина класса, чей это билд, класс и урон.
fn hero_card(ui: &mut egui::Ui, tr: &Tr, art: Option<&egui::TextureHandle>, b: &BuildSide, title: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 190.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10.0, PANEL);
    if let Some(art) = art {
        let part = (rect.height() / rect.width()).min(1.0);
        let top = (0.36 - part / 2.0).clamp(0.0, 1.0 - part);
        egui::Image::new(art)
            .uv(Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(1.0, top + part)))
            .corner_radius(10)
            .paint_at(ui, rect);
        // Слева затемнение под текст.
        let mut shade = egui::Mesh::default();
        let dark = Color32::from_rgba_unmultiplied(10, 10, 10, 240);
        let clear = Color32::from_rgba_unmultiplied(10, 10, 10, 0);
        for (x, c) in [(rect.left(), dark), (rect.left() + rect.width() * 0.75, clear)] {
            shade.colored_vertex(egui::pos2(x, rect.top()), c);
            shade.colored_vertex(egui::pos2(x, rect.bottom()), c);
        }
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(1, 2, 3);
        ui.painter().add(shade);
    }
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let at = |dy: f32| egui::pos2(rect.left() + 18.0, rect.top() + dy);
    let p = ui.painter();
    p.text(at(16.0), egui::Align2::LEFT_TOP, tr.t(title), egui::FontId::proportional(15.0), color);
    p.text(at(38.0), egui::Align2::LEFT_TOP, class_line(tr, b), egui::FontId::proportional(13.0), MID);
    p.text(at(104.0), egui::Align2::LEFT_TOP, tr.num(b.dps(), 0), egui::FontId::new(44.0, display()), INK);
    let skill = if b.skill.is_empty() { tr.t("side.no_skill") } else { tr.name(&b.skill) };
    p.text(at(158.0), egui::Align2::LEFT_TOP, format!("{skill}{}", tr.t("side.dps")), egui::FontId::proportional(13.0), MID);
}

/// Вещи билда значками. Возвращает слот, на который нажали.
fn icons(
    ui: &mut egui::Ui,
    tr: &Tr,
    art: &mut Art,
    b: &BuildSide,
    differing: &[&str],
    open: Option<&str>,
    color: Color32,
) -> Option<String> {
    let mut slots: Vec<&str> =
        vec!["Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt"];
    // Самоцветы этого билда и гнёзда, в которых билды расходятся.
    let mut jewels: Vec<&str> =
        b.items.iter().map(|i| i.slot.as_str()).chain(differing.iter().copied()).filter(|s| s.starts_with("Jewel ")).collect();
    jewels.sort_unstable();
    jewels.dedup();
    slots.extend(jewels);
    let mut clicked = None;
    ui.add_space(8.0);
    let cell = ((ui.available_width() - 4.0 * 6.0) / 5.0).floor();
    for row in slots.chunks(5) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for slot in row {
                let item = b.item(slot);
                let selected = open == Some(*slot);
                let stroke = if selected {
                    Stroke::new(1.5, color)
                } else if differing.contains(slot) {
                    Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4a, 0x4e))
                } else {
                    Stroke::NONE
                };
                let inner = Frame::new().fill(FIELD).stroke(stroke).corner_radius(8).inner_margin(Margin::same(5)).show(ui, |ui| {
                    let (unique, base) = item.map_or(("", ""), |i| (unique_name(&i.rarity, &i.name), i.base.as_str()));
                    art.item(ui, unique, base, Vec2::new(cell - 10.0, 52.0));
                });
                let name = item.map_or_else(|| tr.t("items.empty").to_owned(), |i| tr.name(&i.name).to_owned());
                let response = inner.response.interact(egui::Sense::click()).on_hover_text(format!("{}: {name}", tr.t(slot_key(slot))));
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() && item.is_some() {
                    clicked = Some((*slot).to_owned());
                }
            }
        });
        ui.add_space(6.0);
    }
    clicked
}

/// Открытая вещь: карточка с вкладом каждой строки, под ней то, что нужно этой стороне. Возвращает, нажали ли «закрыть».
fn opened(
    ui: &mut egui::Ui,
    tr: &Tr,
    art: &mut Art,
    d: &ItemDetail,
    title: &str,
    nothing: &str,
    footer: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut close = false;
    ui.add_space(8.0);
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(10).inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if d.empty {
            ui.label(RichText::new(tr.t("items.empty")).color(DIM));
        } else {
            card(ui, tr, art, d, title, nothing);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            footer(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new(tr.t("import.close")).color(MID)).frame(false)).clicked() {
                    close = true;
                }
            });
        });
    });
    close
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
    ui.add_space(5.0);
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
    ui.add_space(5.0);
}

fn item_card(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, slot: &str, item: Option<&SideItem>) {
    Frame::new().fill(FIELD).corner_radius(8).inner_margin(Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (unique, base) = item.map_or(("", ""), |i| (unique_name(&i.rarity, &i.name), i.base.as_str()));
            art.item(ui, unique, base, Vec2::new(46.0, 62.0));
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
