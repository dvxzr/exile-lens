//! Обзор билда: что держит урон, что его поднимет, все умения и какой удар выдержит персонаж.

use anyhow::{anyhow, bail, Result};
use serde::Deserialize;

use crate::tree::{list_or_empty, StatChange};
use crate::Engine;

/// Что даст небольшая прибавка одного вида: `damage`, `speed`, `crit_chance`, `crit_damage`, `penetration`, `mana`, `life`.
#[derive(Debug, Clone, Deserialize)]
pub struct Boost {
    pub kind: String,
    #[serde(deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

/// Умение с его числами, посчитанными так, будто оно основное.
#[derive(Debug, Clone, Deserialize)]
pub struct SkillRow {
    /// Номер группы камней в PoB, по нему умение делается основным.
    pub index: u32,
    pub main: bool,
    pub name: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub supports: Vec<String>,
    pub dps: f64,
    pub hit: f64,
    pub speed: f64,
    pub crit: f64,
}

/// Самый сильный удар одного вида урона, после которого персонаж останется жив.
#[derive(Debug, Clone, Deserialize)]
pub struct MaxHit {
    pub kind: String,
    pub hit: f64,
    pub resist: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Overview {
    pub tree_points: u32,
    /// Что даёт всё дерево: разница между билдом без взятых узлов и с ними.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub tree: Vec<StatChange>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub boosts: Vec<Boost>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub skills: Vec<SkillRow>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub max_hits: Vec<MaxHit>,
    /// Номер картины класса для [`crate::class_art`].
    pub art_index: Option<u32>,
    #[serde(default)]
    pub tree_version: String,
}

impl Engine {
    pub fn overview(&self) -> Result<Overview> {
        let text = self.call_lens("overview", None)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned an overview that cannot be read: {e}"))
    }

    /// Делает умение основным: по нему считается урон во всей программе.
    pub fn set_main_skill(&self, index: u32) -> Result<bool> {
        let lens: mlua::Table = self.lua().globals().get("__lensTree").map_err(|e| anyhow!("{e}"))?;
        let f: mlua::Function = lens.get("set_main_skill").map_err(|e| anyhow!("{e}"))?;
        match f.call::<mlua::Value>(index).map_err(|e| anyhow!("{e}"))? {
            mlua::Value::Boolean(done) => Ok(done),
            _ => bail!("the engine did not say whether the main skill changed"),
        }
    }
}
