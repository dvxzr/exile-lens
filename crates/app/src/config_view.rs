//! Экран условий боя: настройки, которые относятся к билду, и что изменит каждый переключатель.

use std::collections::HashMap;

use eframe::egui::{self, RichText};
use exile_lens_engine::{ConfigOption, ConfigOptions};
use serde_json::Value;

use crate::gains::changes;
use crate::i18n::Tr;
use crate::ui::{caps, card, DIM, FIELD, INK, MID, UP, WARN};
use crate::widgets::{hairline, page_title, toggle};

#[derive(Default)]
pub struct ConfigView {
    data: Option<ConfigOptions>,
    asked: bool,
    fresh: bool,
    search: String,
    /// Что набрано в числовых полях, пока значение не отправлено движку.
    typed: HashMap<String, String>,
}

/// Что экран просит после кадра: прочитать настройки заново или поменять одну из них.
#[derive(Default)]
pub struct Wish {
    pub load: bool,
    pub set: Option<(String, Value)>,
}

pub fn section_key(section: &str) -> Option<&'static str> {
    Some(match section {
        "General" => "cond.sec_general",
        "Skill Options" => "cond.sec_skill",
        "When In Combat" => "cond.sec_combat",
        "For Effective DPS" => "cond.sec_dps",
        "Enemy Stats" => "cond.sec_enemy",
        _ => return None,
    })
}

fn number(v: &Value) -> Option<String> {
    v.as_f64().map(|n| if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() })
}

impl ConfigView {
    /// Настройки, относящиеся к билду. Пусто, пока они не прочитаны.
    pub fn options(&self) -> &[ConfigOption] {
        self.data.as_ref().map_or(&[], |d| d.options.as_slice())
    }

    /// Нужно ли прочитать настройки, хотя экран условий ещё не открывали. Спрашивает поиск.
    pub fn wants_load(&mut self) -> bool {
        let ask = !self.asked;
        self.asked = true;
        ask
    }

    pub fn set_search(&mut self, text: String) {
        self.search = text;
    }

    /// Билд изменился: настройки и их эффекты нужно прочитать заново.
    pub fn invalidate(&mut self) {
        self.asked = false;
        self.fresh = false;
    }

    pub fn reset(&mut self) {
        self.data = None;
        self.typed.clear();
        self.invalidate();
    }

    pub fn set(&mut self, data: ConfigOptions) {
        self.data = Some(data);
        self.typed.clear();
        self.fresh = true;
    }

    pub fn settled(&self) -> bool {
        self.asked && self.fresh
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr, busy: bool) -> Wish {
        let mut wish = Wish { load: !self.asked, set: None };
        self.asked = true;
        let Some(data) = &self.data else {
            ui.label(RichText::new(tr.t("cond.loading")).color(DIM));
            return wish;
        };
        let typed = &mut self.typed;
        let search = &mut self.search;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(860.0));
            let sub = tr.f("cond.sub", &[("total", &data.total.to_string()), ("n", &data.options.len().to_string())]);
            page_title(ui, tr.t("cond.title"), &sub);
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(search)
                    .hint_text(tr.t("cond.search"))
                    .desired_width(380.0)
                    .background_color(FIELD)
                    .margin(egui::Margin::symmetric(12, 8)),
            );

            let needle = search.trim().to_lowercase();
            // Сначала переключатели, которые что-то меняют, от самого сильного по урону.
            let dps = |o: &ConfigOption| {
                o.effect.iter().find(|c| c.key == "CombinedDPS").map_or(0.0, |c| (c.after / c.before.max(1e-9) - 1.0).abs())
            };
            let mut top: Vec<&ConfigOption> = data.options.iter().filter(|o| !o.effect.is_empty()).collect();
            top.sort_by(|a, b| dps(b).total_cmp(&dps(a)));
            let mut groups: Vec<(&str, Vec<&ConfigOption>)> = Vec::new();
            let mut any = false;
            for o in data.options.iter().filter(|o| needle.is_empty() || o.label.to_lowercase().contains(&needle)) {
                any = true;
                let title = section_key(&o.section).map_or(o.section.as_str(), |k| tr.t(k));
                match groups.last_mut() {
                    Some((last, list)) if *last == title => list.push(o),
                    _ => groups.push((title, vec![o])),
                }
            }
            if needle.is_empty() && !top.is_empty() {
                groups.insert(0, (tr.t("cond.top"), top));
            }
            // Каждый раздел лежит в своей карточке.
            for (title, list) in groups {
                ui.add_space(12.0);
                card().inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 4 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caps(ui, title);
                    ui.add_space(4.0);
                    for (i, o) in list.into_iter().enumerate() {
                        if i > 0 {
                            hairline(ui);
                        }
                        ui.add_space(3.0);
                        if let Some(value) = row(ui, tr, o, typed, busy) {
                            wish.set = Some((o.var.clone(), value));
                        }
                        ui.add_space(3.0);
                    }
                });
            }
            if !any {
                ui.add_space(10.0);
                ui.label(RichText::new(tr.t("cond.nothing")).color(DIM));
            }
            ui.add_space(20.0);
        });
        wish
    }
}

/// Строка настройки. Возвращает новое значение, если его поменяли.
fn row(ui: &mut egui::Ui, tr: &Tr, o: &ConfigOption, typed: &mut HashMap<String, String>, busy: bool) -> Option<Value> {
    let mut out = None;
    let on = o.value.as_bool().unwrap_or(false);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!busy, |ui| match o.kind.as_str() {
                "check" => {
                    let mut state = on;
                    if toggle(ui, &mut state).changed() {
                        // Выключенный переключатель PoB хранит как «не задано».
                        out = Some(if state { Value::Bool(true) } else { Value::Null });
                    }
                }
                "list" => {
                    let current = o.choices.iter().position(|c| c.value == o.value).unwrap_or(0);
                    let mut picked = current;
                    let label = o.choices.get(current).map_or("", |c| c.label.as_str());
                    egui::ComboBox::from_id_salt(&o.var).selected_text(label).width(200.0).show_ui(ui, |ui| {
                        for (i, c) in o.choices.iter().enumerate() {
                            ui.selectable_value(&mut picked, i, &c.label);
                        }
                    });
                    if picked != current {
                        out = Some(o.choices[picked].value.clone());
                    }
                }
                _ => {
                    let text = typed.entry(o.var.clone()).or_insert_with(|| number(&o.value).unwrap_or_default());
                    let hint = number(&o.placeholder).unwrap_or_default();
                    let field = ui.add(egui::TextEdit::singleline(text).desired_width(90.0).hint_text(hint));
                    if field.lost_focus() {
                        let wanted = match text.trim().replace(',', ".").parse::<f64>() {
                            Ok(n) => serde_json::json!(n),
                            Err(_) => Value::Null,
                        };
                        if wanted.as_f64() != o.value.as_f64() {
                            out = Some(wanted);
                        }
                    }
                }
            });
            // Для переключателя посчитано, что изменит нажатие. У включённого показываем, что он даёт сейчас.
            if o.kind == "check" && !o.effect.is_empty() {
                let effect: Vec<_> = if on {
                    o.effect
                        .iter()
                        .map(|c| exile_lens_engine::StatChange { key: c.key.clone(), before: c.after, after: c.before })
                        .collect()
                } else {
                    o.effect.clone()
                };
                let gains = changes(&effect, tr);
                if let Some((first, good)) = gains.first() {
                    let text = tr.f(if on { "cond.now" } else { "cond.if_on" }, &[("gain", first)]);
                    ui.label(RichText::new(text).size(13.0).color(if *good { UP } else { WARN }));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                ui.label(RichText::new(o.label.trim_end_matches(':')).color(if on { INK } else { MID }));
            });
        });
    });
    out
}
