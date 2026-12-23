//! Обзор билда: картина класса, что держит урон и что его поднимет, снаряжение и умения.

use eframe::egui::{self, Color32, Frame, Margin, Rect, RichText, Stroke, Vec2};
use exile_lens_engine::{DamageBreakdown, Overview, SlotInfo, StatChange, Suggestions};

use crate::art::{unique_name, Art};
use crate::gains::changes;
use crate::i18n::Tr;
use crate::items_view::{rarity, slot_key};
use crate::ui::{caps, card, display, BG, DIM, EDGE, FIELD, INK, LINE, MID, SURFACE, UP, WARN};

const TILE: Color32 = Color32::from_rgb(0x12, 0x12, 0x14);
const TRACK: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x21);
const BAR: Color32 = Color32::from_rgb(0xd9, 0xd6, 0xcf);

/// Всё, что обзор получает от движка за один раз.
pub struct OverviewData {
    pub overview: Overview,
    pub damage: DamageBreakdown,
    pub slots: Vec<SlotInfo>,
}

/// Куда пользователь хочет перейти из обзора.
pub enum Go {
    Slot(String),
    MainSkill(u32),
    /// Надеть предложенную вещь: слот и её текст.
    Equip(String, String),
    /// Взять предложенный узел дерева.
    Node(u32),
    /// Открыть окно персонажа: уровень и восхождение.
    Character,
}

#[derive(Default)]
pub struct Wish {
    pub go: Option<Go>,
}

#[derive(Default)]
pub struct OverviewView {
    data: Option<OverviewData>,
    art: Option<egui::TextureHandle>,
    asked: bool,
    fresh: bool,
    /// Картина класса уже в пути от движка.
    art_coming: bool,
    suggestions: Option<Suggestions>,
    suggest_asked: bool,
}

/// Цвет вида урона, один и тот же во всей программе.
pub fn element_color(kind: &str) -> Color32 {
    match kind {
        "Lightning" => Color32::from_rgb(0xee, 0xdb, 0x8c),
        "Cold" => Color32::from_rgb(0x8f, 0xc3, 0xf0),
        "Fire" => Color32::from_rgb(0xf0, 0xa0, 0x80),
        "Chaos" => Color32::from_rgb(0xd3, 0xa0, 0xdd),
        _ => Color32::from_rgb(0xc9, 0xc4, 0xba),
    }
}

pub fn element_key(kind: &str) -> &'static str {
    match kind {
        "Lightning" => "res.lightning",
        "Cold" => "res.cold",
        "Fire" => "res.fire",
        "Chaos" => "res.chaos",
        _ => "elem.physical",
    }
}

/// На сколько процентов изменился урон в секунду.
fn dps_change(list: &[StatChange]) -> f64 {
    list.iter().find(|c| c.key == "CombinedDPS").map_or(0.0, |c| (c.after / c.before.max(1e-9) - 1.0) * 100.0)
}

impl OverviewView {
    /// Билд изменился: обзор нужно посчитать заново.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
        self.suggest_asked = false;
        self.suggestions = None;
    }

    pub fn reset(&mut self) {
        self.data = None;
        self.invalidate();
    }

    pub fn set(&mut self, data: OverviewData, art_coming: bool) {
        self.data = Some(data);
        self.fresh = true;
        self.art_coming = art_coming;
    }

    pub fn set_art(&mut self, ctx: &egui::Context, width: u32, height: u32, rgba: &[u8]) {
        let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba);
        self.art = Some(ctx.load_texture("class-art", image, egui::TextureOptions::LINEAR));
        self.art_coming = false;
    }

    /// Картина класса своего билда: её же показывает сравнение.
    pub fn art(&self) -> Option<&egui::TextureHandle> {
        self.art.as_ref()
    }

    pub fn set_suggestions(&mut self, s: Suggestions) {
        self.suggestions = Some(s);
    }

    /// Нужно ли попросить движок подобрать замены. Подбор идёт после обзора, чтобы числа появились сразу.
    pub fn wants_suggestions(&mut self) -> bool {
        let ask = self.fresh && !self.suggest_asked;
        if ask {
            self.suggest_asked = true;
        }
        ask
    }

    pub fn data(&self) -> Option<&OverviewData> {
        self.data.as_ref()
    }

    pub fn settled(&self) -> bool {
        self.asked && self.fresh && !self.art_coming && self.suggestions.is_some()
    }

    /// Нужно ли запросить обзор у движка. Левая колонка показывает его данные на всех вкладках.
    pub fn wants_load(&mut self) -> bool {
        let ask = !self.asked;
        self.asked = true;
        ask
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, name: &str, class_line: &str, busy: bool) -> Wish {
        let mut wish = Wish::default();
        let Some(data) = &self.data else {
            ui.label(RichText::new(tr.t("ov.loading")).color(DIM));
            return wish;
        };
        egui::Panel::right("overview-gear")
            .exact_size(440.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 22, right: 0, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("ov-gear").show(ui, |ui| {
                    gear(ui, tr, art, &data.slots, &mut wish);
                    ui.add_space(14.0);
                    card().inner_margin(Margin::same(8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        skills(ui, tr, art, &data.overview, busy, &mut wish);
                    });
                    ui.add_space(16.0);
                });
            });
        egui::ScrollArea::vertical().id_salt("ov-main").auto_shrink([false, false]).show(ui, |ui| {
            if hero(ui, tr, self.art.as_ref(), name, class_line) {
                wish.go = Some(Go::Character);
            }
            ui.add_space(18.0);
            ui.columns(2, |cols| {
                // Каждый список в своей карточке одинаковой высоты.
                let mut drops: Vec<(String, f64)> = Vec::new();
                let tree = dps_change(&data.overview.tree);
                if data.overview.tree_points > 0 {
                    drops.push((tr.t("ov.tree").to_owned(), tree));
                }
                for item in data.slots.iter().filter_map(|s| s.item.as_ref()) {
                    drops.push((tr.name(&item.name).to_owned(), dps_change(&item.changes)));
                }
                // Вклад показан как потеря: сколько урона пропадёт, если это убрать.
                let mut drops: Vec<(String, f64)> =
                    drops.into_iter().map(|(l, gain)| (l, gain / (100.0 + gain) * 100.0)).filter(|d| d.1 > 0.5).collect();
                drops.sort_by(|a, b| b.1.total_cmp(&a.1));
                card().show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(292.0);
                    bars(ui, tr, tr.t("ov.drops"), &drops, "−", MID);
                });

                let mut raises: Vec<(String, f64)> = data
                    .overview
                    .boosts
                    .iter()
                    .map(|b| (tr.t(&format!("boost.{}", b.kind)).to_owned(), dps_change(&b.changes)))
                    .filter(|r| r.1 > 0.05)
                    .collect();
                raises.sort_by(|a, b| b.1.total_cmp(&a.1));
                card().show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(292.0);
                    bars(ui, tr, tr.t("ov.raises"), &raises, "+", UP);
                });
            });
            ui.add_space(12.0);
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                suggest(ui, tr, art, self.suggestions.as_ref(), tr.name(&data.damage.skill), busy, &mut wish);
            });
            ui.add_space(20.0);
        });
        wish
    }
}

/// Картина класса с названием билда поверх. Без картины остаётся тёмная плашка.
fn hero(ui: &mut egui::Ui, tr: &Tr, art: Option<&egui::TextureHandle>, name: &str, class_line: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 240.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10.0, TILE);
    if let Some(art) = art {
        // Картина квадратная: берём полосу по ширине плашки вокруг лица персонажа.
        let part = (rect.height() / rect.width()).min(1.0);
        let top = (0.36 - part / 2.0).clamp(0.0, 1.0 - part);
        let uv = Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(1.0, top + part));
        egui::Image::new(art).uv(uv).corner_radius(10).paint_at(ui, rect);
        // Слева затемнение, чтобы текст читался.
        let mut shade = egui::Mesh::default();
        let dark = Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), 235);
        let clear = Color32::from_rgba_unmultiplied(BG.r(), BG.g(), BG.b(), 0);
        let mid = rect.left() + rect.width() * 0.62;
        for (x, color) in [(rect.left(), dark), (mid, clear)] {
            shade.colored_vertex(egui::pos2(x, rect.top()), color);
            shade.colored_vertex(egui::pos2(x, rect.bottom()), color);
        }
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(1, 2, 3);
        ui.painter().add(shade);
    }
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let text = egui::pos2(rect.left() + 22.0, rect.bottom() - 54.0);
    ui.painter().text(text, egui::Align2::LEFT_TOP, name, egui::FontId::new(24.0, display()), INK);
    let line = ui.painter().text(text + Vec2::new(0.0, 30.0), egui::Align2::LEFT_TOP, class_line, egui::FontId::proportional(13.5), MID);
    // Рядом с классом и уровнем кнопка, которая их меняет.
    let at = Rect::from_min_size(egui::pos2(line.right() + 10.0, line.top() - 5.0), Vec2::new(120.0, 26.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child
        .add(egui::Button::new(RichText::new(tr.t("char.change")).size(13.0).color(INK)).frame(false))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Список с полосками: название, процент и доля от самого большого.
fn bars(ui: &mut egui::Ui, tr: &Tr, title: &str, rows: &[(String, f64)], sign: &str, color: Color32) {
    caps(ui, title);
    ui.add_space(6.0);
    if rows.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr.t("ov.empty_list")).size(13.0).color(DIM)).wrap());
    }
    let max = rows.iter().map(|r| r.1).fold(1e-9, f64::max);
    for (label, value) in rows.iter().take(6) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{sign}{}%", tr.num(*value, 1))).color(color));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(label).color(INK)).truncate());
                });
            });
        });
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
        let track = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 3.0));
        ui.painter().rect_filled(track, 1.5, TRACK);
        ui.painter().rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * (*value / max) as f32, 3.0)), 1.5, BAR);
        ui.add_space(4.0);
    }
}

/// Снаряжение сеткой, как на кукле персонажа. Нажатие ведёт к вещи.
fn gear(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, slots: &[SlotInfo], wish: &mut Wish) {
    // Снаряжение стоит так же, как на персонаже в игре: оружие по бокам, доспех посередине.
    // У каждого слота своя высота: оружие высокое, кольца и пояс низкие.
    const LAYOUT: [&[(&str, f32)]; 3] = [
        &[("Weapon 1", 214.0), ("Gloves", 122.0), ("Ring 1", 98.0)],
        &[("Helmet", 106.0), ("Amulet", 98.0), ("Body Armour", 128.0), ("Belt", 94.0)],
        &[("Weapon 2", 214.0), ("Boots", 122.0), ("Ring 2", 98.0)],
    ];
    const GAP: f32 = 8.0;
    caps(ui, tr.t("ov.gear"));
    ui.add_space(2.0);
    let width = ui.available_width();
    let column = ((width - GAP * 2.0) / 3.0).floor();
    let height = LAYOUT.iter().map(|c| c.iter().map(|s| s.1).sum::<f32>() + GAP * (c.len() - 1) as f32).fold(0.0, f32::max);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    for (i, names) in LAYOUT.iter().enumerate() {
        let mut y = area.top();
        for (name, tall) in names.iter() {
            let rect = Rect::from_min_size(egui::pos2(area.left() + i as f32 * (column + GAP), y), Vec2::new(column, *tall));
            y += tall + GAP;
            if let Some(slot) = slots.iter().find(|s| s.slot == *name) {
                slot_card(ui, tr, art, slot, rect, wish);
            }
        }
    }
    // Самоцветы стоят под снаряжением: по одному на каждое взятое гнездо дерева.
    let jewels: Vec<&SlotInfo> = slots.iter().filter(|s| s.socket.is_some()).collect();
    if !jewels.is_empty() {
        ui.add_space(12.0);
        caps(ui, tr.t("ov.jewels"));
        ui.add_space(2.0);
        for row in jewels.chunks(3) {
            let (area, _) = ui.allocate_exact_size(Vec2::new(width, 98.0), egui::Sense::hover());
            for (i, slot) in row.iter().enumerate() {
                let rect = Rect::from_min_size(egui::pos2(area.left() + i as f32 * (column + GAP), area.top()), Vec2::new(column, 98.0));
                slot_card(ui, tr, art, slot, rect, wish);
            }
            ui.add_space(GAP - 6.0);
        }
    }
}

/// Обрезает строку многоточием, чтобы она поместилась в заданную ширину.
fn fit(painter: &egui::Painter, text: &str, font: egui::FontId, room: f32) -> String {
    let wide = |t: &str| painter.layout_no_wrap(t.to_owned(), font.clone(), INK).size().x;
    if wide(text) <= room {
        return text.to_owned();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while cut.pop().is_some() {
        let shorter: String = cut.iter().collect::<String>().trim_end().to_owned() + "…";
        if wide(&shorter) <= room {
            return shorter;
        }
    }
    String::new()
}

/// Плитка слота: картинка вещи во всю плитку, под ней название цветом редкости и главный вклад.
/// Кромка плитки тоже цвета редкости. Нажатие открывает вещь.
fn slot_card(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, slot: &SlotInfo, rect: Rect, wish: &mut Wish) {
    let response = ui.interact(rect, egui::Id::unique(("gear", slot.slot.as_str())), egui::Sense::click());
    let hovered = response.hovered();
    let tint = slot.item.as_ref().map(|i| rarity(&i.rarity).1);
    let edge = match tint {
        Some(color) => color.gamma_multiply(if hovered { 0.9 } else { 0.38 }),
        None if hovered => LINE,
        None => EDGE,
    };
    ui.painter().rect_filled(rect, 10.0, if hovered { TILE } else { SURFACE });
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let painter = ui.painter_at(rect.shrink(4.0));
    match &slot.item {
        Some(item) => {
            let text = 36.0;
            let picture = Rect::from_min_max(rect.min + Vec2::new(8.0, 8.0), egui::pos2(rect.right() - 8.0, rect.bottom() - text - 2.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(picture).layout(egui::Layout::top_down(egui::Align::Center)));
            art.item(&mut child, unique_name(&item.rarity, &item.name), &item.base, picture.size());
            let name = egui::pos2(rect.center().x, rect.bottom() - text + 8.0);
            let room = rect.width() - 14.0;
            let title = fit(&painter, tr.name(&item.name), egui::FontId::proportional(13.5), room);
            painter.text(name, egui::Align2::CENTER_CENTER, title, egui::FontId::proportional(13.5), tint.unwrap_or(INK));
            let gain = changes(&item.changes, tr).into_iter().next().map_or(String::new(), |g| g.0);
            let gain = fit(&painter, &gain, egui::FontId::proportional(12.0), room);
            painter.text(name + Vec2::new(0.0, 16.0), egui::Align2::CENTER_CENTER, gain, egui::FontId::proportional(12.0), UP);
        }
        None => {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, tr.t(slot_key(&slot.slot)), egui::FontId::proportional(13.0), DIM);
        }
    }
    let hint = match &slot.item {
        Some(item) => format!("{}: {}", tr.t(slot_key(&slot.slot)), tr.name(&item.name)),
        None => tr.t(slot_key(&slot.slot)).to_owned(),
    };
    if response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        wish.go = Some(Go::Slot(slot.slot.clone()));
    }
}

/// Таблица умений. Нажатие делает умение основным.
fn skills(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, o: &Overview, busy: bool, wish: &mut Wish) {
    const WIDTHS: [f32; 4] = [64.0, 48.0, 52.0, 56.0];
    let header = ["ov.dps", "ov.crit", "ov.rate", "ov.hit"];
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(10.0);
            for (key, w) in header.iter().zip(WIDTHS) {
                ui.add_sized([w, 16.0], egui::Label::new(RichText::new(tr.t(key)).size(13.0).color(DIM)).halign(egui::Align::RIGHT));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(50.0);
                ui.label(RichText::new(tr.t("ov.skills")).size(13.0).color(DIM));
            });
        });
    });
    if o.skills.is_empty() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add(egui::Label::new(RichText::new(tr.t("ov.no_skills")).size(13.0).color(DIM)).wrap());
        });
        ui.add_space(4.0);
    }
    for s in &o.skills {
        let inner = Frame::new()
            .fill(if s.main { FIELD } else { Color32::TRANSPARENT })
            .corner_radius(8)
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let cells = [tr.num(s.dps, 0), format!("{}%", tr.num(s.crit, 1)), tr.num(s.speed, 2), tr.num(s.hit, 0)];
                        for (i, (text, w)) in cells.into_iter().zip(WIDTHS).enumerate() {
                            let text = if i == 0 { RichText::new(text).variation("wght", 500.0) } else { RichText::new(text).color(MID) };
                            ui.add_sized([w, 18.0], egui::Label::new(text).halign(egui::Align::RIGHT));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            art.gem(ui, &s.name, 32.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let name = RichText::new(tr.name(&s.name)).variation("wght", if s.main { 500.0 } else { 400.0 });
                                ui.add(egui::Label::new(name).truncate());
                                if !s.supports.is_empty() {
                                    let list = s.supports.iter().map(|g| tr.name(g)).collect::<Vec<_>>().join(", ");
                                    ui.add(egui::Label::new(RichText::new(list).size(13.0).color(DIM)).truncate());
                                }
                            });
                        });
                    });
                });
            });
        let response = inner.response.interact(egui::Sense::click());
        if !s.main && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if !s.main && !busy && response.clicked() {
            wish.go = Some(Go::MainSkill(s.index));
        }
    }
}

/// Одна строка предложения: картинка, название, прирост и кнопка. Возвращает, нажата ли кнопка.
#[allow(clippy::too_many_arguments)]
fn suggest_row(
    ui: &mut egui::Ui,
    tr: &Tr,
    art: &mut Art,
    base: Option<(&str, &str)>,
    title: RichText,
    sub: &str,
    list: &[StatChange],
    button: &str,
    busy: bool,
) -> bool {
    let mut clicked = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        match base {
            Some((unique, base)) => art.item(ui, unique, base, Vec2::new(36.0, 44.0)),
            None => {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 44.0), egui::Sense::hover());
                ui.painter().circle_stroke(rect.center(), 10.0, Stroke::new(1.5, MID));
                ui.painter().circle_filled(rect.center(), 3.5, MID);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.add_enabled(!busy, egui::Button::new(button)).clicked();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(title.size(15.0));
                    ui.add(egui::Label::new(RichText::new(sub).size(13.0).color(DIM)).truncate());
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let gains = changes(list, tr);
                    if let Some((text, good)) = gains.first() {
                        ui.label(RichText::new(text).size(13.0).color(if *good { UP } else { WARN }));
                    }
                    // Цена замены видна сразу: первая же потеря стоит рядом с приростом.
                    if let Some((text, _)) = gains.iter().skip(1).find(|g| !g.1) {
                        ui.add(egui::Label::new(RichText::new(text).size(13.0).color(WARN)).truncate());
                    }
                });
            });
        });
    });
    ui.add_space(6.0);
    let line = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
    ui.painter().rect_filled(line, 0.0, LINE);
    clicked
}

/// Что усилит умение: уникальные вещи и узлы дерева с кнопкой, которая сразу применяет замену.
fn suggest(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, found: Option<&Suggestions>, skill: &str, busy: bool, wish: &mut Wish) {
    // У билда без камней умение безымянное: заголовок обходится без названия.
    let title = if skill.is_empty() { tr.t("ov.suggest_plain").to_owned() } else { tr.f("ov.suggest", &[("skill", skill)]) };
    ui.label(RichText::new(title).size(17.0).color(INK).variation("wght", 500.0));
    ui.add_space(4.0);
    let Some(found) = found else {
        ui.label(RichText::new(tr.t("ov.suggest_wait")).color(DIM));
        return;
    };
    if found.items.is_empty() && found.nodes.is_empty() {
        ui.label(RichText::new(tr.t("ov.suggest_none")).color(DIM));
        return;
    }
    if !found.items.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new(tr.t("ov.suggest_items")).size(13.0).color(DIM));
        for item in found.items.iter().take(5) {
            let title = RichText::new(tr.name(&item.name)).color(rarity(&item.rarity).1).variation("wght", 500.0);
            let slot = tr.t(slot_key(&item.slot));
            let sub = match &item.replaces {
                Some(name) => format!("{slot}, {}", tr.f("ov.instead", &[("name", tr.name(name))])),
                None => slot.to_owned(),
            };
            if suggest_row(
                ui,
                tr,
                art,
                Some((unique_name(&item.rarity, &item.name), &item.base)),
                title,
                &sub,
                &item.changes,
                tr.t("items.equip"),
                busy,
            ) {
                wish.go = Some(Go::Equip(item.slot.clone(), item.raw.clone()));
            }
        }
    }
    if !found.nodes.is_empty() {
        ui.add_space(16.0);
        ui.label(RichText::new(tr.t("ov.suggest_nodes")).size(13.0).color(DIM));
        for node in found.nodes.iter().take(4) {
            let title = RichText::new(tr.node(node.id, &node.name)).color(INK).variation("wght", 500.0);
            let sub = tr.points(node.points as usize);
            if suggest_row(ui, tr, art, None, title, &sub, &node.changes, tr.t("cmp.take"), busy) {
                wish.go = Some(Go::Node(node.id));
            }
        }
    }
    ui.add_space(10.0);
    ui.label(RichText::new(tr.t("ov.suggest_note")).size(13.0).color(DIM));
}
