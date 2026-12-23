//! Дерево пассивных умений: узлы, связи и что меняет каждый узел.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::{lx, Engine};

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
    /// Взятые узлы характеристик: номер узла и выбор, 1 сила, 2 ловкость, 3 интеллект, 0 другой вариант.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub attrs: Vec<(u32, u8)>,
    /// Взятые гнёзда самоцветов: номер узла и название самоцвета в нём, пустое у свободного гнезда.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub sockets: Vec<(u32, String)>,
    /// Радиусы самоцветов в координатах дерева: номер гнезда, внутренняя и внешняя граница.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub rings: Vec<(u32, f32, f32)>,
    /// Какую характеристику получит новый узел: 1 сила, 2 ловкость, 3 интеллект.
    #[serde(default)]
    pub attr_default: u8,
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

/// Вариант узла характеристики.
#[derive(Debug, Clone, Deserialize)]
pub struct AttrOption {
    /// Номер варианта в данных узла, по нему он выбирается.
    pub index: u32,
    pub name: String,
    /// 1 сила, 2 ловкость, 3 интеллект, 0 особый вариант, открытый другим узлом.
    pub attr: u8,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub stats: Vec<String>,
    pub current: bool,
    /// Что изменится, если выбрать этот вариант вместо текущего.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttrOptions {
    pub id: u32,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub options: Vec<AttrOption>,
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

    /// Задаёт характеристику для узлов, которые будут взяты дальше: 1 сила, 2 ловкость, 3 интеллект.
    pub fn set_attribute_default(&self, attr: u8) -> Result<bool> {
        self.call_bool("set_attr_default", &[attr as u32])
    }

    /// Меняет вариант взятого узла характеристики. `index` это номер варианта из [`Engine::attribute_options`].
    pub fn set_attribute(&self, id: u32, index: u32) -> Result<bool> {
        self.call_bool("set_attr", &[id, index])
    }

    /// Ставит одну характеристику всем взятым узлам характеристик. Возвращает, сколько узлов изменилось.
    pub fn set_attribute_all(&self, attr: u8) -> Result<u32> {
        let changed = lx(self.lens_fn("set_attr_all")?.call::<u32>(attr as u32))?;
        self.check()?;
        Ok(changed)
    }

    /// Варианты взятого узла характеристики и что изменит каждый. У невзятого узла список пуст.
    pub fn attribute_options(&self, id: u32) -> Result<AttrOptions> {
        let mut found: AttrOptions = self.call_json("attr_options", Some(id))?;
        for option in &mut found.options {
            option.name = strip_colors(&option.name);
            for line in &mut option.stats {
                *line = strip_colors(line);
            }
        }
        Ok(found)
    }

    fn call_bool(&self, func: &str, args: &[u32]) -> Result<bool> {
        let args: Vec<mlua::Value> = args.iter().map(|a| mlua::Value::Integer(*a as i64)).collect();
        let done = lx(self.lens_fn(func)?.call::<bool>(mlua::MultiValue::from_vec(args)))?;
        self.check()?;
        Ok(done)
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
