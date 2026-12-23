//! Выполняет файл с кодом на Lua внутри движка с загруженным примером и печатает результат.
//! Нужен, чтобы посмотреть, что лежит в данных Path of Building: `cargo run --example lua -- файл.lua`.
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let file = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("give a path to a .lua file"))?;
    let chunk = std::fs::read_to_string(std::path::absolute(file)?)?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let engine = exile_lens_engine::Engine::start(&root.join("vendor/PathOfBuilding-PoE2"), &root.join("target/test-pob-user"))?;
    engine.load_demo()?;
    println!("{}", engine.eval_text(&chunk)?);
    Ok(())
}
