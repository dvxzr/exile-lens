//! Поиск по всему приложению: одно поле находит экран, действие, умение, вещь, узел дерева,
//! условие боя или число расчёта и сразу туда переносит.

use eframe::egui::{self, Color32, Frame, Key, Margin, Modifiers, RichText, Stroke, Vec2};
use exile_lens_engine::{ConfigOption, NodeKind, Summary};

use crate::config_view::section_key;
use crate::i18n::{Lang, Tr};
use crate::items_view::slot_key;
use crate::overview_view::OverviewData;
use crate::tree_view::TreeView;
use crate::ui::{Tab, DIM, FIELD, INK, LINE, MID, PANEL};

/// Куда ведёт найденная строка.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Tab(Tab),
    OpenCode,
    Share,
    Notes,
    Library,
    NewBuild,
    Character,
    Undo,
    Redo,
    /// Открыть вещь в этом слоте.
    Slot(String),
    /// Сделать умение основным.
    Skill(u32),
    /// Показать узел на дереве.
    Node(u32),
    /// Открыть условия боя с этим названием в поиске.
    Condition(String),
    /// Открыть «Все числа» с этим показателем в поиске.
    Number(String),
}

struct Entry {
    title: String,
    sub: String,
    /// Ключ перевода для вида находки: он стоит справа в строке.
    group: &'static str,
    hit: Hit,
    rank: u8,
}

/// Откуда поиск берёт строки. Чего ещё нет, то просто не ищется.
pub struct Sources<'a> {
    pub tr: &'a Tr,
    pub tree: Option<&'a TreeView>,
    pub overview: Option<&'a OverviewData>,
    pub conditions: &'a [ConfigOption],
    pub summary: Option<&'a Summary>,
    pub undo: bool,
    pub redo: bool,
}

/// Больше строк в окне не показываем: дальше проще уточнить запрос.
const SHOWN: usize = 14;

#[derive(Default)]
pub struct SearchView {
    pub open: bool,
    query: String,
    selected: usize,
    entries: Vec<Entry>,
    /// Для чего собран список: запрос, язык и сколько данных было доступно.
    built_for: Option<(String, Lang, usize, bool, bool)>,
    focus: bool,
    /// Выбор сдвинут клавишами: строку нужно показать в прокрутке.
    reveal: bool,
    /// Выполнить первую находку сразу. Нужно для снимков окна.
    pub go_now: bool,
}

/// Насколько хорошо строка подходит запросу: меньше значит выше в списке. `None` значит не подходит.
/// Все слова запроса должны встретиться в названии или в добавочном тексте.
pub fn rank(title: &str, extra: &str, words: &[String]) -> Option<u8> {
    if words.is_empty() {
        return Some(0);
    }
    let title = title.to_lowercase();
    let extra = extra.to_lowercase();
    if !words.iter().all(|w| title.contains(w.as_str()) || extra.contains(w.as_str())) {
        return None;
    }
    let starts_word = |w: &String| title.split(|c: char| !c.is_alphanumeric()).any(|part| part.starts_with(w.as_str()));
    Some(if title.starts_with(&words.join(" ")) {
        0
    } else if words.iter().all(starts_word) {
        1
    } else if words.iter().all(|w| title.contains(w.as_str())) {
        2
    } else {
        3
    })
}

impl SearchView {
    pub fn show(&mut self, query: &str) {
        self.open = true;
        self.query = query.to_owned();
        self.selected = 0;
        self.built_for = None;
        self.focus = true;
    }

    /// Список собран для текущего запроса и в нём учтены условия боя. Нужно для снимков окна.
    pub fn settled(&self, conditions_ready: bool) -> bool {
        !self.open || (conditions_ready && self.built_for.is_some() && !self.go_now)
    }

    fn build(&mut self, src: &Sources) {
        let tr = src.tr;
        let key = (self.query.clone(), tr.lang, src.conditions.len(), src.tree.is_some(), src.overview.is_some());
        if self.built_for.as_ref() == Some(&key) {
            return;
        }
        self.built_for = Some(key);
        let words: Vec<String> = self.query.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let mut out: Vec<Entry> = Vec::new();

        for (tab, name) in [
            (Tab::Overview, "tab.overview"),
            (Tab::Tree, "tab.tree"),
            (Tab::Items, "tab.items"),
            (Tab::Skills, "tab.skills"),
            (Tab::Damage, "tab.damage"),
            (Tab::Conditions, "tab.conditions"),
            (Tab::Compare, "tab.compare"),
            (Tab::Numbers, "menu.numbers"),
        ] {
            if let Some(rank) = rank(tr.t(name), "", &words) {
                out.push(Entry { title: tr.t(name).to_owned(), sub: String::new(), group: "search.g_screen", hit: Hit::Tab(tab), rank });
            }
        }
        let actions = [
            (true, "import.open", Hit::OpenCode),
            (true, "share.title", Hit::Share),
            (true, "notes.title", Hit::Notes),
            (true, "lib.title", Hit::Library),
            (true, "char.new", Hit::NewBuild),
            (true, "char.edit", Hit::Character),
            (src.undo, "undo.do", Hit::Undo),
            (src.redo, "redo.do", Hit::Redo),
        ];
        for (possible, name, hit) in actions {
            if let Some(rank) = rank(tr.t(name), "", &words).filter(|_| possible) {
                out.push(Entry { title: tr.t(name).to_owned(), sub: String::new(), group: "search.g_action", hit, rank });
            }
        }
        // Без запроса показываем только экраны и действия: остального слишком много.
        if words.is_empty() {
            self.entries = out;
            return;
        }

        if let Some(data) = src.overview {
            for skill in &data.overview.skills {
                let title = tr.name(&skill.name).to_owned();
                if let Some(rank) = rank(&title, &skill.name, &words) {
                    let (sub, hit) = if skill.main {
                        (tr.t("search.is_main"), Hit::Tab(Tab::Damage))
                    } else {
                        (tr.t("search.make_main"), Hit::Skill(skill.index))
                    };
                    out.push(Entry { title, sub: sub.to_owned(), group: "search.g_skill", hit, rank });
                }
            }
            for item in data.slots.iter().filter_map(|s| s.item.as_ref()) {
                let title = tr.name(&item.name).to_owned();
                let slot = tr.t(slot_key(&item.slot));
                let base = tr.name(&item.base);
                let extra = format!("{} {} {slot} {base} {}", item.name, item.base, item.kind);
                if let Some(rank) = rank(&title, &extra, &words) {
                    out.push(Entry { title, sub: format!("{slot}, {base}"), group: "tab.items", hit: Hit::Slot(item.slot.clone()), rank });
                }
            }
        }

        if let Some(tree) = src.tree {
            let mut nodes: Vec<Entry> = Vec::new();
            for node in tree.matches(&words) {
                let title = tr.node(node.id, node.name).to_owned();
                // Название узла важнее его свойств, а значимые узлы важнее малых.
                let small = !matches!(node.kind, NodeKind::Notable | NodeKind::Keystone) as u8;
                let rank = rank(&title, node.name, &words).unwrap_or(3) + small;
                let mut sub = node.stats.first().map(|line| tr.stat(line)).unwrap_or_default();
                if node.taken {
                    sub = if sub.is_empty() { tr.t("search.taken").to_owned() } else { format!("{sub} · {}", tr.t("search.taken")) };
                }
                // Малые узлы с одним названием и свойством повторяются десятки раз: хватит одного.
                if !nodes.iter().any(|e| e.title == title && e.sub == sub) {
                    nodes.push(Entry { title, sub, group: "tab.tree", hit: Hit::Node(node.id), rank });
                }
            }
            nodes.sort_by_key(|e| e.rank);
            out.extend(nodes.into_iter().take(8));
        }

        let mut conditions: Vec<Entry> = Vec::new();
        for option in src.conditions {
            let section = section_key(&option.section).map_or(option.section.as_str(), |k| tr.t(k));
            if let Some(rank) = rank(&option.label, "", &words) {
                let hit = Hit::Condition(option.label.clone());
                conditions.push(Entry { title: option.label.clone(), sub: section.to_owned(), group: "tab.conditions", hit, rank });
            }
        }
        conditions.sort_by_key(|e| e.rank);
        out.extend(conditions.into_iter().take(6));

        if let Some(summary) = src.summary {
            let mut numbers: Vec<Entry> = Vec::new();
            for (name, value) in summary.stats.iter().filter(|(_, v)| **v != 0.0) {
                // Числа стоят ниже всего остального: это сырые названия из расчёта.
                if let Some(rank) = rank(name, "", &words) {
                    let sub = tr.num(*value, if value.fract() == 0.0 { 0 } else { 2 });
                    numbers.push(Entry { title: name.clone(), sub, group: "tab.numbers", hit: Hit::Number(name.clone()), rank: rank + 1 });
                }
            }
            numbers.sort_by_key(|e| (e.rank, e.title.len()));
            out.extend(numbers.into_iter().take(5));
        }

        out.sort_by_key(|e| e.rank);
        out.truncate(SHOWN);
        self.entries = out;
    }

    /// Рисует окно поиска. Возвращает находку, которую выбрали.
    pub fn ui(&mut self, ctx: &egui::Context, src: &Sources) -> Option<Hit> {
        if !self.open {
            return None;
        }
        self.build(src);
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        let tr = src.tr;
        let mut chosen: Option<usize> = None;
        if std::mem::take(&mut self.go_now) && !self.entries.is_empty() {
            chosen = Some(0);
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(14));
        let modal = egui::Modal::new(egui::Id::unique("search")).frame(frame).show(ctx, |ui| {
            ui.set_width(600.0);
            // Стрелки двигают выбор, а не курсор в поле: забираем их до поля ввода.
            let (down, up, enter) = ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::Enter),
                )
            });
            if down && self.selected + 1 < self.entries.len() {
                self.selected += 1;
                self.reveal = true;
            }
            if up && self.selected > 0 {
                self.selected -= 1;
                self.reveal = true;
            }
            if enter && !self.entries.is_empty() {
                chosen = Some(self.selected);
            }
            let before = self.query.clone();
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(tr.t("search.hint"))
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::proportional(17.0))
                    .background_color(FIELD)
                    .margin(Margin::symmetric(12, 9)),
            );
            if std::mem::take(&mut self.focus) {
                edit.request_focus();
            }
            if self.query != before {
                self.selected = 0;
            }
            ui.add_space(8.0);
            if self.entries.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(tr.t("search.nothing")).color(DIM));
                ui.add_space(6.0);
            }
            egui::ScrollArea::vertical().max_height(470.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, entry) in self.entries.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), egui::Sense::click());
                    let selected = i == self.selected;
                    if selected || response.hovered() {
                        let fill = if selected { Color32::from_rgb(0x26, 0x26, 0x29) } else { Color32::from_rgb(0x1a, 0x1a, 0x1c) };
                        ui.painter().rect_filled(rect, 8.0, fill);
                    }
                    if selected && self.reveal {
                        response.scroll_to_me(None);
                    }
                    let painter = ui.painter_at(rect);
                    let group = painter.text(
                        rect.right_center() - Vec2::new(12.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        tr.t(entry.group),
                        egui::FontId::proportional(13.0),
                        DIM,
                    );
                    // Длинные строки обрезаются по правому краю, не доходя до вида находки.
                    let painter =
                        painter.with_clip_rect(egui::Rect::from_min_max(rect.min, egui::pos2(group.left() - 12.0, rect.bottom())));
                    let left = rect.left() + 12.0;
                    if entry.sub.is_empty() {
                        painter.text(
                            egui::pos2(left, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &entry.title,
                            egui::FontId::proportional(15.0),
                            INK,
                        );
                    } else {
                        painter.text(
                            egui::pos2(left, rect.top() + 12.0),
                            egui::Align2::LEFT_CENTER,
                            &entry.title,
                            egui::FontId::proportional(15.0),
                            INK,
                        );
                        painter.text(
                            egui::pos2(left, rect.top() + 30.0),
                            egui::Align2::LEFT_CENTER,
                            &entry.sub,
                            egui::FontId::proportional(12.5),
                            MID,
                        );
                    }
                    if response.clicked() {
                        chosen = Some(i);
                    }
                }
            });
            self.reveal = false;
            ui.add_space(8.0);
            ui.label(RichText::new(tr.t("search.keys")).size(12.5).color(DIM));
        });
        if modal.should_close() {
            self.open = false;
        }
        let hit = chosen.and_then(|i| self.entries.get(i)).map(|e| e.hit.clone());
        if hit.is_some() {
            self.open = false;
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::rank;

    fn words(query: &str) -> Vec<String> {
        query.to_lowercase().split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn closer_matches_rank_higher() {
        assert_eq!(rank("Storm Song", "", &words("storm")), Some(0));
        assert_eq!(rank("Storm Song", "", &words("song")), Some(1));
        assert_eq!(rank("Storm Song", "", &words("so st")), Some(1));
        assert_eq!(rank("Storm Song", "", &words("orm")), Some(2));
        assert_eq!(rank("Storm Song", "Siphoning Wand", &words("wand")), Some(3));
        assert_eq!(rank("Storm Song", "Siphoning Wand", &words("song wand")), Some(3));
        assert_eq!(rank("Storm Song", "Siphoning Wand", &words("ring")), None);
        assert_eq!(rank("Storm Song", "", &words("song ring")), None);
        assert_eq!(rank("Сфера бурь", "Orb of Storms", &words("СФЕРА")), Some(0));
        assert_eq!(rank("Anything", "", &words("")), Some(0));
    }
}
