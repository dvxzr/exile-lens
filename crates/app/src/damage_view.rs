//! Экран «почему такой урон»: цепочка от базы умения до урона в секунду и источники множителей.

use eframe::egui::{self, RichText};
use exile_lens_engine::{DamageBreakdown, DamageSource, Step, StepKind};

use crate::i18n::Tr;
use crate::ui::{caps, card, DIM, INK, MID, UP, WARN};
use crate::widgets::{hairline, meter, page_title, BAR};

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
            ui.set_max_width(ui.available_width().min(940.0));
            let title = tr.f("dmg.title", &[("skill", tr.name(&d.skill)), ("dps", &tr.num(d.combined_dps, 0))]);
            page_title(ui, &title, tr.t("dmg.sub"));
            ui.add_space(12.0);

            let steps = d.steps();
            let max = steps.iter().map(|s| s.value).fold(1.0, f64::max);
            card().inner_margin(egui::Margin::symmetric(18, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, s) in steps.iter().enumerate() {
                    if i > 0 {
                        hairline(ui);
                    }
                    step_row(ui, tr, d, s, max, i + 1 == steps.len());
                }
            });
            ui.add_space(22.0);
            ui.label(RichText::new(tr.t("src.title")).size(17.0).variation("wght", 500.0));
            ui.add_space(4.0);
            let speed: f64 = d.sources.speed.iter().map(|s| s.value).sum();
            let crit: f64 = d.sources.crit.iter().map(|s| s.value).sum();
            ui.columns(2, |cols| {
                sources(&mut cols[0], tr, &tr.f("src.inc", &[("sum", &signed(tr, d.inc))]), &d.sources.inc);
                sources(&mut cols[0], tr, tr.t("src.more"), &d.sources.more);
                sources(&mut cols[1], tr, &tr.f("src.speed", &[("sum", &signed(tr, speed))]), &d.sources.speed);
                sources(&mut cols[1], tr, &tr.f("src.crit", &[("sum", &signed(tr, crit))]), &d.sources.crit);
            });
            ui.add_space(20.0);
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

fn step_row(ui: &mut egui::Ui, tr: &Tr, d: &DamageBreakdown, s: &Step, max: f64, last: bool) {
    let (title, detail) = step_text(tr, d, s);
    let change = match (s.factor, s.add) {
        (Some(f), _) => format!("×{}", tr.num(f, 2)),
        (_, Some(a)) => format!("+{}", tr.num(a, 0)),
        _ => String::new(),
    };
    // Множитель меньше единицы забирает урон, его выделяем.
    let loss = s.factor.is_some_and(|f| f < 1.0);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Последняя строка и есть итог: её число крупнее.
            let value =
                RichText::new(tr.num(s.value, 0)).size(if last { 20.0 } else { 17.0 }).variation("wght", if last { 600.0 } else { 500.0 });
            ui.add_sized([92.0, 24.0], egui::Label::new(value).halign(egui::Align::RIGHT));
            let wide = (ui.available_width() * 0.34).clamp(120.0, 260.0);
            meter(ui, wide, 24.0, 6.0, (s.value / max) as f32, if loss { WARN } else { BAR });
            ui.add_sized(
                [70.0, 20.0],
                egui::Label::new(RichText::new(change).color(if loss { WARN } else { MID })).halign(egui::Align::RIGHT),
            );
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(RichText::new(title).color(INK).variation("wght", 500.0)).truncate());
                if !detail.is_empty() {
                    ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(DIM)).truncate());
                }
            });
        });
    });
    ui.add_space(6.0);
}

fn sources(ui: &mut egui::Ui, tr: &Tr, title: &str, list: &[DamageSource]) {
    ui.add_space(8.0);
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        caps(ui, title);
        ui.add_space(4.0);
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
                    meter(ui, 84.0, 16.0, 4.0, (s.value.abs() / max) as f32, if s.value < 0.0 { WARN } else { BAR });
                    ui.label(RichText::new(kind).size(12.5).color(DIM));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(tr.name(&s.label)).color(INK)).truncate());
                    });
                });
            });
        }
    });
}
