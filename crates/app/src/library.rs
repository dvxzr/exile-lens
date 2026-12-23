//! Свои билды на диске: по файлу на билд и запись о том, какой был открыт последним.
//!
//! В файле лежит код билда и то, что нужно показать в списке, не запуская расчёт.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// Имя файла без расширения. Только латинские буквы, цифры и дефис.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub ascendancy: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub skill: String,
    #[serde(default)]
    pub dps: f64,
    /// Когда билд записан в последний раз, секунды с 1970 года. По нему список упорядочен.
    #[serde(default)]
    pub saved_at: u64,
    pub code: String,
}

pub struct Library {
    dir: PathBuf,
}

fn now() -> (u64, u32) {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (t.as_secs(), t.subsec_millis())
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Library {
    pub fn new(dir: PathBuf) -> Library {
        Library { dir }
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        safe_id(id).then(|| self.dir.join(format!("{id}.json")))
    }

    /// Номер для нового билда, которого ещё нет на диске.
    pub fn new_id(&self) -> String {
        let (secs, millis) = now();
        (0..).map(|n| format!("b-{secs}{millis:03}-{n}")).find(|id| self.file(id).is_some_and(|f| !f.exists())).unwrap_or_default()
    }

    /// Сохранённые билды, сначала недавние. Файлы, которые не читаются, пропускаются.
    pub fn list(&self) -> Vec<Saved> {
        let mut out: Vec<Saved> =
            std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|entry| read(&entry.path())).collect();
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
        out
    }

    pub fn get(&self, id: &str) -> Option<Saved> {
        read(&self.file(id)?)
    }

    /// Записывает билд и ставит ему текущее время. Сначала пишется соседний файл, потом он
    /// встаёт на место старого: оборванная запись не портит сохранённый билд.
    pub fn save(&self, build: &mut Saved) -> Result<(), String> {
        let file = self.file(&build.id).ok_or_else(|| "the build has no valid id".to_owned())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        build.saved_at = now().0.max(build.saved_at);
        let text = serde_json::to_string_pretty(build).map_err(|e| e.to_string())?;
        let part = file.with_extension("part");
        std::fs::write(&part, text).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &file).map_err(|e| e.to_string())
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let file = self.file(id).ok_or_else(|| "the build has no valid id".to_owned())?;
        std::fs::remove_file(file).map_err(|e| e.to_string())?;
        if self.last().as_deref() == Some(id) {
            self.set_last(None);
        }
        Ok(())
    }

    /// Билд, открытый последним. Его программа открывает при запуске.
    pub fn last(&self) -> Option<String> {
        let id = std::fs::read_to_string(self.dir.join("last.txt")).ok()?.trim().to_owned();
        self.file(&id).filter(|f| f.is_file()).map(|_| id)
    }

    pub fn set_last(&self, id: Option<&str>) {
        let file = self.dir.join("last.txt");
        let done = match id {
            Some(id) => std::fs::create_dir_all(&self.dir).and_then(|_| std::fs::write(&file, id)),
            None if file.exists() => std::fs::remove_file(&file),
            None => Ok(()),
        };
        if let Err(e) = done {
            eprintln!("could not remember the last build in {}: {e}", file.display());
        }
    }
}

fn read(path: &Path) -> Option<Saved> {
    if path.extension()? != "json" {
        return None;
    }
    let build: Saved = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    // Номер билда это имя его файла: запись с чужим номером внутри не принимается.
    (safe_id(&build.id) && path.file_stem()?.to_str()? == build.id).then_some(build)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("exile-lens-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn build(library: &Library, name: &str, saved_at: u64) -> Saved {
        Saved {
            id: library.new_id(),
            name: name.to_owned(),
            class: "Sorceress".into(),
            ascendancy: String::new(),
            level: 90,
            skill: "Spark".into(),
            dps: 4143.0,
            saved_at,
            code: format!("code of {name}"),
        }
    }

    #[test]
    fn builds_are_saved_listed_reopened_and_deleted() {
        let dir = temp("library");
        let library = Library::new(dir.clone());
        assert!(library.list().is_empty() && library.last().is_none(), "папки ещё нет, это не ошибка");

        // Время в будущем, чтобы порядок не зависел от часов: позже записанный стоит первым.
        let mut old = build(&library, "Искра", 4_000_000_000);
        library.save(&mut old).unwrap();
        let mut new = build(&library, "Дуга", 4_000_000_100);
        library.save(&mut new).unwrap();
        assert_ne!(old.id, new.id);
        assert_eq!(library.list().iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Дуга", "Искра"]);
        assert_eq!(library.get(&old.id).unwrap(), old);

        // Повторная запись заменяет билд, а не добавляет второй.
        old.name = "Искра, щит".into();
        old.saved_at = 4_000_000_200;
        library.save(&mut old).unwrap();
        assert_eq!(library.list().iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Искра, щит", "Дуга"]);

        library.set_last(Some(&new.id));
        assert_eq!(library.last(), Some(new.id.clone()));
        library.delete(&new.id).unwrap();
        assert!(library.last().is_none(), "удалённый билд не открывается при запуске");
        assert_eq!(library.list().len(), 1);
        assert!(library.delete(&new.id).is_err());

        // Мусор в папке и чужие номера не мешают и не читаются.
        std::fs::write(dir.join("broken.json"), "{ not json").unwrap();
        std::fs::write(dir.join("other.json"), serde_json::to_string(&old).unwrap()).unwrap();
        std::fs::write(dir.join("notes.txt"), "text").unwrap();
        assert_eq!(library.list().len(), 1);
        assert!(library.get("../outside").is_none() && library.delete("..\\\\outside").is_err());
        library.set_last(Some("missing"));
        assert!(library.last().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
