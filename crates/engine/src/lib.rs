//! Расчёт билдов Path of Exile 2.
//!
//! Сейчас все числа считает оригинальный движок Path of Building 2: его код на Lua
//! работает внутри LuaJIT, встроенного в приложение. Rust отвечает за загрузку,
//! коды билдов и выдачу результата. Так числа с первого дня совпадают с PoB,
//! а медленные места можно переносить на Rust по одному и сверять с оригиналом.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use mlua::{Lua, Table};

mod character;
mod compare;
mod config;
mod craft;
mod damage;
mod history;
mod icons;
mod items;
mod overview;
mod skills;
mod suggest;
mod tree;

pub use character::{Ascendancy, ClassInfo, Classes};
pub use compare::{BuildSide, Comparison, PathStep, SideGem, SideGroup, SideItem};
pub use config::{ConfigChoice, ConfigOption, ConfigOptions};
pub use craft::{CraftBase, CraftFamily, CraftPick, CraftTier, Crafted};
pub use damage::{DamageBreakdown, DamageSource, DamageSources, DamageType, Step, StepKind};
pub use history::{History, Snapshot};
pub use icons::{build_icon_sheets, class_art, IconRef, IconSheet};
pub use items::{ItemBrief, ItemDetail, ItemLine, ItemProp, SlotInfo};
pub use overview::{Boost, MaxHit, Overview, SkillRow};
pub use skills::{Gem, SkillGroup, Skills, SupportOption};
pub use suggest::{ItemSuggestion, NodeSuggestion, Suggestions};
pub use tree::{strip_colors, AttrOption, AttrOptions, NodeKind, NodePreview, StatChange, Tree, TreeEdge, TreeNode, TreeState};

/// Почему код билда не удалось прочитать. Окно показывает эти причины на языке пользователя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeError {
    Empty,
    NotACode,
    Damaged,
}

impl std::fmt::Display for CodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CodeError::Empty => "the build code is empty",
            CodeError::NotACode => "this is not a build code: it contains characters a code cannot have",
            CodeError::Damaged => "the build code is damaged or was not pasted in full",
        })
    }
}

impl std::error::Error for CodeError {}

const BOOT: &str = include_str!("boot.lua");
const TREE: &str = include_str!("tree.lua");
const ITEMS: &str = include_str!("items.lua");
const DAMAGE: &str = include_str!("damage.lua");
const COMPARE: &str = include_str!("compare.lua");
const CONFIG: &str = include_str!("config.lua");
const CRAFT: &str = include_str!("craft.lua");
const OVERVIEW: &str = include_str!("overview.lua");
const SUGGEST: &str = include_str!("suggest.lua");
const SKILLS: &str = include_str!("skills.lua");
const CHARACTER: &str = include_str!("character.lua");
const DEMO_ITEMS: &str = include_str!("demo_items.txt");

/// Имя, которое движок даёт только что созданному билду. Окно показывает вместо него перевод.
pub const NEW_BUILD_NAME: &str = "New build";

/// Короткая сводка по загруженному билду.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub name: String,
    pub class: String,
    pub ascendancy: String,
    pub level: u32,
    pub main_skill: String,
    /// Заметки к билду, без цветовых кодов PoB.
    pub notes: String,
    /// Все числовые итоги расчёта под именами PoB: `TotalDPS`, `Life`, `Mana` и так далее.
    pub stats: BTreeMap<String, f64>,
}

impl Summary {
    pub fn stat(&self, key: &str) -> f64 {
        self.stats.get(key).copied().unwrap_or(0.0)
    }
}

/// Запущенный движок Path of Building.
pub struct Engine {
    lua: Lua,
}

pub(crate) fn lx<T>(r: mlua::Result<T>) -> Result<T> {
    r.map_err(|e| anyhow!("{e}"))
}

impl Engine {
    /// Запускает движок. `pob_root` это папка с исходниками PoB2 (в ней лежат `src` и `runtime`),
    /// `user_dir` это папка, куда PoB может писать свои настройки.
    ///
    /// Меняет текущую папку процесса на `src` внутри PoB: его код открывает файлы по относительным путям.
    pub fn start(pob_root: &Path, user_dir: &Path) -> Result<Engine> {
        let src = pob_root.join("src");
        if !src.join("Launch.lua").is_file() {
            bail!("{} does not contain the Path of Building 2 sources", pob_root.display());
        }
        std::fs::create_dir_all(user_dir).with_context(|| format!("could not create {}", user_dir.display()))?;
        std::env::set_current_dir(&src).with_context(|| format!("could not enter {}", src.display()))?;

        // Коду PoB нужны все стандартные библиотеки LuaJIT, в том числе debug.
        let lua = unsafe { Lua::unsafe_new() };
        let started = Instant::now();
        let host = lx(lua.create_table())?;
        lx(host.set(
            "inflate",
            lx(lua.create_function(|lua, data: mlua::LuaString| match inflate(&data.as_bytes()) {
                Ok(out) => Ok((Some(lua.create_string(&out)?), None)),
                Err(e) => Ok((None, Some(e.to_string()))),
            }))?,
        ))?;
        lx(host.set("deflate", lx(lua.create_function(|lua, data: mlua::LuaString| lua.create_string(deflate(&data.as_bytes()))))?))?;
        lx(host.set("time", lx(lua.create_function(move |_, ()| Ok(started.elapsed().as_millis() as f64)))?))?;
        lx(host.set("user", user_dir.to_string_lossy().replace('\\', "/")))?;
        lx(lua.globals().set("__lens", host))?;
        lx(lua.load(BOOT).set_name("=exile-lens/boot.lua").exec()).context("Path of Building failed to start")?;
        let lens: Table = lx(lua.load(TREE).set_name("=exile-lens/tree.lua").eval())?;
        lx(lua.globals().set("__lensTree", lens))?;
        lx(lua.load(ITEMS).set_name("=exile-lens/items.lua").exec())?;
        lx(lua.load(DAMAGE).set_name("=exile-lens/damage.lua").exec())?;
        lx(lua.load(COMPARE).set_name("=exile-lens/compare.lua").exec())?;
        lx(lua.load(CONFIG).set_name("=exile-lens/config.lua").exec())?;
        lx(lua.load(CRAFT).set_name("=exile-lens/craft.lua").exec())?;
        lx(lua.load(OVERVIEW).set_name("=exile-lens/overview.lua").exec())?;
        lx(lua.load(SUGGEST).set_name("=exile-lens/suggest.lua").exec())?;
        lx(lua.load(SKILLS).set_name("=exile-lens/skills.lua").exec())?;
        lx(lua.load(CHARACTER).set_name("=exile-lens/character.lua").exec())?;
        Ok(Engine { lua })
    }

    /// Пустой билд.
    pub fn new_build(&self) -> Result<()> {
        lx(self.lua.load("newBuild()").exec())?;
        self.check()
    }

    /// Билд-пример для первого запуска: чародейка 90 уровня с «Искрой».
    pub fn load_demo(&self) -> Result<()> {
        self.new_build()?;
        self.run(
            r#"
            for id, class in pairs(build.spec.tree.classes) do
                if class.name == "Sorceress" then build.spec:SelectClass(id) end
            end
            build.characterLevel = 90
            build.characterLevelAutoMode = false
            build.skillsTab:PasteSocketGroup("Spark 20/0  1\nPierce I 1/0  1\nControlled Destruction 1/0  1\nElemental Focus 1/0  1\nConsidered Casting 1/0  1\n")
            build.skillsTab:PasteSocketGroup("Orb of Storms 20/0  1\nMagnified Area I 1/0  1\nShock Siphon 1/0  1\n")
            build.skillsTab:PasteSocketGroup("Arc 20/0  1\nLongshot I 1/0  1\n")
            build.skillsTab:PasteSocketGroup("Lightning Warp 20/0  1\n")
            build.mainSocketGroup = 1
            -- Узлы характеристик на пути чародейки дают интеллект.
            build.spec.attributeIndex = 3
            -- Несколько значимых узлов дерева: урон, скорость и защита. Последний это гнездо самоцвета.
            for _, id in ipairs({ 51184, 61338, 3215, 3823, 36302, 2254, 19125, 44293, 9642, 28544 }) do
                local node = build.spec.nodes[id]
                if node and not node.alloc and node.path then
                    build.spec:AllocNode(node)
                end
            end
            build.spec:AddUndoState()
            "#,
        )?;
        self.recalc()?;
        // Вещи примера описаны текстом в том же виде, в каком их копирует игра.
        // Файл мог быть выписан из git с переводами строк Windows.
        for block in DEMO_ITEMS.replace("\r\n", "\n").split("\n---\n") {
            let (slot, text) = block.trim().split_once('\n').ok_or_else(|| anyhow!("a demo item has no slot line"))?;
            let reason = self.equip_reason(slot.trim(), text)?;
            if reason != "ok" {
                bail!("the demo item for {slot} could not be equipped: {reason}");
            }
        }
        Ok(())
    }

    /// Загружает билд из XML, как его хранит PoB.
    pub fn load_xml(&self, xml: &str, name: &str) -> Result<()> {
        let f: mlua::Function = lx(self.lua.globals().get("loadBuildFromXML"))?;
        lx(f.call::<()>((xml, name)))?;
        self.check()
    }

    /// Загружает билд из кода, которым делятся игроки.
    pub fn load_code(&self, code: &str) -> Result<()> {
        self.load_xml(&decode_code(code)?, "")
    }

    /// Текущий билд в виде XML.
    pub fn export_xml(&self) -> Result<String> {
        lx(self.lua.load("return build:SaveDB('code')").eval::<String>())
    }

    /// Текущий билд в виде кода для обмена.
    pub fn export_code(&self) -> Result<String> {
        Ok(encode_code(&self.export_xml()?))
    }

    /// Пересчитывает билд после изменений, сделанных через [`Engine::run`].
    pub fn recalc(&self) -> Result<()> {
        lx(self.lua.load("build.buildFlag = true runCallback('OnFrame')").exec())?;
        self.check()
    }

    /// Выполняет код на Lua внутри движка. Нужен, пока не у всех действий есть своя функция.
    pub fn run(&self, chunk: &str) -> Result<()> {
        lx(self.lua.load(chunk).exec())
    }

    /// Выполняет код на Lua и возвращает его результат текстом. Для исследования движка.
    pub fn eval_text(&self, chunk: &str) -> Result<String> {
        lx(self.lua.load(chunk).eval::<String>())
    }

    /// Итоги расчёта.
    pub fn summary(&self) -> Result<Summary> {
        let (name, class, ascendancy, level, main_skill, stats, notes): (String, String, String, f64, String, Table, String) = lx(self
            .lua
            .load(
                r#"
                local out, s = build.calcsTab.mainOutput or {}, {}
                for k, v in pairs(out) do
                    if type(k) == "string" and type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge then s[k] = v end
                end
                local env = build.calcsTab.mainEnv
                local skill = env and env.player and env.player.mainSkill
                local skillName = skill and skill.activeEffect and skill.activeEffect.grantedEffect.name or ""
                return build.buildName or "", build.spec.curClassName or "", build.spec.curAscendClassName or "",
                    build.characterLevel or 1, skillName, s, build.notesTab and build.notesTab.controls.edit.buf or ""
                "#,
            )
            .eval())?;
        let mut map = BTreeMap::new();
        for pair in stats.pairs::<String, f64>() {
            let (k, v) = lx(pair)?;
            map.insert(k, v);
        }
        Ok(Summary { name, class, ascendancy, level: level as u32, main_skill, notes: strip_colors(&notes), stats: map })
    }

    /// Даёт билду имя. В код билда имя не попадает, оно хранится рядом с ним.
    pub fn set_name(&self, name: &str) -> Result<()> {
        lx(self.lua.load("build.buildName = ...").call::<()>(name))
    }

    /// Записывает заметки к билду. Они сохраняются в коде билда.
    pub fn set_notes(&self, text: &str) -> Result<()> {
        lx(self
            .lua
            .load("local text = ... build.notesTab.controls.edit:SetText(text) build.notesTab.modFlag = true build.modFlag = true")
            .call::<()>(text))?;
        self.check()
    }

    pub(crate) fn lua(&self) -> &Lua {
        &self.lua
    }

    pub(crate) fn lens_fn(&self, func: &str) -> Result<mlua::Function> {
        let lens: Table = lx(self.lua.globals().get("__lensTree"))?;
        lx(lens.get(func))
    }

    pub(crate) fn call_lens(&self, func: &str, arg: Option<u32>) -> Result<String> {
        lx(self.lens_fn(func)?.call::<String>(arg))
    }

    pub(crate) fn call_lens_text(&self, func: &str, args: &[&str]) -> Result<mlua::Value> {
        let args: Vec<mlua::Value> = lx(args.iter().map(|a| self.lua.create_string(a).map(mlua::Value::String)).collect())?;
        let value = lx(self.lens_fn(func)?.call::<mlua::Value>(mlua::MultiValue::from_vec(args)))?;
        self.check()?;
        Ok(value)
    }

    pub(crate) fn call_toggle(&self, id: u32) -> Result<bool> {
        let changed = lx(self.lens_fn("toggle")?.call::<bool>(id))?;
        self.check()?;
        Ok(changed)
    }

    fn check(&self) -> Result<()> {
        let msg: Option<String> = lx(self.lua.load("local m = __mainObject__.promptMsg __mainObject__.promptMsg = nil return m").eval())?;
        match msg {
            Some(m) => bail!("Path of Building reported an error: {m}"),
            None => Ok(()),
        }
    }
}

fn inflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if data.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(data).read_to_end(&mut out)?;
    } else {
        flate2::read::ZlibDecoder::new(data).read_to_end(&mut out)?;
    }
    Ok(out)
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(data).expect("writing to memory");
    enc.finish().expect("writing to memory")
}

/// Превращает код билда в XML. Код это XML, сжатый zlib и записанный в base64 для ссылок.
pub fn decode_code(code: &str) -> Result<String> {
    let clean: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return Err(CodeError::Empty.into());
    }
    let raw = URL_SAFE
        .decode(&clean)
        .or_else(|_| URL_SAFE_NO_PAD.decode(clean.trim_end_matches('=')))
        .or_else(|_| base64::engine::general_purpose::STANDARD.decode(&clean))
        .map_err(|_| CodeError::NotACode)?;
    let xml = inflate(&raw).map_err(|_| CodeError::Damaged)?;
    Ok(String::from_utf8(xml).map_err(|_| CodeError::Damaged)?)
}

/// Превращает XML билда в код для обмена.
pub fn encode_code(xml: &str) -> String {
    URL_SAFE.encode(deflate(xml.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_round_trip() {
        let xml = "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\"/></PathOfBuilding2>";
        let code = encode_code(xml);
        assert!(!code.contains('+') && !code.contains('/'));
        assert_eq!(decode_code(&code).unwrap(), xml);
        assert_eq!(decode_code(&format!("  {}\n", code)).unwrap(), xml);
    }

    #[test]
    fn bad_codes_are_explained() {
        let kind = |code: &str| decode_code(code).unwrap_err().downcast::<CodeError>().unwrap();
        assert_eq!(kind(""), CodeError::Empty);
        assert_eq!(kind("это не код"), CodeError::NotACode);
        let code = encode_code("<a/>");
        assert_eq!(kind(&code[..code.len() / 2]), CodeError::Damaged);
    }
}
