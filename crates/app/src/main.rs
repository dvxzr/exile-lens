//! Exile Lens: планировщик билдов Path of Exile 2.
//!
//! Запуск без параметров открывает окно. Ещё есть:
//! * `exile-lens <код или файл>` открывает окно сразу с этим билдом;
//! * `exile-lens stats <код или файл>` печатает итоги расчёта и выходит;
//! * `exile-lens --screenshot <файл.png> [код или файл]` сохраняет снимок окна и выходит.

mod paths;
mod ui;
mod worker;

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use exile_lens_engine::Engine;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("stats") => stats(args.get(1).map(String::as_str)),
        Some("--screenshot") => {
            let Some(path) = args.get(1) else { bail!("после --screenshot нужен путь к файлу .png") };
            // Движок меняет текущую папку, поэтому путь делаем полным заранее.
            let code = args.get(2).map(|s| read_code(s)).transpose()?;
            ui::run(Some(std::path::absolute(PathBuf::from(path))?), code)
        }
        Some(source) if !source.starts_with('-') => ui::run(None, Some(read_code(source)?)),
        Some(other) => {
            bail!("неизвестный параметр «{other}». Доступны: <код или файл>, stats <код или файл>, --screenshot <файл.png> [код или файл]")
        }
        None => ui::run(None, None),
    }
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
