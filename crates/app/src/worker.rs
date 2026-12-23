//! Движок живёт в своём потоке, чтобы окно не замирало, пока он считает.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use exile_lens_engine::{
    build_icon_sheets, class_art, decode_code, AttrOptions, Classes, CodeError, Comparison, ConfigOptions, CraftBase, CraftPick, Crafted,
    DamageBreakdown, Engine, History, IconRef, IconSheet, ItemDetail, NodePreview, Overview, Skills, SlotInfo, Suggestions, Summary,
    SupportOption, Tree, TreeState,
};

pub enum Cmd {
    /// Билд-пример: чародейка 90 уровня с «Искрой».
    Demo,
    LoadCode(String),
    /// Новый пустой билд: класс, восхождение, уровень.
    NewCharacter(u32, u32, u32),
    /// Классы игры и то, что выбрано у открытого билда.
    Classes,
    /// Изменить восхождение и уровень открытого билда.
    SetCharacter(u32, u32),
    /// Открыть сохранённый билд: код и имя.
    LoadNamed(String, String),
    /// Дать билду имя. Пример после этого становится своим билдом.
    Rename(String),
    /// Посмотреть чужой билд из кода. Свой билд откладывается и ждёт возврата.
    View(String),
    /// Вернуть свой билд после просмотра чужого.
    Return,
    /// Характеристика для новых узлов дерева: 1 сила, 2 ловкость, 3 интеллект.
    AttrDefault(u8),
    /// Варианты взятого узла характеристики.
    AttrOptions(u32),
    /// Выбрать вариант узла характеристики: узел и номер варианта.
    SetAttr(u32, u32),
    /// Поставить одну характеристику всем взятым узлам характеристик.
    SetAttrAll(u8),
    /// Записать заметки к билду.
    SetNotes(String),
    /// Группы камней; внутри номер группы, для которой нужны подробности.
    Skills(Option<u32>),
    /// Подобрать камни поддержки для группы.
    SupportOptions(u32),
    /// Названия всех активных умений.
    ActiveSkills,
    AddSupport(u32, String),
    /// Убрать камень: группа и место в ней.
    RemoveGem(u32, u32),
    /// Уровень камня: группа, место и уровень.
    GemLevel(u32, u32, u32),
    /// Качество камня: группа, место и качество.
    GemQuality(u32, u32, u32),
    /// Включить или выключить камень: группа, место и состояние.
    GemEnabled(u32, u32, bool),
    AddSkill(String),
    RemoveGroup(u32),
    /// Код текущего билда, чтобы поделиться им.
    ExportCode,
    /// Отменить последнее изменение билда.
    Undo,
    /// Вернуть отменённое изменение.
    Redo,
    /// Взять узел дерева или убрать его.
    Toggle(u32),
    /// Посчитать, что изменит клик по узлу.
    Preview(u32),
    /// Слоты снаряжения с вкладом каждой вещи.
    Slots,
    /// Карточка вещи в слоте.
    Item(String),
    /// Примерка вещи из текста: слот и текст.
    TryItem(String, String),
    /// Надеть вещь из текста: слот и текст.
    Equip(String, String),
    /// Разбор урона основного умения.
    Damage,
    /// Сравнить с билдом из кода.
    Compare(String),
    /// Забрать часть сравнённого билда: слот вещи, `tree`, `skills`, `config` или `all`.
    Take(String),
    /// Карточки открытых в сравнении вещей: слот своей и слот чужой.
    CompareCards(Option<String>, Option<String>),
    /// Прочитать условия боя.
    Config,
    /// Обзор билда: анализ, разбор урона и снаряжение одним ответом.
    Overview,
    /// Сделать умение основным.
    MainSkill(u32),
    /// Подобрать, что усилит основное умение.
    Suggest,
    /// Базы вещей для слота.
    CraftBases(String),
    /// Собрать вещь: слот, база и выбранные свойства.
    Craft(String, String, Vec<CraftPick>),
    /// Заполнить вещь свойствами по урону: слот и база.
    CraftFill(String, String),
    /// Поменять настройку: имя и значение.
    SetConfig(String, serde_json::Value),
}

/// Дерево вместе с картинками узлов. Приходит после загрузки билда.
pub struct TreeBundle {
    pub tree: Tree,
    pub sheets: Vec<IconSheet>,
    pub icons: HashMap<u32, IconRef>,
}

pub enum Reply {
    /// Билд загружен или изменён. `demo` задан только для заново загруженного билда.
    Build {
        summary: Summary,
        state: TreeState,
        demo: Option<bool>,
    },
    Tree(Box<TreeBundle>),
    /// Чей билд сейчас открыт: код чужого при просмотре или ничего, когда открыт свой. Приходит перед `Build`.
    Viewing(Option<String>),
    /// Что отменит шаг назад и что вернёт шаг вперёд: виды изменений. Приходит после каждого изменения.
    History(Option<&'static str>, Option<&'static str>),
    Slots(Vec<SlotInfo>),
    Item(ItemDetail),
    Trial(ItemDetail),
    Damage(Box<DamageBreakdown>),
    /// `art_coming` говорит, что следом придёт картина класса другого билда.
    Compared(Box<Comparison>, bool),
    OtherArt(u32, u32, Vec<u8>),
    CompareCards(Option<ItemDetail>, Option<ItemDetail>),
    Config(Box<ConfigOptions>),
    /// `art_coming` говорит, что следом придёт новая картина класса.
    Overview {
        overview: Box<Overview>,
        damage: Box<DamageBreakdown>,
        slots: Vec<SlotInfo>,
        art_coming: bool,
    },
    /// Картина класса: ширина, высота и точки RGBA. Приходит, когда класс сменился.
    Art(u32, u32, Vec<u8>),
    Suggestions(Box<Suggestions>),
    AttrOptions(Box<AttrOptions>),
    /// Код текущего билда.
    Code(String),
    Skills(Box<Skills>),
    Classes(Box<Classes>),
    SupportOptions(u32, Vec<SupportOption>),
    ActiveSkills(Vec<String>),
    /// Добавлена группа с новым умением: её номер.
    SkillAdded(u32),
    /// Билд получил имя.
    Renamed(String),
    /// Свой билд изменился: его код для сохранения на диск. При просмотре чужого билда не приходит.
    Changed(String),
    /// Заметки записаны: их текст, как его теперь хранит билд.
    Notes(String),
    CraftBases(String, Vec<CraftBase>),
    Crafted {
        slot: String,
        crafted: Box<Crafted>,
        trial: Box<ItemDetail>,
    },
    CraftFilled(String, Vec<CraftPick>),
    /// Сравнить не удалось.
    CompareFailed(Failure),
    Preview {
        id: u32,
        preview: NodePreview,
    },
    Failed(Failure),
}

/// Ошибка для показа. Если причина известна, у неё есть ключ перевода, иначе только описание.
pub struct Failure {
    pub key: Option<&'static str>,
    pub detail: String,
}

fn failure(e: anyhow::Error) -> Failure {
    let key = e.downcast_ref::<CodeError>().map(|c| match c {
        CodeError::Empty => "err.code_empty",
        CodeError::NotACode => "err.code_not",
        CodeError::Damaged => "err.code_damaged",
    });
    Failure { key, detail: format!("{e:#}") }
}

pub struct Worker {
    tx: Sender<Cmd>,
    rx: Receiver<Reply>,
}

impl Worker {
    /// `wake` вызывается после каждого ответа, чтобы окно перерисовалось.
    pub fn spawn(pob_root: anyhow::Result<PathBuf>, user_dir: PathBuf, wake: impl Fn() + Send + 'static) -> Worker {
        let (tx, cmd_rx) = channel::<Cmd>();
        let (reply_tx, rx) = channel::<Reply>();
        std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || {
                let send = |r: Reply| {
                    let _ = reply_tx.send(r);
                    wake();
                };
                let root = match pob_root {
                    Ok(r) => r,
                    Err(e) => return send(Reply::Failed(failure(e))),
                };
                let engine = match Engine::start(&root, &user_dir) {
                    Ok(e) => e,
                    Err(e) => return send(Reply::Failed(failure(e))),
                };
                let fail = |e: anyhow::Error| Reply::Failed(failure(e));
                let build = |demo: Option<bool>| match engine.summary().and_then(|s| Ok((s, engine.tree_state()?))) {
                    Ok((summary, state)) => Reply::Build { summary, state, demo },
                    Err(e) => fail(e),
                };
                // Свой билд, отложенный на время просмотра чужого: код, имя и признак примера.
                let mut own: Option<(String, String, bool)> = None;
                let mut is_demo = false;
                let mut history = History::default();
                let mut art_shown: Option<(String, u32)> = None;
                let mut other_art_shown: Option<(String, u32)> = None;
                let mut queue: Vec<Cmd> = Vec::new();
                loop {
                    if queue.is_empty() {
                        match cmd_rx.recv() {
                            Ok(c) => queue.push(c),
                            Err(_) => return,
                        }
                    }
                    queue.extend(cmd_rx.try_iter());
                    // Мышь проходит над многими узлами. Считать нужно только тот, над которым она сейчас.
                    let last_preview = queue.iter().rposition(|c| matches!(c, Cmd::Preview(_)));
                    let mut i = 0;
                    queue.retain(|c| {
                        i += 1;
                        !matches!(c, Cmd::Preview(_)) || Some(i - 1) == last_preview
                    });
                    let cmd = queue.remove(0);
                    // Перед изменением билда берём снимок: по нему работает «Отменить».
                    let kind = match &cmd {
                        Cmd::Toggle(_) => Some("node"),
                        Cmd::SetNotes(_) => Some("notes"),
                        Cmd::SetCharacter(..) => Some("character"),
                        Cmd::AddSupport(..)
                        | Cmd::RemoveGem(..)
                        | Cmd::GemLevel(..)
                        | Cmd::GemQuality(..)
                        | Cmd::GemEnabled(..)
                        | Cmd::AddSkill(_)
                        | Cmd::RemoveGroup(_) => Some("gems"),
                        Cmd::SetAttr(..) | Cmd::SetAttrAll(_) => Some("attr"),
                        Cmd::Equip(..) => Some("item"),
                        Cmd::Take(_) => Some("take"),
                        Cmd::MainSkill(_) => Some("skill"),
                        Cmd::SetConfig(..) => Some("config"),
                        _ => None,
                    };
                    let before = kind.and_then(|_| engine.snapshot().ok());
                    match cmd {
                        cmd @ (Cmd::Demo | Cmd::LoadCode(_) | Cmd::LoadNamed(..) | Cmd::NewCharacter(..) | Cmd::View(_) | Cmd::Return) => {
                            let fresh = match &cmd {
                                Cmd::NewCharacter(class, ascendancy, level) => Some((*class, *ascendancy, *level)),
                                _ => None,
                            };
                            let (code, name, demo, view) = match cmd {
                                Cmd::LoadCode(code) => (Some(code), String::new(), false, None),
                                Cmd::LoadNamed(code, name) => (Some(code), name, false, None),
                                Cmd::View(code) => (Some(code.clone()), String::new(), false, Some(code)),
                                Cmd::Return => match &own {
                                    Some((code, name, demo)) => (Some(code.clone()), name.clone(), *demo, None),
                                    None => continue,
                                },
                                _ => (None, String::new(), fresh.is_none(), None),
                            };
                            let was_viewing = own.is_some();
                            let loaded = match &code {
                                // Плохой код отсеиваем до того, как тронуть билд.
                                Some(code) => decode_code(code).and_then(|xml| {
                                    if view.is_some() && own.is_none() {
                                        // Имя билда в код не попадает, поэтому хранится рядом.
                                        own = Some((engine.export_code()?, engine.summary()?.name, is_demo));
                                    }
                                    engine.load_xml(&xml, &name)
                                }),
                                None => match fresh {
                                    Some((class, ascendancy, level)) => engine.new_character(class, ascendancy, level),
                                    None => engine.load_demo(),
                                },
                            };
                            match loaded {
                                Ok(()) => {
                                    if view.is_none() {
                                        own = None;
                                    }
                                    is_demo = demo;
                                    history.clear();
                                    send(Reply::History(None, None));
                                    send(Reply::Viewing(view));
                                    send(build(Some(demo)));
                                    send(
                                        match engine.tree().and_then(|tree| {
                                            let (sheets, icons) = build_icon_sheets(&root, &tree)?;
                                            Ok(TreeBundle { tree, sheets, icons })
                                        }) {
                                            Ok(b) => Reply::Tree(Box::new(b)),
                                            Err(e) => fail(e),
                                        },
                                    );
                                }
                                Err(e) => {
                                    // Чужой билд мог загрузиться наполовину: возвращаем свой.
                                    if view.is_some() && !was_viewing {
                                        if let Some((code, name, _)) = own.take() {
                                            let _ = decode_code(&code).and_then(|xml| engine.load_xml(&xml, &name));
                                        }
                                    }
                                    send(fail(e))
                                }
                            }
                        }
                        cmd @ (Cmd::Undo | Cmd::Redo) => {
                            let done = if matches!(cmd, Cmd::Undo) { history.undo(&engine) } else { history.redo(&engine) };
                            let moved = matches!(done, Ok(true));
                            send(match done {
                                Ok(_) => build(None),
                                Err(e) => fail(e),
                            });
                            send(Reply::History(history.undo_kind(), history.redo_kind()));
                            if moved && own.is_none() {
                                send(engine.export_code().map_or_else(&fail, Reply::Changed));
                            }
                        }
                        Cmd::Rename(name) => match engine.set_name(&name) {
                            Ok(()) => {
                                is_demo = false;
                                send(Reply::Renamed(name));
                                if own.is_none() {
                                    send(engine.export_code().map_or_else(&fail, Reply::Changed));
                                }
                            }
                            Err(e) => send(fail(e)),
                        },
                        Cmd::SetNotes(text) => send(match engine.set_notes(&text).and_then(|_| engine.summary()) {
                            Ok(summary) => Reply::Notes(summary.notes),
                            Err(e) => fail(e),
                        }),
                        Cmd::Skills(detail) => send(engine.skills(detail).map_or_else(&fail, |s| Reply::Skills(Box::new(s)))),
                        Cmd::SupportOptions(group) => {
                            send(engine.support_options(group).map_or_else(&fail, |o| Reply::SupportOptions(group, o)))
                        }
                        Cmd::ActiveSkills => send(engine.active_skills().map_or_else(&fail, Reply::ActiveSkills)),
                        Cmd::AddSupport(group, name) => send(match engine.add_support(group, &name) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::RemoveGem(group, slot) => send(match engine.remove_gem(group, slot) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::GemLevel(group, slot, level) => send(match engine.set_gem_level(group, slot, level) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::GemQuality(group, slot, quality) => send(match engine.set_gem_quality(group, slot, quality) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::GemEnabled(group, slot, enabled) => send(match engine.set_gem_enabled(group, slot, enabled) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::RemoveGroup(group) => send(match engine.remove_group(group) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::AddSkill(name) => match engine.add_skill(&name) {
                            Ok(added) => {
                                if let Some(index) = added {
                                    send(Reply::SkillAdded(index));
                                }
                                send(build(None));
                            }
                            Err(e) => send(fail(e)),
                        },
                        Cmd::Classes => send(engine.classes().map_or_else(&fail, |c| Reply::Classes(Box::new(c)))),
                        Cmd::SetCharacter(ascendancy, level) => send(match engine.set_character(ascendancy, level) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::ExportCode => send(engine.export_code().map_or_else(&fail, Reply::Code)),
                        Cmd::AttrDefault(attr) => send(match engine.set_attribute_default(attr) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::AttrOptions(id) => send(engine.attribute_options(id).map_or_else(&fail, |o| Reply::AttrOptions(Box::new(o)))),
                        Cmd::SetAttr(id, index) => send(match engine.set_attribute(id, index) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::SetAttrAll(attr) => send(match engine.set_attribute_all(attr) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::Toggle(id) => send(match engine.toggle_node(id) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::Compare(code) => match engine.compare(&code) {
                            Ok(c) => {
                                let key = c.other.art_index.map(|i| (c.other.tree_version.clone(), i));
                                let loaded = match &key {
                                    Some((version, index)) if key != other_art_shown => class_art(&root, version, *index).ok(),
                                    _ => None,
                                };
                                send(Reply::Compared(Box::new(c), loaded.is_some()));
                                if let Some((w, h, rgba)) = loaded {
                                    send(Reply::OtherArt(w, h, rgba));
                                }
                                other_art_shown = key;
                            }
                            Err(e) => send(Reply::CompareFailed(failure(e))),
                        },
                        Cmd::CompareCards(left, right) => {
                            let cards = (|| -> anyhow::Result<_> {
                                let left = left.map(|slot| engine.item_detail(&slot)).transpose()?;
                                let right = right.map(|slot| engine.compare_item(&slot)).transpose()?;
                                Ok((left, right))
                            })();
                            send(match cards {
                                Ok((left, right)) => Reply::CompareCards(left, right),
                                Err(e) => fail(e),
                            })
                        }
                        Cmd::Take(part) => send(match engine.take_part(&part) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::CraftBases(slot) => send(match engine.craft_bases(&slot) {
                            Ok(bases) => Reply::CraftBases(slot, bases),
                            Err(e) => fail(e),
                        }),
                        Cmd::Craft(slot, base, picks) => {
                            let done = engine.craft(&slot, &base, &picks).and_then(|c| Ok((engine.try_item(&slot, &c.raw)?, c)));
                            send(match done {
                                Ok((trial, crafted)) => Reply::Crafted { slot, crafted: Box::new(crafted), trial: Box::new(trial) },
                                Err(e) => fail(e),
                            })
                        }
                        Cmd::CraftFill(slot, base) => send(match engine.craft_best(&slot, &base) {
                            Ok(picks) => Reply::CraftFilled(slot, picks),
                            Err(e) => fail(e),
                        }),
                        Cmd::Overview => match engine.overview().and_then(|o| Ok((o, engine.damage()?, engine.slots()?))) {
                            Ok((overview, damage, slots)) => {
                                let art = overview.art_index.map(|i| (overview.tree_version.clone(), i));
                                let loaded = match &art {
                                    Some((version, index)) if art != art_shown => class_art(&root, version, *index).ok(),
                                    _ => None,
                                };
                                send(Reply::Overview {
                                    overview: Box::new(overview),
                                    damage: Box::new(damage),
                                    slots,
                                    art_coming: loaded.is_some(),
                                });
                                if let Some((w, h, rgba)) = loaded {
                                    send(Reply::Art(w, h, rgba));
                                }
                                art_shown = art;
                            }
                            Err(e) => send(fail(e)),
                        },
                        Cmd::Suggest => send(engine.suggestions().map_or_else(&fail, |s| Reply::Suggestions(Box::new(s)))),
                        Cmd::MainSkill(index) => send(match engine.set_main_skill(index) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::Config => send(engine.config().map_or_else(&fail, |c| Reply::Config(Box::new(c)))),
                        Cmd::SetConfig(var, value) => send(match engine.set_config(&var, &value) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::Damage => send(engine.damage().map_or_else(&fail, |d| Reply::Damage(Box::new(d)))),
                        Cmd::Slots => send(engine.slots().map_or_else(&fail, Reply::Slots)),
                        Cmd::Item(slot) => send(engine.item_detail(&slot).map_or_else(&fail, Reply::Item)),
                        Cmd::TryItem(slot, text) => send(engine.try_item(&slot, &text).map_or_else(&fail, Reply::Trial)),
                        Cmd::Equip(slot, text) => send(match engine.equip_item(&slot, &text) {
                            Ok(true) => build(None),
                            Ok(false) => Reply::Failed(Failure { key: Some("err.item_slot"), detail: String::new() }),
                            Err(e) => fail(e),
                        }),
                        Cmd::Preview(id) => send(match engine.node_preview(id) {
                            Ok(preview) => Reply::Preview { id, preview },
                            Err(e) => fail(e),
                        }),
                    }
                    if let (Some(kind), Some(before)) = (kind, before) {
                        if history.record(&engine, before, kind).unwrap_or(false) {
                            send(Reply::History(history.undo_kind(), history.redo_kind()));
                            if own.is_none() {
                                send(engine.export_code().map_or_else(&fail, Reply::Changed));
                            }
                        }
                    }
                }
            })
            .expect("the engine thread starts");
        Worker { tx, rx }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn poll(&self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }
}
