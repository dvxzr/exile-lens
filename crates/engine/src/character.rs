//! Персонаж: классы игры, новый пустой билд, уровень и восхождение.

use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::tree::list_or_empty;
use crate::{lx, Engine};

#[derive(Debug, Clone, Deserialize)]
pub struct Ascendancy {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClassInfo {
    pub id: u32,
    pub name: String,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub ascendancies: Vec<Ascendancy>,
}

/// Классы игры и то, что выбрано у открытого билда.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Classes {
    #[serde(default, deserialize_with = "list_or_empty")]
    pub classes: Vec<ClassInfo>,
    pub class_id: u32,
    /// Ноль значит «без восхождения».
    pub ascend_id: u32,
    pub level: u32,
}

impl Engine {
    pub fn classes(&self) -> Result<Classes> {
        let text = self.call_lens("classes", None)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned classes that cannot be read: {e}"))
    }

    /// Открывает пустой билд выбранного класса. Уровень от 1 до 100.
    pub fn new_character(&self, class: u32, ascendancy: u32, level: u32) -> Result<()> {
        let done = lx(self.lens_fn("new_character")?.call::<bool>((class, ascendancy, level)))?;
        self.check()?;
        if done {
            Ok(())
        } else {
            Err(anyhow!("there is no class with number {class}"))
        }
    }

    /// Меняет восхождение и уровень открытого билда. Возвращает, изменилось ли что-то.
    pub fn set_character(&self, ascendancy: u32, level: u32) -> Result<bool> {
        let done = lx(self.lens_fn("set_character")?.call::<bool>((ascendancy, level)))?;
        self.check()?;
        Ok(done)
    }
}
