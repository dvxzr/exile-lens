//! Exile Lens: планировщик билдов Path of Exile 2.
//!
//! Запуск без параметров открывает окно. Ещё есть:
//! * `exile-lens <код или файл>` открывает окно сразу с этим билдом;
//! * `exile-lens stats <код или файл>` печатает итоги расчёта и выходит;
//! * `exile-lens --screenshot <файл.png>` сохраняет снимок окна и выходит. Вместе с ним работают
//!   `--tree` (открыть дерево), `--hover <номер узла>` (показать подсказку узла)
//!   и `--take <номер узла>` (взять узел, как по клику).

mod paths;
mod tree_view;
mod ui;
mod worker;

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use exile_lens_engine::Engine;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("stats") {
        return stats(args.get(1).map(String::as_str));
    }
    let mut start = ui::Start::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => {
                let Some(path) = it.next() else { bail!("после --screenshot нужен путь к файлу .png") };
                // Движок меняет текущую папку, поэтому путь делаем полным заранее.
                start.screenshot = Some(std::path::absolute(PathBuf::from(path))?);
            }
            "--tree" => start.tree = true,
            "--take" => {
                let id = it.next().and_then(|s| s.parse().ok());
                let Some(id) = id else { bail!("после --take нужен номер узла дерева") };
                start.take = Some(id);
            }
            "--hover" => {
                let id = it.next().and_then(|s| s.parse().ok());
                let Some(id) = id else { bail!("после --hover нужен номер узла дерева") };
                start.hover = Some(id);
            }
            other if other.starts_with('-') => {
                bail!("неизвестный параметр «{other}». Доступны: <код или файл>, stats <код или файл>, --screenshot <файл.png>, --tree, --hover <номер узла>, --take <номер узла>")
            }
            source => start.code = Some(read_code(source)?),
        }
    }
    ui::run(start)
}

/// Код билда можно передать текстом или путём к файлу с ним.
fn read_code(source: &str) -> Result<String> {
    if std::path::Path::new(source).is_file() {
        std::fs::read_to_string(source).with_context(|| format!("не удалось прочитать {source}"))
    } else {
        Ok(source.to_owned())
    }
}

fn stats(source: Option<&str>) -> Result<()> {
    let Some(source) = source else { bail!("укажи код билда или файл с кодом") };
    let code = read_code(source)?;
    let engine = Engine::start(&paths::pob_root()?, &paths::user_dir())?;
    engine.load_code(&code)?;
    let s = engine.summary()?;
    println!("{} | {} {} | уровень {} | умение: {}", s.name, s.class, s.ascendancy, s.level, s.main_skill);
    for (k, v) in &s.stats {
        println!("{k}\t{v}");
    }
    Ok(())
}
