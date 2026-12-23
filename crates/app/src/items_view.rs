//! Экран вещей: слоты, карточка с вкладом каждой строки и примерка вещи из текста.

use eframe::egui::{self, Color32, Frame, Margin, RichText};
use exile_lens_engine::{ItemDetail, SlotInfo, StatChange};

use crate::art::{unique_name, Art};
use crate::craft_view::{self, CraftPanel};
use crate::gains::{changes, totals};
use crate::i18n::Tr;
use crate::ui::{caps, display, DIM, FIELD, INK, MID, UP, WARN};
use crate::widgets::{card_title, glow, hairline, segmented, CHOSEN, HOVER};

/// Что экран просит у движка после кадра.
#[derive(Default)]
pub struct Wish {
    pub slots: bool,
    pub detail: Option<String>,
    pub try_item: Option<(String, String)>,
    pub equip: Option<(String, String)>,
    pub craft: craft_view::Wish,
}

pub struct ItemsView {
    slots: Option<Vec<SlotInfo>>,
    slots_asked: bool,
    pub selected: String,
    detail: Option<ItemDetail>,
    detail_asked: bool,
    pub try_text: String,
    trial: Option<ItemDetail>,
    /// Текст, для которого посчитана примерка: надеть можно только его.
    trial_text: String,
    trial_asked: bool,
    /// Посчитать примерку сразу, без нажатия кнопки. Нужно для снимков окна.
    pub try_now: bool,
    /// Примерка только что посчитана: прокрутить к ней.
    show_trial: bool,
    /// Вместо надетой вещи показана сборка своей.
    pub craft_mode: bool,
    pub craft: CraftPanel,
}

impl Default for ItemsView {
    fn default() -> Self {
        ItemsView {
            slots: None,
            slots_asked: false,
            selected: "Weapon 1".into(),
            detail: None,
            detail_asked: false,
            try_text: String::new(),
            trial: None,
            trial_text: String::new(),
            trial_asked: false,
            try_now: false,
            show_trial: false,
            craft_mode: false,
            craft: CraftPanel::default(),
        }
    }
}

pub fn slot_key(slot: &str) -> &'static str {
    match slot {
        "Weapon 1" => "slot.weapon1",
        "Weapon 2" => "slot.weapon2",
        "Helmet" => "slot.helmet",
        "Body Armour" => "slot.body",
        "Gloves" => "slot.gloves",
        "Boots" => "slot.boots",
        "Amulet" => "slot.amulet",
        "Ring 1" => "slot.ring1",
        "Ring 2" => "slot.ring2",
        "Weapon 1 Swap" => "slot.weapon1s",
        "Weapon 2 Swap" => "slot.weapon2s",
        "Flask 1" => "slot.flask1",
        "Flask 2" => "slot.flask2",
        _ if slot.starts_with("Charm ") => "slot.charm",
        // Гнездо самоцвета в дереве: слот называется «Jewel» и номер узла.
        _ if slot.starts_with("Jewel ") => "slot.jewel",
        _ => "slot.belt",
    }
}

pub fn rarity(code: &str) -> (&'static str, Color32) {
    match code {
        "UNIQUE" | "RELIC" => ("rarity.unique", Color32::from_rgb(0xd9, 0x9a, 0x62)),
        "RARE" => ("rarity.rare", Color32::from_rgb(0xe3, 0xd5, 0x8a)),
        "MAGIC" => ("rarity.magic", Color32::from_rgb(0x9a, 0xa8, 0xf5)),
        _ => ("rarity.normal", Color32::from_rgb(0xc8, 0xc8, 0xc8)),
    }
}

impl ItemsView {
    /// Билд изменился: всё посчитанное устарело.
    pub fn invalidate(&mut self) {
        self.slots_asked = false;
        self.detail_asked = false;
        self.trial = None;
        self.trial_asked = false;
        self.craft.invalidate();
    }

    /// Загружен другой билд: старые вещи показывать нельзя.
    pub fn reset(&mut self) {
        self.slots = None;
        self.detail = None;
        self.invalidate();
    }

    pub fn set_slots(&mut self, slots: Vec<SlotInfo>) {
        self.slots = Some(slots);
    }

    pub fn set_detail(&mut self, detail: ItemDetail) {
        if detail.slot == self.selected {
            self.detail = Some(detail);
        }
    }

    pub fn set_trial(&mut self, detail: ItemDetail) {
        if detail.slot == self.selected {
            self.trial = Some(detail);
            self.show_trial = true;
        }
    }

    /// Открывает слот: так на вещь переходят из обзора.
    pub fn select(&mut self, slot: String) {
        if slot != self.selected {
            self.selected = slot;
            self.detail = None;
            self.detail_asked = false;
            self.trial = None;
            self.trial_asked = false;
        }
        self.craft_mode = false;
    }

    /// Всё, что должно быть на экране, уже посчитано.
    pub fn settled(&self) -> bool {
        if self.craft_mode {
            return self.slots.is_some() && self.craft.settled();
        }
        self.slots.is_some() && self.detail.is_some() && (!self.trial_asked || self.trial.is_some()) && !self.try_now && !self.show_trial
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, busy: bool) -> Wish {
        let mut wish = Wish::default();
        if !self.slots_asked {
            self.slots_asked = true;
            wish.slots = true;
        }
        if !self.detail_asked {
            self.detail_asked = true;
            wish.detail = Some(self.selected.clone());
        }
        if self.try_now && !self.try_text.trim().is_empty() {
            self.try_now = false;
            self.ask_trial(&mut wish);
        }

        let mut pick = None;
        egui::Panel::left("item-slots")
            .exact_size(330.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 0, right: 18, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                crate::ui::card().inner_margin(Margin::same(6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("slots").show(ui, |ui| match &self.slots {
                        None => {
                            ui.label(RichText::new(tr.t("items.loading")).color(DIM));
                        }
                        Some(slots) => {
                            for s in slots {
                                if slot_row(ui, tr, art, s, s.slot == self.selected) {
                                    pick = Some(s.slot.clone());
                                }
                            }
                        }
                    });
                });
            });
        if let Some(slot) = pick.filter(|s| *s != self.selected) {
            self.selected = slot.clone();
            self.detail = None;
            self.trial = None;
            self.trial_asked = false;
            wish.detail = Some(slot);
        }

        egui::ScrollArea::vertical().id_salt("card").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(680.0));
            segmented(ui, "item-mode", &mut self.craft_mode, &[(false, tr.t("items.mode_worn")), (true, tr.t("items.mode_craft"))]);
            ui.add_space(8.0);
            if self.craft_mode {
                crate::ui::card().inner_margin(Margin::same(18)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    wish.craft = self.craft.ui(ui, tr, art, &self.selected, busy);
                });
                ui.add_space(20.0);
                return;
            }
            // Карточка вещи слегка подсвечена сверху цветом её редкости.
            let tint = self.detail.as_ref().filter(|d| !d.empty).map(|d| rarity(&d.rarity).1);
            crate::ui::card().inner_margin(Margin::same(18)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(color) = tint {
                    let outer = ui.max_rect().expand(17.0);
                    let top = egui::Rect::from_min_size(outer.min, egui::vec2(outer.width(), 150.0));
                    glow(ui.painter(), top, 11.0, color.gamma_multiply(0.13), Color32::TRANSPARENT);
                }
                match &self.detail {
                    None => {
                        ui.label(RichText::new(tr.t("items.loading")).color(DIM));
                    }
                    Some(d) if d.empty => {
                        ui.label(RichText::new(tr.t(slot_key(&d.slot))).size(13.0).color(DIM));
                        ui.label(RichText::new(tr.t("items.empty")).family(display()).size(22.0).variation("wght", 500.0));
                    }
                    Some(d) => card(ui, tr, art, d, "items.gives", "items.nothing"),
                }
            });
            ui.add_space(12.0);
            self.try_box(ui, tr, art, &mut wish);
        });
        wish
    }

    fn ask_trial(&mut self, wish: &mut Wish) {
        self.trial = None;
        self.trial_asked = true;
        self.trial_text = self.try_text.clone();
        wish.try_item = Some((self.selected.clone(), self.try_text.clone()));
    }

    fn try_box(&mut self, ui: &mut egui::Ui, tr: &Tr, art: &mut Art, wish: &mut Wish) {
        crate::ui::card().inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            card_title(ui, tr.t("items.try_title"));
            ui.label(RichText::new(tr.t("items.try_hint")).size(13.0).color(DIM));
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.try_text)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .background_color(FIELD)
                    .margin(Margin::symmetric(12, 10))
                    .hint_text(tr.t("items.try_placeholder")),
            );
            ui.add_space(4.0);
            let has_text = !self.try_text.trim().is_empty();
            // Надеть можно только то, что уже примерено и подошло.
            let fits = self.trial.as_ref().is_some_and(|t| !t.unreadable && !t.wrong_slot) && self.trial_text == self.try_text;
            ui.horizontal(|ui| {
                if ui.add_enabled(has_text, egui::Button::new(tr.t("items.compare"))).clicked() {
                    self.ask_trial(wish);
                }
                if ui.add_enabled(fits, egui::Button::new(tr.t("items.equip"))).clicked() {
                    wish.equip = Some((self.selected.clone(), self.try_text.clone()));
                    self.try_text.clear();
                }
            });
            match &self.trial {
                Some(t) if t.unreadable => {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr.t("err.item_unreadable")).color(WARN));
                }
                Some(t) if t.wrong_slot => {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr.t("err.item_slot")).color(WARN));
                }
                Some(t) => {
                    ui.add_space(10.0);
                    hairline(ui);
                    if self.show_trial {
                        self.show_trial = false;
                        ui.scroll_to_cursor(Some(egui::Align::TOP));
                    }
                    ui.add_space(8.0);
                    card(ui, tr, art, t, "items.trial_title", "items.same");
                }
                None if self.trial_asked => {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr.t("app.calculating")).color(DIM));
                }
                None => {}
            }
        });
    }
}

/// Строка слота в списке. Возвращает, нажали ли на неё.
fn slot_row(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, s: &SlotInfo, selected: bool) -> bool {
    // Заливка рисуется после содержимого, но ложится под него: так строка светлеет под указателем.
    let back = ui.painter().add(egui::Shape::Noop);
    let inner = Frame::new().corner_radius(8).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (unique, base) = s.item.as_ref().map_or(("", ""), |i| (unique_name(&i.rarity, &i.name), i.base.as_str()));
            art.item(ui, unique, base, if s.item.is_some() { egui::vec2(38.0, 50.0) } else { egui::vec2(38.0, 30.0) });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(tr.t(slot_key(&s.slot))).size(13.0).color(DIM));
                match &s.item {
                    Some(item) => {
                        ui.label(RichText::new(tr.name(&item.name)).color(rarity(&item.rarity).1).variation("wght", 500.0));
                        let gains = changes(&item.changes, tr);
                        let text = gains.iter().take(2).map(|g| g.0.as_str()).collect::<Vec<_>>().join(", ");
                        if !text.is_empty() {
                            ui.label(RichText::new(text).size(13.0).color(if gains[0].1 { UP } else { WARN }));
                        }
                    }
                    None => {
                        ui.label(RichText::new(tr.t("items.empty")).color(MID));
                    }
                }
            });
        });
    });
    let response = inner.response.interact(egui::Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if selected || response.hovered() {
        let fill = if selected { CHOSEN } else { HOVER };
        ui.painter().set(back, egui::Shape::rect_filled(response.rect, 8.0, fill));
    }
    if selected {
        // Слева метка цвета редкости: видно, какая вещь открыта.
        let color = s.item.as_ref().map_or(MID, |i| rarity(&i.rarity).1);
        let mark = egui::Rect::from_min_max(
            egui::pos2(response.rect.left(), response.rect.top() + 10.0),
            egui::pos2(response.rect.left() + 3.0, response.rect.bottom() - 10.0),
        );
        ui.painter().rect_filled(mark, 1.5, color);
    }
    ui.add_space(2.0);
    response.clicked()
}

fn gains_block(ui: &mut egui::Ui, tr: &Tr, list: &[StatChange], nothing: &str) {
    let gains = totals(list, tr);
    if gains.is_empty() {
        ui.label(RichText::new(tr.t(nothing)).color(DIM));
    }
    // Рядом с процентом стоят сами числа билда: было и стало.
    for (text, good, span) in gains {
        ui.horizontal(|ui| {
            ui.label(RichText::new(text).color(if good { UP } else { WARN }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(span).color(MID));
            });
        });
    }
}

/// Карточка вещи: название, что она даёт, собственные показатели и строки с вкладом каждой.
pub fn card(ui: &mut egui::Ui, tr: &Tr, art: &mut Art, d: &ItemDetail, title: &str, nothing: &str) {
    let (rarity_key, color) = rarity(&d.rarity);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        art.item(ui, unique_name(&d.rarity, &d.name), &d.base, egui::vec2(64.0, 88.0));
        ui.vertical(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new(tr.t(slot_key(&d.slot))).size(13.0).color(DIM));
            ui.label(RichText::new(tr.name(&d.name)).family(display()).size(22.0).color(color).variation("wght", 500.0));
            let base = if d.base == d.name { tr.t(rarity_key).to_owned() } else { format!("{}, {}", tr.name(&d.base), tr.t(rarity_key)) };
            ui.label(RichText::new(base).size(13.0).color(DIM));
        });
    });
    ui.add_space(12.0);
    caps(ui, tr.t(title));
    ui.add_space(2.0);
    gains_block(ui, tr, &d.changes, nothing);

    let prop = |key: &str| d.props.iter().find(|p| p.key == key).map(|p| p.value);
    let mut rows: Vec<(&str, String)> = Vec::new();
    if let Some(v) = prop("TotalDPS") {
        rows.push(("prop.dps", tr.num(v, 1)));
    }
    if let (Some(a), Some(b)) = (prop("PhysicalMin"), prop("PhysicalMax")) {
        rows.push(("prop.phys", format!("{}–{}", tr.num(a, 0), tr.num(b, 0))));
    }
    if let Some(v) = prop("ElementalDPS") {
        rows.push(("prop.elemental", tr.num(v, 1)));
    }
    if let Some(v) = prop("CritChance") {
        rows.push(("stat.crit", format!("{}%", tr.num(v, 2))));
    }
    if let Some(v) = prop("AttackRate") {
        rows.push(("prop.aps", tr.num(v, 2)));
    }
    for (key, label) in [("Armour", "stat.armour"), ("Evasion", "stat.evasion"), ("EnergyShield", "stat.es")] {
        if let Some(v) = prop(key) {
            rows.push((label, tr.num(v, 0)));
        }
    }
    if let Some(v) = prop("Quality") {
        rows.push(("prop.quality", format!("+{}%", tr.num(v, 0))));
    }
    if !rows.is_empty() {
        ui.add_space(10.0);
        hairline(ui);
        ui.add_space(6.0);
        for (label, value) in rows {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t(label)).color(MID));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value));
            });
        }
    }

    let mut last_group = "";
    for line in &d.lines {
        if line.group != last_group {
            ui.add_space(10.0);
            hairline(ui);
            ui.add_space(6.0);
            last_group = &line.group;
        }
        let full = totals(&line.changes, tr);
        // При наведении на вклад строки видны сами числа билда.
        let detail = full.iter().map(|g| format!("{}: {}", g.0, g.2)).collect::<Vec<_>>().join("\n");
        let gains: Vec<(String, bool)> = full.into_iter().map(|g| (g.0, g.1)).collect();
        let gain = if line.unsupported {
            Some((tr.t("items.unsupported").to_owned(), DIM))
        } else {
            let text = gains.iter().take(2).map(|g| g.0.as_str()).collect::<Vec<_>>().join(", ");
            (!text.is_empty()).then(|| (text, if gains[0].1 { UP } else { WARN }))
        };
        // Сначала справа ставится вклад, оставшееся место занимает текст строки.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let Some((text, color)) = gain {
                    let shown = ui.label(RichText::new(text).size(13.0).color(color));
                    if !detail.is_empty() {
                        shown.on_hover_text(&detail);
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
                    let color = if line.group == "explicit" { INK } else { MID };
                    ui.label(RichText::new(tr.stat(&line.text)).color(color));
                });
            });
        });
    }
}
