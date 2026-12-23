//! Exile Lens: планировщик билдов Path of Exile 2.
//!
//! Запуск без параметров открывает окно. Ещё есть:
//! * `exile-lens <код или файл>` открывает окно сразу с этим билдом;
//! * `exile-lens stats <код или файл>` печатает итоги расчёта и выходит;
//! * `exile-lens --screenshot <файл.png>` сохраняет снимок окна и выходит. Вместе с ним работают
//!   `--tree` (открыть дерево), `--hover <номер узла>` (показать подсказку узла)
//!   и `--take <номер узла>` (взять узел, как по клику);
//! * `--lang <код>` задаёт язык на этот запуск: en, uk, ru, fr, de, es, pt, ja, ko, th, zh-cn, zh-tw.

// Готовая сборка для Windows открывается без чёрного окна терминала.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod art;
mod character_view;
mod compare_view;
mod config_view;
mod craft_view;
mod damage_view;
mod gains;
mod gamedata;
mod i18n;
mod items_view;
mod library;
mod library_view;
mod notes_view;
mod overview_view;
mod paths;
mod search_view;
mod share_view;
mod skills_view;
mod tree_view;
mod ui;
mod widgets;
mod worker;

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use exile_lens_engine::Engine;

/// Программа без своего терминала всё равно пишет в тот, из которого её запустили:
/// так видны итоги `stats` и сообщения об ошибках в параметрах.
#[cfg(all(windows, not(debug_assertions)))]
fn use_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    // u32::MAX означает «терминал запустившей программы». Если его нет, вызов просто ничего не делает.
    unsafe {
        AttachConsole(u32::MAX);
    }
}

fn main() -> Result<()> {
    #[cfg(all(windows, not(debug_assertions)))]
    use_parent_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("stats") {
        return stats(args.get(1).map(String::as_str));
    }
    let mut start = ui::Start::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => {
                let Some(path) = it.next() else { bail!("--screenshot needs a path to a .png file") };
                // Движок меняет текущую папку, поэтому путь делаем полным заранее.
                start.screenshot = Some(std::path::absolute(PathBuf::from(path))?);
            }
            "--height" => {
                let Some(height) = it.next().and_then(|h| h.parse::<f32>().ok()) else {
                    bail!("--height needs a number of pixels, for example 1400")
                };
                start.height = Some(height.clamp(600.0, 4000.0));
            }
            "--tree" => start.tree = true,
            "--items" => start.items = true,
            "--skills" => start.skills = Some(0),
            "--skill-group" => {
                let Some(group) = it.next().and_then(|g| g.parse().ok()) else {
                    bail!("--skill-group needs a group number, for example 2")
                };
                start.skills = Some(group);
            }
            "--craft" => {
                let Some(base) = it.next() else { bail!("--craft needs a base name, for example \"Siphoning Wand\"") };
                start.craft_base = Some(base.clone());
            }
            "--craft-fill" => start.craft_fill = true,
            "--damage" => start.damage = true,
            "--compare-slot" => {
                let Some(slot) = it.next() else { bail!("--compare-slot needs a slot name, for example \"Ring 1\"") };
                start.compare_slot = Some(slot.clone());
            }
            "--compare-tree" => start.compare_tree = true,
            "--conditions" => start.conditions = true,
            "--switch" => {
                let Some(var) = it.next() else { bail!("--switch needs a setting name, for example conditionEnemyShocked") };
                start.switch = Some(var.clone());
            }
            "--take-part" => {
                let Some(part) = it.next() else { bail!("--take-part needs a part: a slot name, tree, skills, config or all") };
                start.take_part = Some(part.clone());
            }
            "--view" => {
                let Some(source) = it.next() else { bail!("--view needs a build code or a file with one") };
                start.view = Some(read_code(source)?);
            }
            "--view-back" => start.view_back = true,
            "--undo" => start.undo = true,
            "--notes" => start.notes = Some(None),
            "--notes-text" => {
                let Some(text) = it.next() else { bail!("--notes-text needs the text of the notes") };
                start.notes = Some(Some(text.clone()));
            }
            "--builds-dir" => {
                let Some(dir) = it.next() else { bail!("--builds-dir needs a folder for saved builds") };
                start.builds_dir = Some(std::path::absolute(PathBuf::from(dir))?);
            }
            "--builds" => start.builds = true,
            "--home" => start.home = true,
            "--menu" => start.menu = true,
            "--character" => start.character = Some(false),
            "--new-build-window" => start.character = Some(true),
            "--new-build" => {
                // Класс, восхождение и уровень номерами через двоеточие, например 10:2:70.
                let parts: Vec<u32> = it.next().map(|v| v.split(':').filter_map(|p| p.parse().ok()).collect()).unwrap_or_default();
                let [class, ascendancy, level] = parts[..] else {
                    bail!("--new-build needs class:ascendancy:level as numbers, for example 10:2:70")
                };
                start.new_build = Some((class, ascendancy, level));
            }
            "--replace-demo" => start.replace_demo = true,
            "--save-as" => {
                let Some(name) = it.next() else { bail!("--save-as needs a name for the build") };
                start.save_as = Some(name.clone());
            }
            "--share" => start.share = true,
            "--share-save" => {
                start.share = true;
                start.share_save = true;
            }
            "--attr-menu" => {
                let Some(id) = it.next().and_then(|id| id.parse().ok()) else { bail!("--attr-menu needs a node number") };
                start.attr_menu = Some(id);
            }
            "--search" => {
                let Some(query) = it.next() else { bail!("--search needs a query, for example \"storm\"") };
                start.search = Some(query.clone());
            }
            "--search-go" => start.search_go = true,
            "--compare" => {
                let Some(source) = it.next() else { bail!("--compare needs a build code or a file with one") };
                start.compare = Some(read_code(source)?);
            }
            "--slot" => {
                let Some(slot) = it.next() else { bail!("--slot needs a slot name, for example \"Ring 1\"") };
                start.slot = Some(slot.clone());
            }
            "--try" => {
                let Some(source) = it.next() else { bail!("--try needs an item text or a file with one") };
                start.try_text = Some(read_code(source)?);
            }
            "--lang" => {
                let lang = it.next().and_then(|s| i18n::Lang::from_code(s));
                let Some(lang) = lang else { bail!("--lang needs one of: {}", i18n::Lang::ALL.map(|l| l.code()).join(", ")) };
                start.lang = Some(lang);
            }
            "--take" => {
                let id = it.next().and_then(|s| s.parse().ok());
                let Some(id) = id else { bail!("--take needs a tree node number") };
                start.take = Some(id);
            }
            "--hover" => {
                let id = it.next().and_then(|s| s.parse().ok());
                let Some(id) = id else { bail!("--hover needs a tree node number") };
                start.hover = Some(id);
            }
            other if other.starts_with('-') => {
                bail!("unknown option \"{other}\". Available: <code or file>, stats <code or file>, --lang <code>, --screenshot <file.png>, --tree, --hover <node>, --take <node>, --damage, --conditions, --switch <setting>, --compare <code or file>, --take-part <part>, --compare-slot <name>, --compare-tree, --items, --craft <base>, --craft-fill, --slot <name>, --try <item text or file>")
            }
            source => start.code = Some(read_code(source)?),
        }
    }
    ui::run(start)
}

/// Код билда можно передать текстом или путём к файлу с ним.
fn read_code(source: &str) -> Result<String> {
    if std::path::Path::new(source).is_file() {
        std::fs::read_to_string(source).with_context(|| format!("could not read {source}"))
    } else {
        Ok(source.to_owned())
    }
}

fn stats(source: Option<&str>) -> Result<()> {
    let Some(source) = source else { bail!("give a build code or a file with one") };
    let code = read_code(source)?;
    let engine = Engine::start(&paths::pob_root()?, &paths::user_dir())?;
    engine.load_code(&code)?;
    let s = engine.summary()?;
    println!("{} | {} {} | level {} | skill: {}", s.name, s.class, s.ascendancy, s.level, s.main_skill);
    for (k, v) in &s.stats {
        println!("{k}\t{v}");
    }
    Ok(())
}
