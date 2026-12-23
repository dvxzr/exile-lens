//! Дерево пассивных умений: узлы, связи и что меняет каждый узел.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::Engine;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum NodeKind {
    Normal,
    Notable,
    Keystone,
    Socket,
    Mastery,
    ClassStart,
    AscendClassStart,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TreeNode {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    /// Размер узла в координатах дерева, по нему PoB ловит наведение.
    pub size: f32,
    pub kind: NodeKind,
    pub name: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub stats: Vec<String>,
    /// Название класса восхождения, если узел из его малого дерева.
    #[serde(rename = "asc")]
    pub ascendancy: Option<String>,
    /// Файл с картинками узлов и номер картинки в нём, считая с единицы.
    pub icon_file: Option<String>,
    pub icon_index: Option<u32>,
    /// Узел характеристики: при взятии выбирается сила, ловкость или интеллект.
    #[serde(default, rename = "attr")]
    pub attribute: bool,
}

/// Связь двух узлов. Если задан `r`, это дуга окружности с центром `(cx, cy)`, иначе прямая.
#[derive(Debug, Clone, Deserialize)]
pub struct TreeEdge {
    pub a: u32,
    pub b: u32,
    pub cx: Option<f32>,
    pub cy: Option<f32>,
    pub r: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tree {
    /// Версия дерева, так называется папка с его данными в PoB.
    pub version: String,
    pub nodes: Vec<TreeNode>,
    #[serde(deserialize_with = "list_or_empty")]
    pub edges: Vec<TreeEdge>,
}

/// Что сейчас взято в дереве.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TreeState {
    #[serde(deserialize_with = "list_or_empty")]
    pub alloc: Vec<u32>,
    pub used: u32,
    pub asc_used: u32,
    pub ascendancy: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatChange {
    pub key: String,
    pub before: f64,
    pub after: f64,
}

/// Что изменится от клика по узлу.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NodePreview {
    /// Узлы, которые будут взяты вместе с этим, или убраны вместе с ним.
    #[serde(deserialize_with = "list_or_empty")]
    pub path: Vec<u32>,
    #[serde(default)]
    pub removing: bool,
    #[serde(deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

/// Пустой список dkjson записывает как `{}`, а не `[]`.
pub(crate) fn list_or_empty<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let v = serde_json::Value::deserialize(d)?;
    match v {
        serde_json::Value::Array(_) => serde_json::from_value(v).map_err(serde::de::Error::custom),
        _ => Ok(Vec::new()),
    }
}

/// PoB красит текст кодами `^7` и `^xRRGGBB`. В нашем окне цвет задаёт оформление.
pub fn strip_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '^' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('x') => {
                chars.next();
                for _ in 0..6 {
                    chars.next();
                }
            }
            Some(d) if d.is_ascii_digit() => {
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

impl Engine {
    fn call_json<T: serde::de::DeserializeOwned>(&self, func: &str, arg: Option<u32>) -> Result<T> {
        let text = self.call_lens(func, arg)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned tree data that cannot be read ({func}): {e}"))
    }

    /// Все узлы и связи дерева для загруженного билда.
    pub fn tree(&self) -> Result<Tree> {
        let mut tree: Tree = self.call_json("tree", None)?;
        for node in &mut tree.nodes {
            node.name = strip_colors(&node.name);
            for line in &mut node.stats {
                *line = strip_colors(line);
            }
        }
        Ok(tree)
    }

    pub fn tree_state(&self) -> Result<TreeState> {
        self.call_json("state", None)
    }

    /// Берёт узел вместе с путём до него или убирает вместе с зависимыми. Возвращает, изменилось ли дерево.
    pub fn toggle_node(&self, id: u32) -> Result<bool> {
        self.call_toggle(id)
    }

    /// Считает, что изменит клик по узлу, не меняя билд.
    pub fn node_preview(&self, id: u32) -> Result<NodePreview> {
        self.call_json("preview", Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_codes_are_removed() {
        assert_eq!(strip_colors("^7Deals ^xFF8800fire^7 damage"), "Deals fire damage");
        assert_eq!(strip_colors("2^3 = 8"), "2 = 8");
        assert_eq!(strip_colors("a ^ b"), "a ^ b");
    }

    #[test]
    fn empty_lua_tables_are_empty_lists() {
        let p: NodePreview = serde_json::from_str(r#"{"path":{},"changes":{}}"#).unwrap();
        assert!(p.path.is_empty() && p.changes.is_empty() && !p.removing);
    }
}
