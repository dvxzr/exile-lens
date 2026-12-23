//! Сравнение с другим билдом и путь к нему.

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Result};
use serde::Deserialize;

use crate::tree::{list_or_empty, strip_colors, StatChange};
use crate::{decode_code, Engine};

/// Вещь одной из сторон сравнения.
#[derive(Debug, Clone, Deserialize)]
pub struct SideItem {
    pub slot: String,
    pub name: String,
    pub base: String,
    pub rarity: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SideGem {
    pub name: String,
    pub level: u32,
    #[serde(default)]
    pub support: bool,
}

/// Группа камней: умение и его поддержки.
#[derive(Debug, Clone, Deserialize)]
pub struct SideGroup {
    #[serde(default)]
    pub main: bool,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub gems: Vec<SideGem>,
}

/// Один из двух сравниваемых билдов.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BuildSide {
    pub class: String,
    pub ascendancy: String,
    pub level: u32,
    pub skill: String,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub items: Vec<SideItem>,
    /// Взятые значимые и ключевые узлы дерева.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub notables: Vec<String>,
    pub points: u32,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub groups: Vec<SideGroup>,
    /// Номер картины класса для [`crate::class_art`] и версия дерева, в чьих данных она лежит.
    pub art_index: Option<u32>,
    #[serde(default)]
    pub tree_version: String,
    /// Номера всех взятых узлов дерева.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub alloc: Vec<u32>,
}

impl BuildSide {
    pub fn stat(&self, key: &str) -> f64 {
        self.stats.get(key).copied().unwrap_or(0.0)
    }

    pub fn dps(&self) -> f64 {
        self.stat("CombinedDPS").max(self.stat("TotalDPS"))
    }

    pub fn item(&self, slot: &str) -> Option<&SideItem> {
        self.items.iter().find(|i| i.slot == slot)
    }
}

/// Шаг пути: какую часть чужого билда взять и что это даст после предыдущих шагов.
#[derive(Debug, Clone, Deserialize)]
pub struct PathStep {
    /// Название слота вещи либо `tree`, `skills`, `config`.
    pub part: String,
    /// Урон в секунду после этого шага.
    pub dps: f64,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
    pub item: Option<SideItem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Comparison {
    pub mine: BuildSide,
    pub other: BuildSide,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub steps: Vec<PathStep>,
    /// Разница, которая остаётся после всех шагов: путь не переносит флаконы, обереги и самоцветы.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub residual: Vec<StatChange>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub only_mine: Vec<String>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub only_other: Vec<String>,
}

#[derive(Deserialize)]
struct Raw {
    failed: Option<String>,
    #[serde(flatten)]
    data: Option<Comparison>,
}

impl Engine {
    /// Сравнивает загруженный билд с билдом из кода и строит путь к нему. Свой билд не меняется.
    pub fn compare(&self, code: &str) -> Result<Comparison> {
        let xml = decode_code(code)?;
        let mlua::Value::String(text) = self.call_lens_text("compare", &[&xml])? else {
            bail!("the engine returned no comparison");
        };
        let raw: Raw =
            serde_json::from_slice(&text.as_bytes()).map_err(|e| anyhow!("the engine returned a comparison that cannot be read: {e}"))?;
        if let Some(why) = raw.failed {
            bail!("the other build could not be compared: {why}");
        }
        let mut c = raw.data.ok_or_else(|| anyhow!("the engine returned an empty comparison"))?;
        let items = c.mine.items.iter_mut().chain(c.other.items.iter_mut()).chain(c.steps.iter_mut().filter_map(|s| s.item.as_mut()));
        for item in items {
            for line in &mut item.lines {
                *line = strip_colors(line);
            }
        }
        Ok(c)
    }

    /// Вещь другого билда, примеренная на свой: что она даст вместо надетой и вклад каждой строки.
    pub fn compare_item(&self, slot: &str) -> Result<crate::ItemDetail> {
        let mlua::Value::String(text) = self.call_lens_text("compare_item", &[slot])? else {
            bail!("the engine returned no item of the other build");
        };
        let mut d: crate::ItemDetail =
            serde_json::from_slice(&text.as_bytes()).map_err(|e| anyhow!("the engine returned an item that cannot be read: {e}"))?;
        for line in &mut d.lines {
            line.text = strip_colors(&line.text);
        }
        Ok(d)
    }

    /// Переносит часть последнего сравнённого билда в свой: слот вещи, `tree`, `skills`, `config` или `all`.
    pub fn take_part(&self, part: &str) -> Result<bool> {
        Ok(matches!(self.call_lens_text("take", &[part])?, mlua::Value::Boolean(true)))
    }
}
