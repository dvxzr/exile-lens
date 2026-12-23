//! Тексты из данных игры на выбранном языке: свойства, названия вещей, камней, классов и узлов дерева.
//!
//! Движок PoB отдаёт всё по-английски. Словари из `assets/gamedata` (их собирает
//! `tools/fetch_gamedata.py` из выгрузки RePoE) сопоставляют английскую строку без чисел
//! с переводом, в который подставляются те же числа. Чего в словаре нет, остаётся английским.

use std::collections::HashMap;
use std::io::Read;

use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct GameText {
    /// Английское свойство без чисел → «порядок чисел|перевод с {0}, {1}».
    stats: HashMap<String, String>,
    /// Английское название → перевод.
    names: HashMap<String, String>,
    /// Номер узла дерева → название.
    nodes: HashMap<String, String>,
}

impl GameText {
    /// Читает словарь из сжатого JSON. Испорченный словарь не должен ронять программу: тогда всё останется английским.
    pub fn load(packed: &[u8]) -> GameText {
        let mut text = String::new();
        if flate2::read::GzDecoder::new(packed).read_to_string(&mut text).is_err() {
            return GameText::default();
        }
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn name<'a>(&'a self, english: &'a str) -> &'a str {
        self.names.get(english).map_or(english, String::as_str)
    }

    pub fn node<'a>(&'a self, id: u32, english: &'a str) -> &'a str {
        self.nodes.get(&id.to_string()).map_or_else(|| self.name(english), String::as_str)
    }

    /// Переводит строку свойства, сохраняя её числа. Незнакомая строка возвращается как есть.
    pub fn stat(&self, line: &str) -> String {
        let (key, tokens) = scan(line.trim());
        let Some(entry) = self.stats.get(&key) else { return line.to_owned() };
        let Some((slots, template)) = entry.split_once('|') else { return line.to_owned() };
        if slots.chars().count() != tokens.len() {
            return line.to_owned();
        }
        let mut out = template.to_owned();
        for (slot, token) in slots.chars().zip(&tokens) {
            // «L» это число, вписанное в сам текст свойства: в переводе оно уже стоит.
            if slot != 'L' {
                out = out.replace(&format!("{{{slot}}}"), token);
            }
        }
        out
    }
}

/// Заменяет числа на `#`. Возвращает текст без чисел строчными буквами и сами числа, как они написаны.
///
/// Разбор обязан совпадать с функцией `scan` в `tools/fetch_gamedata.py`: по нему строятся ключи словаря.
/// Число это цифры с необязательной дробной частью либо диапазон `(1-2)`. Знак входит в число,
/// если стоит в начале текста или после пробела.
pub fn scan(text: &str) -> (String, Vec<String>) {
    let c: Vec<char> = text.chars().collect();
    let n = c.len();
    let digit = |j: usize| j < n && c[j].is_ascii_digit();
    let number = |j: usize| {
        let mut k = j;
        while digit(k) {
            k += 1;
        }
        if k + 1 < n && c[k] == '.' && digit(k + 1) {
            k += 1;
            while digit(k) {
                k += 1;
            }
        }
        k
    };
    let value = |j: usize| {
        if digit(j) {
            return number(j);
        }
        if j < n && c[j] == '(' && digit(j + 1) {
            let a = number(j + 1);
            if a < n && c[a] == '-' && digit(a + 1) {
                let b = number(a + 1);
                if b < n && c[b] == ')' {
                    return b + 1;
                }
            }
        }
        j
    };
    let (mut out, mut tokens, mut i) = (String::new(), Vec::new(), 0);
    while i < n {
        let signed = (c[i] == '+' || c[i] == '-') && (i == 0 || c[i - 1] == ' ');
        let start = if signed { i + 1 } else { i };
        let end = value(start);
        if end > start {
            tokens.push(c[i..end].iter().collect());
            out.push('#');
            i = end;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    (out.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "), tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, Tr};

    #[test]
    fn numbers_are_cut_out_the_same_way_as_in_the_builder() {
        let (key, tokens) = scan("Adds (1-4) to (8-12) Physical Damage to Attacks");
        assert_eq!(key, "adds # to # physical damage to attacks");
        assert_eq!(tokens, ["(1-4)", "(8-12)"]);
        assert_eq!(scan("+118 to maximum Mana"), ("# to maximum mana".into(), vec!["+118".into()]));
        assert_eq!(scan("Regenerate 2.5 Life per second").1, ["2.5"]);
        assert_eq!(scan("Non-Channelling Skills cost -3 Mana"), ("non-channelling skills cost # mana".into(), vec!["-3".into()]));
        assert_eq!(scan("Cannot be Frozen").1.len(), 0);
    }

    #[test]
    fn russian_uses_the_game_wording_and_keeps_the_numbers() {
        let tr = Tr::new(Lang::Ru);
        assert_eq!(tr.stat("82% increased Spell Damage"), "82% увеличение урона от чар");
        assert_eq!(tr.stat("+118 to maximum Mana"), "+118 к максимуму маны");
        assert_eq!(tr.stat("Gain 22% of Damage as Extra Lightning Damage"), "Наносит 22% урона в виде дополнительного урона от молнии");
        assert_eq!(tr.stat("(52-57)% more Spell Damage"), "На (52-57)% больше урона от чар");
        assert_eq!(tr.stat("Adds (1-4) to (8-12) Physical Damage to Attacks"), "Добавляет от (1-4) до (8-12) физического урона к атакам");
        assert_eq!(tr.stat("Some text the game does not have"), "Some text the game does not have");
        assert_eq!(tr.name("Siphoning Wand"), "Переливающий жезл");
        assert_eq!(tr.name("Spark"), "Искра");
        assert_eq!(tr.name("Sorceress"), "Чародейка");
        assert_eq!(tr.node(64046, "Principal Infusion"), "Глубокое насыщение");
    }

    #[test]
    fn languages_without_game_data_stay_english() {
        for lang in [Lang::En, Lang::Uk, Lang::ZhCn] {
            let tr = Tr::new(lang);
            assert_eq!(tr.stat("82% increased Spell Damage"), "82% increased Spell Damage");
            assert_eq!(tr.name("Spark"), "Spark");
        }
    }

    #[test]
    fn every_game_language_has_a_working_dictionary() {
        for lang in [Lang::Fr, Lang::De, Lang::Es, Lang::Pt, Lang::Ja, Lang::Ko, Lang::Th, Lang::ZhTw] {
            let tr = Tr::new(lang);
            let line = tr.stat("82% increased Spell Damage");
            assert!(line != "82% increased Spell Damage" && line.contains("82"), "{}: {line}", lang.code());
            assert_ne!(tr.name("Spark"), "Spark", "{}", lang.code());
        }
    }
}
