//! Что усилит основное умение: уникальные вещи из базы игры и узлы дерева.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::tree::{list_or_empty, StatChange};
use crate::Engine;

/// Уникальная вещь, которая в этом слоте даст больше урона, чем надетая.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemSuggestion {
    pub slot: String,
    pub name: String,
    pub base: String,
    pub rarity: String,
    /// Текст вещи для [`Engine::equip_item`].
    pub raw: String,
    /// Что сейчас надето в этом слоте.
    pub replaces: Option<String>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

/// Значимый узел дерева вместе с путём до него.
#[derive(Debug, Clone, Deserialize)]
pub struct NodeSuggestion {
    pub id: u32,
    pub name: String,
    /// Сколько очков займёт узел с путём.
    pub points: u32,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Suggestions {
    /// От самой выгодной по урону.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub items: Vec<ItemSuggestion>,
    /// От самого выгодного по урону за одно очко.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub nodes: Vec<NodeSuggestion>,
}

impl Engine {
    /// Примеряет все уникальные вещи игры и ближайшие значимые узлы дерева. Билд не меняется.
    pub fn suggestions(&self) -> Result<Suggestions> {
        let text = self.call_lens("suggestions", None)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned suggestions that cannot be read: {e}"))
    }
}
