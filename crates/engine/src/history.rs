//! Отмена изменений билда. Перед изменением берётся снимок билда, отмена загружает его обратно.

use anyhow::Result;

use crate::Engine;

/// Билд целиком в один момент: его XML и имя, которого в XML нет.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    xml: String,
    name: String,
}

impl Engine {
    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok(Snapshot { xml: self.export_xml()?, name: self.summary()?.name })
    }

    pub fn restore(&self, snapshot: &Snapshot) -> Result<()> {
        self.load_xml(&snapshot.xml, &snapshot.name)
    }
}

/// Сколько шагов помнит история. Снимок весит десятки килобайт, так что запас дешёвый.
const LIMIT: usize = 100;

type Steps = Vec<(Snapshot, &'static str)>;

/// Шаги назад и вперёд. У каждого шага есть вид изменения: по нему окно подписывает кнопку.
#[derive(Default)]
pub struct History {
    undo: Steps,
    redo: Steps,
}

impl History {
    /// Открыт другой билд: старые шаги к нему не относятся.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Запоминает изменение, если билд после него стал другим. `before` это снимок до изменения.
    pub fn record(&mut self, engine: &Engine, before: Snapshot, kind: &'static str) -> Result<bool> {
        if engine.snapshot()? == before {
            return Ok(false);
        }
        self.undo.push((before, kind));
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        Ok(true)
    }

    /// Отменяет последнее изменение. `false` значит, что отменять нечего.
    pub fn undo(&mut self, engine: &Engine) -> Result<bool> {
        step(engine, &mut self.undo, &mut self.redo)
    }

    /// Возвращает последнее отменённое изменение.
    pub fn redo(&mut self, engine: &Engine) -> Result<bool> {
        step(engine, &mut self.redo, &mut self.undo)
    }

    /// Вид изменения, которое отменит следующий шаг назад.
    pub fn undo_kind(&self) -> Option<&'static str> {
        self.undo.last().map(|s| s.1)
    }

    pub fn redo_kind(&self) -> Option<&'static str> {
        self.redo.last().map(|s| s.1)
    }
}

fn step(engine: &Engine, from: &mut Steps, to: &mut Steps) -> Result<bool> {
    let Some((target, kind)) = from.pop() else { return Ok(false) };
    let now = match engine.snapshot() {
        Ok(now) => now,
        Err(e) => {
            from.push((target, kind));
            return Err(e);
        }
    };
    if let Err(e) = engine.restore(&target) {
        // Снимок мог загрузиться наполовину: возвращаем билд, который был.
        let _ = engine.restore(&now);
        from.push((target, kind));
        return Err(e);
    }
    to.push((now, kind));
    Ok(true)
}
