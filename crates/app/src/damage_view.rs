//! Экран «почему такой урон»: цепочка от базы умения до урона в секунду и источники множителей.

use eframe::egui::{self, Color32, Rect, RichText, Vec2};
use exile_lens_engine::{DamageBreakdown, DamageSource, Step, StepKind};

use crate::i18n::Tr;
use crate::ui::{display, DIM, INK, MID, UP, WARN};

const TRACK: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x21);
const BAR: Color32 = Color32::from_rgb(0xd9, 0xd6, 0xcf);

#[derive(Default)]
pub struct DamageView {
    data: Option<DamageBreakdown>,
    asked: bool,
}

impl DamageView {
    /// Билд изменился: разбор нужно посчитать заново.
    pub fn invalidate(&mut self) {
        self.asked = false;
    }

    pub fn reset(&mut self) {
        self.data = None;
        self.asked = false;
    }

    pub fn set(&mut self, data: DamageBreakdown) {
        self.data = Some(data);
    }

    pub fn settled(&self) -> bool {
        self.asked && self.data.is_some()
    }

    /// Рисует экран. Возвращает `true`, если нужно запросить разбор у движка.
    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr) -> bool {
        let ask = !self.asked;
        self.asked = true;
        let Some(d) = &self.data else {
            ui.label(RichText::new(tr.t("dmg.loading")).color(DIM));
            return ask;
        };
        if d.empty {
            ui.label(RichText::new(tr.t("dmg.empty")).color(DIM));
            return ask;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(880.0));
            let title = tr.f("dmg.title", &[("skill", tr.name(&d.skill)), ("dps", &tr.num(d.combined_dps, 0))]);
            ui.label(RichText::new(title).family(display()).size(22.0).variation("wght", 500.0));
            ui.label(RichText::new(tr.t("dmg.sub")).color(DIM));
            ui.add_space(14.0);

            let steps = d.steps();
            let max = steps.iter().map(|s| s.value).fold(1.0, f64::max);
            for s in &steps {
                step_row(ui, tr, d, s, max);
            }
            ui.add_space(26.0);
            ui.label(RichText::new(tr.t("src.title")).size(17.0).variation("wght", 500.0));
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                sources(&mut cols[0], tr, &tr.f("src.inc", &[("sum", &signed(tr, d.inc))]), &d.sources.inc);
                sources(&mut cols[0], tr, tr.t("src.more"), &d.sources.more);
                let speed: f64 = d.sources.speed.iter().map(|s| s.value).sum();
                sources(&mut cols[1], tr, &tr.f("src.speed", &[("sum", &signed(tr, speed))]), &d.sources.speed);
                let crit: f64 = d.sources.crit.iter().map(|s| s.value).sum();
                sources(&mut cols[1], tr, &tr.f("src.crit", &[("sum", &signed(tr, crit))]), &d.sources.crit);
            });
        });
        ask
    }
}

fn signed(tr: &Tr, v: f64) -> String {
    format!("{}{}", if v > 0.0 { "+" } else { "" }, tr.num(v, if v.fract().abs() < 1e-9 { 0 } else { 1 }))
}

/// Название шага и пояснение к нему.
fn step_text(tr: &Tr, d: &DamageBreakdown, s: &Step) -> (String, String) {
    let n = |v: f64, dec: usize| tr.num(v, dec);
    match s.kind {
        StepKind::Base => {
            let main = d.types.iter().find(|t| t.kind == d.main_type);
            let (min, max) = main.map_or((0.0, 0.0), |t| (t.base_min, t.base_max));
            let detail = tr.f("step.base_d", &[("level", &d.level.to_string()), ("min", &n(min, 0)), ("max", &n(max, 0))]);
            (format!("{}: {}", tr.t("step.base"), tr.name(&d.skill)), detail)
        }
        StepKind::Extra => (tr.t("step.extra").into(), tr.t("step.extra_d").into()),
        StepKind::Increased => (tr.t("step.inc").into(), tr.f("step.inc_d", &[("sum", &signed(tr, d.inc))])),
        StepKind::More => (tr.t("step.more").into(), tr.t("step.more_d").into()),
        StepKind::Scaling => (tr.t("step.scaling").into(), String::new()),
        StepKind::Enemy => (tr.t("step.enemy").into(), tr.f("step.enemy_d", &[("resist", &n(d.enemy_resist, 0))])),
        StepKind::Crit => {
            (tr.t("step.crit").into(), tr.f("step.crit_d", &[("chance", &n(d.crit_chance, 1)), ("mult", &n(d.crit_multiplier, 2))]))
        }
        StepKind::Accuracy => (tr.t("step.accuracy").into(), tr.f("step.accuracy_d", &[("chance", &n(d.hit_chance, 0))])),
        StepKind::Speed => (tr.t(if d.attack { "step.speed_attack" } else { "step.speed_cast" }).into(), tr.t("step.speed_d").into()),
        StepKind::Other => (tr.t("step.other").into(), tr.t("step.other_d").into()),
    }
}

fn step_row(ui: &mut egui::Ui, tr: &Tr, d: &DamageBreakdown, s: &Step, max: f64) {
    let (title, detail) = step_text(tr, d, s);
    let change = match (s.factor, s.add) {
        (Some(f), _) => format!("×{}", tr.num(f, 2)),
        (_, Some(a)) => format!("+{}", tr.num(a, 0)),
        _ => String::new(),
    };
    // Множитель меньше единицы забирает урон, его выделяем.
    let change_color = if s.factor.is_some_and(|f| f < 1.0) { WARN } else { MID };
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_sized(
                [86.0, 20.0],
                egui::Label::new(RichText::new(tr.num(s.value, 0)).size(17.0).variation("wght", 500.0)).halign(egui::Align::RIGHT),
            );
            bar(ui, 220.0, (s.value / max) as f32, BAR);
            ui.add_sized([70.0, 20.0], egui::Label::new(RichText::new(change).color(change_color)).halign(egui::Align::RIGHT));
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).color(INK));
                if !detail.is_empty() {
                    ui.label(RichText::new(detail).size(13.0).color(DIM));
                }
            });
        });
    });
}

fn bar(ui: &mut egui::Ui, width: f32, share: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), egui::Sense::hover());
    let track = Rect::from_center_size(rect.center(), Vec2::new(width, 4.0));
    ui.painter().rect_filled(track, 2.0, TRACK);
    let fill = Rect::from_min_size(track.min, Vec2::new(width * share.clamp(0.0, 1.0), 4.0));
    ui.painter().rect_filled(fill, 2.0, color);
}

fn sources(ui: &mut egui::Ui, tr: &Tr, title: &str, list: &[DamageSource]) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).color(INK));
    if list.is_empty() {
        ui.label(RichText::new(tr.t("src.none")).size(13.0).color(DIM));
        return;
    }
    let max = list.iter().map(|s| s.value.abs()).fold(1e-9, f64::max);
    for s in list {
        let kind = tr.t(match s.kind.as_str() {
            "tree" => "src.tree",
            "item" => "src.item",
            "skill" => "src.skill",
            _ => "src.other",
        });
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let color = if s.value < 0.0 { WARN } else { UP };
                ui.add_sized(
                    [58.0, 18.0],
                    egui::Label::new(RichText::new(format!("{}%", signed(tr, s.value))).color(color)).halign(egui::Align::RIGHT),
                );
                bar(ui, 90.0, (s.value.abs() / max) as f32, BAR);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(tr.name(&s.label)).color(MID));
                    ui.label(RichText::new(kind).size(13.0).color(DIM));
                });
            });
        });
    }
}
