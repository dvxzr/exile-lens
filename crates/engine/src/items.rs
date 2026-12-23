//! Вещи персонажа: что надето, что даёт каждая вещь и каждая её строка.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::tree::{strip_colors, StatChange};
use crate::Engine;

/// Вещь в слоте без подробностей.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemBrief {
    pub slot: String,
    pub name: String,
    pub base: String,
    /// `NORMAL`, `MAGIC`, `RARE` или `UNIQUE`.
    pub rarity: String,
    /// Вид вещи по PoB: `Wand`, `Ring`, `Body Armour` и так далее.
    pub kind: String,
    /// Что даёт вещь: разница между билдом без неё и с ней.
    #[serde(default, deserialize_with = "crate::tree::list_or_empty")]
    pub changes: Vec<StatChange>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SlotInfo {
    pub slot: String,
    /// Номер гнезда в дереве, если это слот самоцвета.
    #[serde(default)]
    pub socket: Option<u32>,
    pub item: Option<ItemBrief>,
}

/// Собственный показатель вещи: качество, щит, урон оружия. Названия как в PoB.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemProp {
    pub key: String,
    pub value: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemLine {
    pub text: String,
    /// `enchant`, `rune`, `implicit` или `explicit`.
    pub group: String,
    /// Движок прочитал строку не полностью и может не учитывать её в расчёте.
    #[serde(default)]
    pub unsupported: bool,
    /// Что даёт строка: разница между вещью без неё и с ней.
    #[serde(default, deserialize_with = "crate::tree::list_or_empty")]
    pub changes: Vec<StatChange>,
}

/// Карточка вещи. Для надетой вещи `changes` это её вклад, для примерки это разница с текущей.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemDetail {
    pub slot: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default, deserialize_with = "crate::tree::list_or_empty")]
    pub props: Vec<ItemProp>,
    #[serde(default, deserialize_with = "crate::tree::list_or_empty")]
    pub lines: Vec<ItemLine>,
    #[serde(default, deserialize_with = "crate::tree::list_or_empty")]
    pub changes: Vec<StatChange>,
    /// Слот пуст.
    #[serde(default)]
    pub empty: bool,
    /// Текст не похож на вещь.
    #[serde(default)]
    pub unreadable: bool,
    /// Вещь прочитана, но в этот слот она не надевается.
    #[serde(default)]
    pub wrong_slot: bool,
}

fn clean(mut d: ItemDetail) -> ItemDetail {
    for line in &mut d.lines {
        line.text = strip_colors(&line.text);
    }
    d
}

impl Engine {
    fn json_text<T: serde::de::DeserializeOwned>(&self, func: &str, args: &[&str]) -> Result<T> {
        let mlua::Value::String(text) = self.call_lens_text(func, args)? else {
            return Err(anyhow!("the engine returned no item data ({func})"));
        };
        serde_json::from_slice(&text.as_bytes()).map_err(|e| anyhow!("the engine returned item data that cannot be read ({func}): {e}"))
    }

    /// Слоты снаряжения и что в них надето.
    pub fn slots(&self) -> Result<Vec<SlotInfo>> {
        self.json_text("slots", &[])
    }

    /// Карточка надетой вещи с вкладом каждой строки.
    pub fn item_detail(&self, slot: &str) -> Result<ItemDetail> {
        self.json_text("item", &[slot]).map(clean)
    }

    /// Примерка вещи из текста. Билд не меняется.
    pub fn try_item(&self, slot: &str, text: &str) -> Result<ItemDetail> {
        self.json_text("try_item", &[slot, text]).map(clean)
    }

    /// Надевает вещь из текста. Возвращает `false`, если текст не читается или вещь не для этого слота.
    pub fn equip_item(&self, slot: &str, text: &str) -> Result<bool> {
        Ok(self.equip_reason(slot, text)? == "ok")
    }

    /// То же, но с причиной отказа словами движка. Нужна для сообщений об ошибках в данных примера.
    pub(crate) fn equip_reason(&self, slot: &str, text: &str) -> Result<String> {
        match self.call_lens_text("equip", &[slot, text])? {
            mlua::Value::String(s) => Ok(s.to_string_lossy()),
            _ => Err(anyhow!("the engine did not say whether the item was equipped")),
        }
    }
}
