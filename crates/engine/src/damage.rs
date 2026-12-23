//! Разбор урона основного умения: цепочка от базы умения до урона в секунду
//! и источники каждого множителя.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::tree::list_or_empty;
use crate::Engine;

/// Откуда пришла часть множителя: узел дерева, вещь, умение или прочее.
#[derive(Debug, Clone, Deserialize)]
pub struct DamageSource {
    /// `tree`, `item`, `skill` или `other`.
    pub kind: String,
    pub label: String,
    /// Проценты: сумма для «увеличений», итог для множителей «больше».
    pub value: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DamageSources {
    #[serde(default, deserialize_with = "list_or_empty")]
    pub inc: Vec<DamageSource>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub more: Vec<DamageSource>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub speed: Vec<DamageSource>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub crit: Vec<DamageSource>,
}

/// Урон одного вида: физический, молния и так далее.
#[derive(Debug, Clone, Deserialize)]
pub struct DamageType {
    pub kind: String,
    pub base: f64,
    pub base_min: f64,
    pub base_max: f64,
    pub summed: f64,
    pub stored: f64,
    pub hit: f64,
    pub enemy_mult: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DamageBreakdown {
    /// Основное умение не бьёт, разбирать нечего.
    #[serde(default)]
    pub empty: bool,
    #[serde(default)]
    pub skill: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub main_type: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub types: Vec<DamageType>,
    /// Средний удар умения до любых бонусов.
    #[serde(default)]
    pub base: f64,
    /// После добавочного урона и превращения.
    #[serde(default)]
    pub summed: f64,
    /// После увеличений и множителей «больше».
    #[serde(default)]
    pub stored: f64,
    /// После сопротивления врага.
    #[serde(default)]
    pub hit: f64,
    /// Сумма «увеличений» в процентах.
    #[serde(default)]
    pub inc: f64,
    /// Произведение множителей «больше».
    #[serde(default)]
    pub more: f64,
    #[serde(default)]
    pub enemy_resist: f64,
    #[serde(default)]
    pub crit_chance: f64,
    #[serde(default)]
    pub crit_multiplier: f64,
    #[serde(default)]
    pub crit_effect: f64,
    #[serde(default)]
    pub hit_chance: f64,
    #[serde(default)]
    pub average_hit: f64,
    #[serde(default)]
    pub average_damage: f64,
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub total_dps: f64,
    #[serde(default)]
    pub combined_dps: f64,
    #[serde(default)]
    pub attack: bool,
    #[serde(default)]
    pub sources: DamageSources,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Base,
    Extra,
    Increased,
    More,
    /// Увеличения и множители одним шагом, если разделить их не удалось.
    Scaling,
    Enemy,
    Crit,
    Accuracy,
    Speed,
    Other,
}

/// Шаг цепочки: что произошло с числом и каким оно стало.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub kind: StepKind,
    /// На что умножили. У шагов сложения здесь `None`.
    pub factor: Option<f64>,
    /// Сколько прибавили. У шагов умножения здесь `None`.
    pub add: Option<f64>,
    pub value: f64,
}

impl DamageBreakdown {
    /// Цепочка от базы умения до урона в секунду. Шаги, которые ничего не меняют, пропущены.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = vec![Step { kind: StepKind::Base, factor: None, add: None, value: self.base }];
        let times = |out: &mut Vec<Step>, kind, factor: f64, value: f64| {
            if (factor - 1.0).abs() > 0.0005 {
                out.push(Step { kind, factor: Some(factor), add: None, value });
            }
        };
        if (self.summed - self.base).abs() > 0.05 {
            out.push(Step { kind: StepKind::Extra, factor: None, add: Some(self.summed - self.base), value: self.summed });
        }
        let inc = 1.0 + self.inc / 100.0;
        let scaled = self.summed * inc * self.more;
        if self.stored > 0.0 && (scaled / self.stored - 1.0).abs() < 0.02 {
            times(&mut out, StepKind::Increased, inc, self.summed * inc);
            times(&mut out, StepKind::More, self.more, self.stored);
        } else {
            times(&mut out, StepKind::Scaling, self.stored / self.summed, self.stored);
        }
        times(&mut out, StepKind::Enemy, self.hit / self.stored, self.hit);
        times(&mut out, StepKind::Crit, self.average_hit / self.hit, self.average_hit);
        times(&mut out, StepKind::Accuracy, self.average_damage / self.average_hit, self.average_damage);
        out.push(Step { kind: StepKind::Speed, factor: Some(self.speed), add: None, value: self.total_dps });
        if self.combined_dps - self.total_dps > 0.05 {
            out.push(Step { kind: StepKind::Other, factor: None, add: Some(self.combined_dps - self.total_dps), value: self.combined_dps });
        }
        out
    }
}

impl Engine {
    /// Разбор урона основного умения.
    pub fn damage(&self) -> Result<DamageBreakdown> {
        let text = self.call_lens("damage", None)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned damage data that cannot be read: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DamageBreakdown {
        DamageBreakdown {
            base: 199.0,
            summed: 242.78,
            stored: 752.618,
            hit: 376.309,
            inc: 210.0,
            more: 1.0,
            average_hit: 436.93,
            average_damage: 436.93,
            speed: 2.0,
            total_dps: 873.86,
            combined_dps: 873.86,
            ..Default::default()
        }
    }

    #[test]
    fn steps_skip_what_changes_nothing_and_end_at_dps() {
        let kinds: Vec<StepKind> = sample().steps().iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [StepKind::Base, StepKind::Extra, StepKind::Increased, StepKind::Enemy, StepKind::Crit, StepKind::Speed]);
        assert_eq!(sample().steps().last().unwrap().value, 873.86);
    }

    #[test]
    fn unexplained_scaling_becomes_one_step() {
        let mut d = sample();
        d.inc = 50.0;
        let steps = d.steps();
        assert!(steps.iter().any(|s| s.kind == StepKind::Scaling) && !steps.iter().any(|s| s.kind == StepKind::Increased));
    }

    #[test]
    fn dots_and_misses_get_their_own_steps() {
        let mut d = sample();
        d.average_damage = d.average_hit * 0.9;
        d.total_dps = d.average_damage * d.speed;
        d.combined_dps = d.total_dps + 100.0;
        let steps = d.steps();
        assert!(steps.iter().any(|s| s.kind == StepKind::Accuracy));
        assert_eq!(steps.last().unwrap().kind, StepKind::Other);
        assert_eq!(steps.last().unwrap().add, Some(100.0));
    }
}
