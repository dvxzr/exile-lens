//! Где лежат исходники Path of Building и куда писать свои данные.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

const POB: &str = "vendor/PathOfBuilding-PoE2";

/// Папка с Path of Building 2. Сначала переменная `EXILE_LENS_POB`, потом поиск
/// вверх от программы и от текущей папки.
pub fn pob_root() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("EXILE_LENS_POB") {
        return Ok(PathBuf::from(p));
    }
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.push(exe);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in &starts {
        for dir in start.ancestors() {
            if has_pob(&dir.join(POB)) {
                return Ok(dir.join(POB));
            }
        }
    }
    bail!("Path of Building 2 was not found. Download it with \"git submodule update --init\" in the project folder or set its path in EXILE_LENS_POB")
}

fn has_pob(dir: &Path) -> bool {
    dir.join("src/Launch.lua").is_file()
}

/// Папка с данными программы: настройки и то, что пишет движок.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Exile Lens")
}

/// Папка для настроек, которые пишет движок.
pub fn user_dir() -> PathBuf {
    data_dir().join("pob")
}
