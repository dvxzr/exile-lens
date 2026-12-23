//! Условия боя: настройки расчёта, которые относятся к загруженному билду.

use anyhow::{anyhow, bail, Result};
use serde::Deserialize;
use serde_json::Value;

use crate::tree::{list_or_empty, StatChange};
use crate::Engine;

/// Вариант в настройке со списком.
#[derive(Debug, Clone, Deserialize)]
pub struct ConfigChoice {
    pub label: String,
    #[serde(default)]
    pub value: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConfigOption {
    /// Имя настройки в PoB, по нему она меняется.
    pub var: String,
    pub section: String,
    pub label: String,
    /// `check`, `list`, `count`, `countAllowZero`, `integer` или `float`.
    pub kind: String,
    /// Текущее значение. `null`, если пользователь его не задавал.
    #[serde(default)]
    pub value: Value,
    /// Значение, которое расчёт берёт сам, когда настройка не задана.
    #[serde(default)]
    pub placeholder: Value,
    #[serde(default, deserialize_with = "list_or_empty")]
    pub choices: Vec<ConfigChoice>,
    /// Для переключателя: что изменится, если его нажать.
    #[serde(default, deserialize_with = "list_or_empty")]
    pub effect: Vec<StatChange>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConfigOptions {
    #[serde(default, deserialize_with = "list_or_empty")]
    pub options: Vec<ConfigOption>,
    /// Сколько настроек в PoB всего.
    pub total: usize,
}

impl Engine {
    /// Настройки, которые PoB считает относящимися к этому билду, с эффектом каждого переключателя.
    pub fn config(&self) -> Result<ConfigOptions> {
        let text = self.call_lens("config", None)?;
        serde_json::from_str(&text).map_err(|e| anyhow!("the engine returned settings that cannot be read: {e}"))
    }

    /// Меняет настройку. `null` возвращает значение по умолчанию. Возвращает `false` для неизвестной настройки.
    pub fn set_config(&self, var: &str, value: &Value) -> Result<bool> {
        match self.call_lens_text("config_set", &[var, &value.to_string()])? {
            mlua::Value::Boolean(done) => Ok(done),
            _ => bail!("the engine did not say whether the setting was changed"),
        }
    }
}
