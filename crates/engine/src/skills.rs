//! Умения: группы камней, вклад камней поддержки, подбор новых и изменение камней.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::tree::{list_or_empty, StatChange};
use crate::{lx, Engine};

#[derive(Debug, Clone, Deserialize)]
pub struct Gem {
    /// Место камня в группе, по нему камень меняется и убирается.
    pub slot: u32,
    pub name: String,
    pub level: u32,
    pub max_level: u32,
    pub quality: u32,
    pub support: bool,
    pub enabled: bool,
    /// Что даёт камень поддержки умению. Посчитано только у группы, которую просили подробно.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillGroup {
    /// Номер группы в PoB, по нему она меняется и делается основной.
    pub index: u32,
    pub main: bool,
    pub enabled: bool,
    /// Название активного умения группы.
    pub name: String,
    /// Урон в секунду этого умения. Есть только у группы, которую просили подробно.
    #[serde(default)]
    pub dps: Option<f64>,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub gems: Vec<Gem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Skills {
    #[serde(default, deserialize_with = "list_or_empty")]
    pub groups: Vec<SkillGroup>,
}

/// Камень поддержки, который подходит умению, и что он даст.
#[derive(Debug, Clone, Deserialize)]
pub struct SupportOption {
    pub name: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub changes: Vec<StatChange>,
}

impl Engine {
    fn skills_json<T: serde::de::DeserializeOwned>(&self, func: &str, arg: Option<u32>) -> Result<T> {
        let text = self.call_lens(func, arg)?;
        self.check()?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned skills that cannot be read ({func}): {e}"))
    }

    /// Группы камней. У группы `detail` посчитан вклад каждого камня поддержки и её урон.
    pub fn skills(&self, detail: Option<u32>) -> Result<Skills> {
        self.skills_json("skills", detail)
    }

    /// Камни поддержки, подходящие умению группы, от самого выгодного по урону. Билд не меняется.
    pub fn support_options(&self, group: u32) -> Result<Vec<SupportOption>> {
        let text = self.call_lens("support_options", Some(group))?;
        self.check()?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned support gems that cannot be read: {e}"))?;
        match value {
            serde_json::Value::Array(_) => {
                serde_json::from_value(value).map_err(|e| anyhow!("the engine returned support gems that cannot be read: {e}"))
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Названия всех активных умений игры.
    pub fn active_skills(&self) -> Result<Vec<String>> {
        self.skills_json("active_skills", None)
    }

    fn skill_change<A: mlua::IntoLuaMulti>(&self, func: &str, args: A) -> Result<bool> {
        let done = lx(self.lens_fn(func)?.call::<bool>(args))?;
        self.check()?;
        Ok(done)
    }

    pub fn add_support(&self, group: u32, name: &str) -> Result<bool> {
        self.skill_change("add_support", (group, name))
    }

    pub fn remove_gem(&self, group: u32, slot: u32) -> Result<bool> {
        self.skill_change("remove_gem", (group, slot))
    }

    pub fn set_gem_level(&self, group: u32, slot: u32, level: u32) -> Result<bool> {
        self.skill_change("set_gem_level", (group, slot, level))
    }

    /// Качество камня от 0 до 20.
    pub fn set_gem_quality(&self, group: u32, slot: u32, quality: u32) -> Result<bool> {
        self.skill_change("set_gem_quality", (group, slot, quality))
    }

    /// Включает или выключает камень. Выключенный остаётся в группе, но не считается.
    pub fn set_gem_enabled(&self, group: u32, slot: u32, enabled: bool) -> Result<bool> {
        self.skill_change("set_gem_enabled", (group, slot, enabled))
    }

    /// Добавляет группу с одним активным умением. Возвращает её номер.
    pub fn add_skill(&self, name: &str) -> Result<Option<u32>> {
        let index = lx(self.lens_fn("add_skill")?.call::<u32>(name))?;
        self.check()?;
        Ok((index > 0).then_some(index))
    }

    pub fn remove_group(&self, group: u32) -> Result<bool> {
        self.skill_change("remove_group", group)
    }
}
