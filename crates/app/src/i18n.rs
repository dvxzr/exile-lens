//! Языки интерфейса. По умолчанию английский; есть украинский, русский и все языки самой игры.
//!
//! Тексты лежат в `assets/lang/<код>.txt` строками `ключ = текст`. Если перевода нет,
//! берётся английский. Названия из данных игры (узлы, умения, показатели расчёта)
//! приходят из Path of Building и пока остаются английскими.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::gamedata::GameText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Uk,
    Ru,
    Fr,
    De,
    Es,
    Pt,
    Ja,
    Ko,
    Th,
    ZhCn,
    ZhTw,
}

impl Lang {
    pub const ALL: [Lang; 12] =
        [Lang::En, Lang::Uk, Lang::Ru, Lang::Fr, Lang::De, Lang::Es, Lang::Pt, Lang::Ja, Lang::Ko, Lang::Th, Lang::ZhCn, Lang::ZhTw];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Uk => "uk",
            Lang::Ru => "ru",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::Es => "es",
            Lang::Pt => "pt",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Th => "th",
            Lang::ZhCn => "zh-cn",
            Lang::ZhTw => "zh-tw",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.trim().to_lowercase();
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    /// Название языка на нём самом, так его ищут в списке.
    pub fn native(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Uk => "Українська",
            Lang::Ru => "Русский",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Pt => "Português (Brasil)",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Th => "ไทย",
            Lang::ZhCn => "简体中文",
            Lang::ZhTw => "繁體中文",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Lang::En => include_str!("../assets/lang/en.txt"),
            Lang::Uk => include_str!("../assets/lang/uk.txt"),
            Lang::Ru => include_str!("../assets/lang/ru.txt"),
            Lang::Fr => include_str!("../assets/lang/fr.txt"),
            Lang::De => include_str!("../assets/lang/de.txt"),
            Lang::Es => include_str!("../assets/lang/es.txt"),
            Lang::Pt => include_str!("../assets/lang/pt.txt"),
            Lang::Ja => include_str!("../assets/lang/ja.txt"),
            Lang::Ko => include_str!("../assets/lang/ko.txt"),
            Lang::Th => include_str!("../assets/lang/th.txt"),
            Lang::ZhCn => include_str!("../assets/lang/zh-cn.txt"),
            Lang::ZhTw => include_str!("../assets/lang/zh-tw.txt"),
        }
    }

    /// Словарь игровых текстов. У английского, украинского и упрощённого китайского его нет:
    /// украинского нет в игре, а упрощённый китайский выходит отдельным изданием без открытых данных.
    fn game_data(self) -> Option<&'static [u8]> {
        Some(match self {
            Lang::Ru => include_bytes!("../assets/gamedata/ru.json.gz"),
            Lang::Fr => include_bytes!("../assets/gamedata/fr.json.gz"),
            Lang::De => include_bytes!("../assets/gamedata/de.json.gz"),
            Lang::Es => include_bytes!("../assets/gamedata/es.json.gz"),
            Lang::Pt => include_bytes!("../assets/gamedata/pt.json.gz"),
            Lang::Ja => include_bytes!("../assets/gamedata/ja.json.gz"),
            Lang::Ko => include_bytes!("../assets/gamedata/ko.json.gz"),
            Lang::Th => include_bytes!("../assets/gamedata/th.json.gz"),
            Lang::ZhTw => include_bytes!("../assets/gamedata/zh-tw.json.gz"),
            Lang::En | Lang::Uk | Lang::ZhCn => return None,
        })
    }

    /// Разделители разрядов и дробной части, принятые в языке. Разряды делит узкий неразрывный пробел:
    /// обычный пробел между цифрами одной ширины выглядит дырой.
    fn separators(self) -> (&'static str, &'static str) {
        match self {
            Lang::Uk | Lang::Ru | Lang::Fr => ("\u{202f}", ","),
            Lang::De | Lang::Es | Lang::Pt => (".", ","),
            _ => (",", "."),
        }
    }
}

fn parse(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// Тексты выбранного языка.
pub struct Tr {
    pub lang: Lang,
    map: HashMap<&'static str, &'static str>,
    english: HashMap<&'static str, &'static str>,
    game: Option<GameText>,
}

impl Tr {
    pub fn new(lang: Lang) -> Tr {
        Tr { lang, map: parse(lang.source()), english: parse(Lang::En.source()), game: lang.game_data().map(GameText::load) }
    }

    /// Текст по ключу. Неизвестный ключ возвращается как есть, чтобы пропуск было видно.
    pub fn t<'a>(&self, key: &'a str) -> &'a str
    where
        'static: 'a,
    {
        self.map.get(key).or_else(|| self.english.get(key)).copied().unwrap_or(key)
    }

    /// Строка свойства из данных игры на выбранном языке, с теми же числами.
    pub fn stat(&self, line: &str) -> String {
        self.game.as_ref().map_or_else(|| line.to_owned(), |g| g.stat(line))
    }

    /// Название из данных игры: база вещи, камень, класс.
    pub fn name<'a>(&'a self, english: &'a str) -> &'a str {
        self.game.as_ref().map_or(english, |g| g.name(english))
    }

    /// Название узла дерева по его номеру.
    pub fn node<'a>(&'a self, id: u32, english: &'a str) -> &'a str {
        self.game.as_ref().map_or(english, |g| g.node(id, english))
    }

    /// Текст с подстановками вида `{имя}`.
    pub fn f(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.t(key).to_owned();
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// «3 очка», «1 point», «5ポイント»: число с правильной формой слова.
    pub fn points(&self, n: usize) -> String {
        let form = match self.lang {
            Lang::Uk | Lang::Ru => match (n % 10, n % 100) {
                (1, x) if x != 11 => "one",
                (2..=4, x) if !(12..=14).contains(&x) => "few",
                _ => "many",
            },
            Lang::Fr | Lang::Pt if n <= 1 => "one",
            Lang::En | Lang::De | Lang::Es | Lang::Fr | Lang::Pt if n == 1 => "one",
            _ => "many",
        };
        self.f(&format!("points.{form}"), &[("n", &n.to_string())])
    }

    /// Число так, как его пишут в этом языке.
    pub fn num(&self, v: f64, decimals: usize) -> String {
        let (group, point) = self.lang.separators();
        let text = format!("{:.*}", decimals, v.abs());
        let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
        let mut out = String::new();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                out.push_str(group);
            }
            out.push(c);
        }
        let zero = int.chars().all(|c| c == '0') && frac.chars().all(|c| c == '0');
        let sign = if v < 0.0 && !zero { "−" } else { "" };
        if frac.is_empty() {
            format!("{sign}{out}")
        } else {
            format!("{sign}{out}{point}{frac}")
        }
    }
}

fn settings_file() -> PathBuf {
    crate::paths::data_dir().join("settings.txt")
}

/// Язык, выбранный в прошлый раз. Если выбора не было, английский.
pub fn saved_lang() -> Lang {
    std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| text.lines().find_map(|l| l.strip_prefix("lang=").and_then(Lang::from_code)))
        .unwrap_or(Lang::En)
}

pub fn save_lang(lang: Lang) {
    let file = settings_file();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&file, format!("lang={}\n", lang.code())) {
        eprintln!("could not save settings to {}: {e}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(text: &str) -> Vec<&str> {
        let mut found: Vec<&str> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect();
        found.sort();
        found
    }

    #[test]
    fn every_language_has_every_text_with_the_same_holes() {
        let english = parse(Lang::En.source());
        assert!(english.len() >= 90);
        for lang in Lang::ALL {
            let map = parse(lang.source());
            for (key, text) in &english {
                let other = map.get(key).unwrap_or_else(|| panic!("{}: нет текста {key}", lang.code()));
                assert_eq!(holes(other), holes(text), "{}: в {key} другие подстановки", lang.code());
            }
            assert_eq!(map.len(), english.len(), "{}: есть лишние тексты", lang.code());
        }
    }

    #[test]
    fn english_is_the_fallback_and_codes_round_trip() {
        assert_eq!(Tr::new(Lang::En).t("tab.tree"), "Tree");
        assert_eq!(Tr::new(Lang::Ru).t("tab.tree"), "Дерево");
        assert_eq!(Tr::new(Lang::Ru).t("no.such.key"), "no.such.key");
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("xx"), None);
    }

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(Tr::new(Lang::En).num(5319.4, 0), "5,319");
        assert_eq!(Tr::new(Lang::En).num(14.94, 1), "14.9");
        assert_eq!(Tr::new(Lang::Ru).num(1234567.0, 0), "1\u{202f}234\u{202f}567");
        assert_eq!(Tr::new(Lang::Uk).num(14.94, 1), "14,9");
        assert_eq!(Tr::new(Lang::De).num(5319.46, 1), "5.319,5");
        assert_eq!(Tr::new(Lang::Ru).num(-12.0, 0), "−12");
        assert_eq!(Tr::new(Lang::En).num(-0.001, 2), "0.00");
    }

    #[test]
    fn points_use_the_right_word_form() {
        let ru = Tr::new(Lang::Ru);
        assert_eq!(
            [ru.points(1), ru.points(3), ru.points(8), ru.points(11), ru.points(21)],
            ["1 очко", "3 очка", "8 очков", "11 очков", "21 очко"]
        );
        let uk = Tr::new(Lang::Uk);
        assert_eq!([uk.points(1), uk.points(2), uk.points(5)], ["1 очко", "2 очки", "5 очок"]);
        let en = Tr::new(Lang::En);
        assert_eq!([en.points(1), en.points(2)], ["1 point", "2 points"]);
        assert_eq!(Tr::new(Lang::Ja).points(3), "3ポイント");
    }
}
