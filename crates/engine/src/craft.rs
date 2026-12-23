//! Сборка своей вещи: базы для слота и свойства с уровнями.

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

use crate::tree::{list_or_empty, StatChange};
use crate::Engine;

/// База вещи: то, на чём появляются свойства.
#[derive(Debug, Clone, Deserialize)]
pub struct CraftBase {
    pub name: String,
    /// Вид по PoB: `Wand`, `Ring`, `Body Armour` и так далее.
    pub kind: String,
    /// Уровень персонажа, с которого базу можно надеть.
    pub level: u32,
    pub armour: Option<f64>,
    pub evasion: Option<f64>,
    pub energy_shield: Option<f64>,
    pub phys_min: Option<f64>,
    pub phys_max: Option<f64>,
    pub crit: Option<f64>,
    pub rate: Option<f64>,
    pub implicit: Option<String>,
}

/// Уровень свойства. В списке семейства первый уровень лучший.
#[derive(Debug, Clone, Deserialize)]
pub struct CraftTier {
    pub id: String,
    /// Уровень предмета, с которого свойство может выпасть.
    pub level: u32,
    /// Текст с диапазоном значений: `(52-57)% more Spell Damage`.
    pub text: String,
}

/// Семейство свойств: одно и то же свойство разных уровней. На вещи может быть только одно из семейства.
#[derive(Debug, Clone, Deserialize)]
pub struct CraftFamily {
    pub key: String,
    pub prefix: bool,
    #[serde(deserialize_with = "list_or_empty")]
    pub tiers: Vec<CraftTier>,
    /// Номер выбранного уровня, считая с единицы.
    pub chosen: Option<usize>,
    /// Места для свойств этого вида больше нет.
    #[serde(default)]
    pub blocked: bool,
    /// Что даст лучший уровень, если добавить его к уже выбранным.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub gain: Vec<StatChange>,
}

/// Выбранное свойство: номер из [`CraftTier::id`] и положение значения в диапазоне от 0 до 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CraftPick {
    pub id: String,
    pub range: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Crafted {
    /// Собранная вещь текстом. Его принимают [`Engine::try_item`] и [`Engine::equip_item`].
    pub raw: String,
    #[serde(deserialize_with = "list_or_empty")]
    pub families: Vec<CraftFamily>,
}

impl Engine {
    /// Базы, которые надеваются в слот, от самых высокоуровневых.
    pub fn craft_bases(&self, slot: &str) -> Result<Vec<CraftBase>> {
        let mlua::Value::String(text) = self.call_lens_text("craft_bases", &[slot])? else {
            bail!("the engine returned no item bases");
        };
        serde_json::from_slice(&text.as_bytes()).map_err(|e| anyhow!("the engine returned item bases that cannot be read: {e}"))
    }

    /// Собирает вещь из базы и выбранных свойств и считает, что даст каждое ещё не выбранное свойство.
    pub fn craft(&self, slot: &str, base: &str, picks: &[CraftPick]) -> Result<Crafted> {
        let picks = serde_json::to_string(picks)?;
        let mlua::Value::String(text) = self.call_lens_text("craft", &[slot, base, &picks])? else {
            bail!("the engine returned no crafted item");
        };
        let value: serde_json::Value =
            serde_json::from_slice(&text.as_bytes()).map_err(|e| anyhow!("the engine returned a crafted item that cannot be read: {e}"))?;
        if value.get("failed").is_some() {
            bail!("the engine does not know the base \"{base}\"");
        }
        serde_json::from_value(value).map_err(|e| anyhow!("the engine returned a crafted item that cannot be read: {e}"))
    }

    /// Заполняет вещь свойствами лучшего уровня так, чтобы урон вырос сильнее всего:
    /// каждый раз берётся свойство с наибольшей прибавкой, пока есть места и прибавка.
    pub fn craft_best(&self, slot: &str, base: &str) -> Result<Vec<CraftPick>> {
        let mut picks: Vec<CraftPick> = Vec::new();
        loop {
            let state = self.craft(slot, base, &picks)?;
            let dps = |f: &CraftFamily| f.gain.iter().find(|c| c.key == "CombinedDPS").map_or(0.0, |c| c.after - c.before);
            let best =
                state.families.iter().filter(|f| f.chosen.is_none() && !f.blocked && dps(f) > 0.0).max_by(|a, b| dps(a).total_cmp(&dps(b)));
            match best {
                Some(family) => picks.push(CraftPick { id: family.tiers[0].id.clone(), range: 0.5 }),
                None => return Ok(picks),
            }
        }
    }
}
