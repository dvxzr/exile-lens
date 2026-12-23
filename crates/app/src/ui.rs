//! Окно приложения в стиле «Графит».

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Result};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Frame, Margin, RichText, Stroke};
use exile_lens_engine::Summary;

use crate::art::Art;
use crate::character_view::CharacterView;
use crate::compare_view::CompareView;
use crate::config_view::ConfigView;
use crate::damage_view::DamageView;
use crate::i18n::{save_lang, saved_lang, Lang, Tr};
use crate::items_view::ItemsView;
use crate::library::{Library, Saved};
use crate::library_view::LibraryView;
use crate::notes_view::NotesView;
use crate::overview_view::{element_color, element_key, Go, OverviewData, OverviewView};
use crate::paths;
use crate::search_view::{Hit, SearchView, Sources};
use crate::share_view::ShareView;
use crate::skills_view::SkillsView;
use crate::tree_view::TreeView;
use crate::worker::{Cmd, Failure, Reply, Worker};

pub const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
pub const PANEL: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0f);
pub const FIELD: Color32 = Color32::from_rgb(0x14, 0x14, 0x15);
pub const LINE: Color32 = Color32::from_rgb(0x24, 0x24, 0x26);
pub const INK: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf1);
pub const MID: Color32 = Color32::from_rgb(0xb3, 0xb3, 0xaf);
pub const DIM: Color32 = Color32::from_rgb(0x96, 0x96, 0x92);
pub const WARN: Color32 = Color32::from_rgb(0xea, 0xb6, 0x76);
/// Поверхность карточки: чуть светлее фона, чтобы блоки читались как отдельные плитки.
pub const SURFACE: Color32 = Color32::from_rgb(0x11, 0x11, 0x13);
/// Кромка карточки.
pub const EDGE: Color32 = Color32::from_rgb(0x23, 0x23, 0x27);
pub const UP: Color32 = Color32::from_rgb(0x86, 0xe0, 0xae);

/// С чем открыть окно: нужно для снимков и для запуска сразу с билдом.
#[derive(Default)]
pub struct Start {
    pub screenshot: Option<PathBuf>,
    /// Высота окна на этот запуск: длинный экран целиком на одном снимке.
    pub height: Option<f32>,
    pub code: Option<String>,
    pub tree: bool,
    pub hover: Option<u32>,
    /// Взять этот узел сразу после загрузки, тем же путём, что и клик.
    pub take: Option<u32>,
    /// Язык на этот запуск. Без него берётся сохранённый выбор.
    pub lang: Option<Lang>,
    /// Открыть вещи, выбрать слот и сразу примерить вещь из текста.
    pub items: bool,
    pub slot: Option<String>,
    pub try_text: Option<String>,
    /// Открыть разбор урона.
    pub damage: bool,
    /// Открыть чужой билд из этого кода для просмотра, а с `view_back` сразу вернуться к своему.
    pub view: Option<String>,
    pub view_back: bool,
    /// Отменить первое же изменение билда, тем же путём, что и кнопка.
    pub undo: bool,
    /// Открыть умения; число это группа, ноль значит основное умение.
    pub skills: Option<u32>,
    /// Папка сохранённых билдов на этот запуск. Со снимком окна без неё библиотека выключена.
    pub builds_dir: Option<PathBuf>,
    /// Открыть окно «Мои билды».
    pub builds: bool,
    /// Показать стартовый экран.
    pub home: bool,
    /// Открыть меню билда в шапке.
    pub menu: bool,
    /// Открыть окно персонажа: `true` для нового билда.
    pub character: Option<bool>,
    /// Начать новый билд: класс, восхождение, уровень.
    pub new_build: Option<(u32, u32, u32)>,
    /// После первого изменения попросить открыть пример: проверка вопроса о несохранённом билде.
    pub replace_demo: bool,
    /// Сохранить билд под этим именем, тем же путём, что и кнопка.
    pub save_as: Option<String>,
    /// Открыть заметки. С текстом сначала записать его в билд, тем же путём, что и окно.
    pub notes: Option<Option<String>>,
    /// Открыть «Поделиться», а с `share_save` ещё и сохранить картинку билда.
    pub share: bool,
    pub share_save: bool,
    /// Открыть варианты этого узла характеристики, тем же путём, что и правый клик.
    pub attr_menu: Option<u32>,
    /// Открыть поиск с этим запросом, а с `search_go` сразу перейти по первой находке.
    pub search: Option<String>,
    pub search_go: bool,
    /// Открыть сравнение с билдом из этого кода.
    pub compare: Option<String>,
    /// После сравнения забрать эту часть, тем же путём, что и кнопка.
    pub take_part: Option<String>,
    /// В сравнении открыть вещи этого слота или дерево окном.
    pub compare_slot: Option<String>,
    pub compare_tree: bool,
    /// Открыть условия боя и сразу включить этот переключатель.
    pub conditions: bool,
    pub switch: Option<String>,
    /// Открыть сборку своей вещи с этой базой и сразу заполнить её по урону.
    pub craft_base: Option<String>,
    pub craft_fill: bool,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    Overview,
    Tree,
    Items,
    Skills,
    Damage,
    Compare,
    Conditions,
    Numbers,
}

pub fn run(start: Start) -> Result<()> {
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Exile Lens")
            .with_inner_size([1280.0, start.height.unwrap_or(800.0)])
            .with_min_inner_size([920.0, 600.0])
            .with_icon(icon()),
        ..Default::default()
    };
    // В Windows кадры окна должен собирать сам рабочий стол. Иначе система выводит их на экран
    // напрямую, и монитор с переменной частотой (G-Sync, FreeSync) идёт за нашим окном: оно молчит,
    // частота падает, нажатие даёт пару кадров, частота подскакивает, и весь экран мерцает.
    // Напрямую не выводятся окна, которые умеют быть прозрачными, поэтому окно объявлено таким.
    // Оно при этом целиком закрашено: прозрачности не видно. Проверено PresentMon: было
    // «Hardware Composed: Independent Flip», стало «Composed: Flip».
    // Переменная WGPU_BACKEND по-прежнему позволяет выбрать другой способ рисования.
    #[cfg(windows)]
    {
        use eframe::{egui_wgpu, wgpu};
        let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
        if wgpu::Backends::from_env().is_none() {
            setup.instance_descriptor.backends = wgpu::Backends::DX12;
            setup.instance_descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        options.wgpu_options.wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(setup);
        // Системной полосы с заголовком нет: кнопки окна стоят в шапке программы.
        options.viewport = options.viewport.with_transparent(true).with_decorations(false);
    }
    eframe::run_native("Exile Lens", options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, start)))))
        .map_err(|e| anyhow!("the window did not open: {e}"))
}

/// Значок программы для окна и панели задач.
fn icon() -> egui::IconData {
    match image::load_from_memory_with_format(include_bytes!("../assets/icon.png"), image::ImageFormat::Png) {
        Ok(picture) => {
            let picture = picture.to_rgba8();
            egui::IconData { width: picture.width(), height: picture.height(), rgba: picture.into_raw() }
        }
        Err(_) => egui::IconData::default(),
    }
}

/// У окна своя шапка вместо системной полосы. Пока так только в Windows.
const OWN_FRAME: bool = cfg!(windows);

/// Кнопки окна в шапке: свернуть, развернуть, закрыть. Стоят у правого края.
fn window_buttons(ui: &mut egui::Ui) {
    if !OWN_FRAME {
        return;
    }
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let space = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 0.0;
    for kind in 0..3 {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(44.0, 32.0), egui::Sense::click());
        let label = ["Close", "Maximize", "Minimize"][kind];
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let hot = response.hovered();
        if hot {
            let fill = if kind == 0 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { Color32::from_rgb(0x24, 0x24, 0x27) };
            ui.painter().rect_filled(rect, 7.0, fill);
        }
        let stroke = Stroke::new(1.1, if hot { INK } else { MID });
        let c = rect.center();
        let h = 5.0;
        let p = ui.painter();
        match kind {
            0 => {
                p.line_segment([c + egui::vec2(-h, -h), c + egui::vec2(h, h)], stroke);
                p.line_segment([c + egui::vec2(-h, h), c + egui::vec2(h, -h)], stroke);
            }
            1 if maximized => {
                // Два квадрата: окно развёрнуто, нажатие вернёт прежний размер.
                let front = egui::Rect::from_min_size(c + egui::vec2(-h, -h + 2.0), egui::vec2(h * 2.0 - 2.0, h * 2.0 - 2.0));
                p.rect_stroke(front.translate(egui::vec2(2.0, -2.0)), 1.5, stroke, egui::StrokeKind::Middle);
                p.rect_filled(front, 1.5, if hot { Color32::from_rgb(0x24, 0x24, 0x27) } else { BG });
                p.rect_stroke(front, 1.5, stroke, egui::StrokeKind::Middle);
            }
            1 => {
                p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(h * 2.0, h * 2.0)), 1.5, stroke, egui::StrokeKind::Middle);
            }
            _ => {
                p.line_segment([c + egui::vec2(-h, 0.0), c + egui::vec2(h, 0.0)], stroke);
            }
        }
        if response.clicked() {
            ui.ctx().send_viewport_cmd(match kind {
                0 => egui::ViewportCommand::Close,
                1 => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Minimized(true),
            });
        }
    }
    ui.spacing_mut().item_spacing.x = space;
    ui.add_space(6.0);
}

/// Края окна без системной рамки: у края указатель становится стрелкой размера, нажатие тянет край.
fn resize_edges(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as D;
    if !OWN_FRAME || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    const GRIP: f32 = 5.0;
    let area = ctx.content_rect();
    let Some(at) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let (left, right) = (at.x < area.left() + GRIP, at.x > area.right() - GRIP);
    let (top, bottom) = (at.y < area.top() + GRIP, at.y > area.bottom() - GRIP);
    let (direction, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, egui::CursorIcon::ResizeNeSw),
        (true, _, _, true) => (D::SouthWest, egui::CursorIcon::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeNwSe),
        (true, ..) => (D::West, egui::CursorIcon::ResizeHorizontal),
        (_, true, ..) => (D::East, egui::CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (D::North, egui::CursorIcon::ResizeVertical),
        (_, _, _, true) => (D::South, egui::CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
    }
}

/// Карточка: плитка с кромкой, в которой лежит один смысловой блок.
pub fn card() -> Frame {
    Frame::new().fill(SURFACE).stroke(Stroke::new(1.0, EDGE)).corner_radius(12).inner_margin(Margin::same(14))
}

/// Подпись блока: мелкие прописные буквы над содержимым.
pub fn caps(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).size(11.5).color(DIM).variation("wght", 600.0));
}

pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // Разряды в числах делит узкий неразрывный пробел. По умолчанию он вдвое уже обычного,
    // и цифры одной ширины сливаются: «4143». Делаем его почти с обычный пробел.
    let tweak = egui::FontTweak { thin_space_width: 0.85, ..Default::default() };
    let inter = FontData::from_static(include_bytes!("../assets/fonts/Inter.ttf")).tweak(tweak.clone());
    let geologica = FontData::from_static(include_bytes!("../assets/fonts/Geologica.ttf")).tweak(tweak);
    fonts.font_data.insert("inter".into(), Arc::new(inter));
    fonts.font_data.insert("geologica".into(), Arc::new(geologica));
    fonts.families.insert(FontFamily::Proportional, vec!["inter".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["inter".into()]);
    fonts.families.insert(display(), vec!["geologica".into(), "inter".into()]);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = FIELD;
    v.override_text_color = Some(INK);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x1d, 0x1d, 0x1f);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2a, 0x2a, 0x2c);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x33, 0x33, 0x36);
    v.selection.bg_fill = Color32::from_rgb(0x3a, 0x3a, 0x3d);
    v.selection.stroke = Stroke::new(1.0, INK);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 6.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        for font in s.text_styles.values_mut() {
            font.size = (font.size * 1.12).round();
        }
    });
}

/// Действие, после которого открытый билд пропадает.
enum Replace {
    Code(String),
    /// Новый пустой билд: класс, восхождение, уровень.
    New(u32, u32, u32),
    Demo,
    Saved(String),
    Quit,
}

struct App {
    worker: Worker,
    art: Art,
    build: Option<(Summary, bool)>,
    tree_state: exile_lens_engine::TreeState,
    tree: Option<TreeView>,
    items: ItemsView,
    damage: DamageView,
    compare: CompareView,
    config: ConfigView,
    /// Дерево открыто окном поверх сравнения.
    tree_popup: bool,
    overview: OverviewView,
    start_switch: Option<String>,
    tab: Tab,
    start_hover: Option<u32>,
    start_take: Option<u32>,
    start_take_part: Option<String>,
    start_view: Option<String>,
    start_view_back: bool,
    start_undo: bool,
    start_attr_menu: Option<u32>,
    start_search: Option<(String, bool)>,
    search: SearchView,
    share: ShareView,
    skills: SkillsView,
    character: CharacterView,
    start_character: Option<bool>,
    start_new_build: Option<(u32, u32, u32)>,
    start_skill_group: Option<u32>,
    /// Свои билды на диске. Нет при снимке окна без отдельной папки: проверка не трогает билды пользователя.
    library: Option<Library>,
    lib_view: LibraryView,
    /// Номер открытого билда в библиотеке. Такой билд сохраняется сам после каждого изменения.
    saved_id: Option<String>,
    /// Чем станет `saved_id`, когда загрузится билд, который сейчас открывается.
    next_saved: Option<Option<String>>,
    /// Номер, под которым билд сохранится, когда движок даст ему имя.
    save_pending: Option<String>,
    start_builds: bool,
    /// У своего несохранённого билда есть изменения: перед его заменой и выходом программа спрашивает.
    dirty: bool,
    /// Действие, которое ждёт ответа на вопрос о несохранённом билде, и имя для сохранения.
    ask: Option<Replace>,
    ask_name: String,
    /// Действие, которое выполнится, когда билд запишется на диск.
    after_save: Option<Replace>,
    /// Действие на следующий кадр.
    todo: Option<Replace>,
    allow_close: bool,
    start_replace_demo: bool,
    start_save_as: Option<String>,
    header_key: Option<(i32, Lang)>,
    hide_brand: bool,
    /// Места всё равно мало: кнопка открытия кода стоит с короткой подписью.
    short_import: bool,
    /// И этого мало: имя билда и строка класса обрезаются.
    narrow_name: bool,
    notes: NotesView,
    start_notes: Option<Option<String>>,
    start_share: Option<bool>,
    /// Виды изменений, которые сейчас можно отменить и вернуть.
    undo: Option<&'static str>,
    redo: Option<&'static str>,
    /// Код чужого билда, который сейчас открыт для просмотра. Свой билд ждёт в движке.
    viewing: Option<String>,
    busy: bool,
    error: Option<Failure>,
    tr: Tr,
    import_open: bool,
    /// Показан стартовый экран.
    home: bool,
    /// Уйти со стартового экрана, когда выбранный билд загрузится.
    leave_home: bool,
    home_builds: Vec<Saved>,
    start_menu: bool,
    code: String,
    filter: String,
    shot: Option<Shot>,
}

/// Снимок окна для проверки: ждём готовый билд, даём окну дорисоваться и сохраняем.
struct Shot {
    path: PathBuf,
    frames_ready: u32,
    asked: bool,
    done: Arc<AtomicBool>,
}

impl App {
    fn new(ctx: &egui::Context, start: Start) -> App {
        setup(ctx);
        let wake = ctx.clone();
        let worker = Worker::spawn(paths::pob_root(), paths::user_dir(), move || wake.request_repaint());
        let art_wake = ctx.clone();
        let art = Art::new(move || art_wake.request_repaint());
        let library = match (&start.builds_dir, &start.screenshot) {
            (Some(dir), _) => Some(Library::new(dir.clone())),
            (None, None) => Some(Library::new(paths::data_dir().join("builds"))),
            (None, Some(_)) => None,
        };
        // Без кода в запуске открывается билд, с которым работали в прошлый раз.
        let last = library.as_ref().filter(|_| start.code.is_none()).and_then(|l| l.get(&l.last()?));
        let next_saved = last.as_ref().map(|b| Some(b.id.clone()));
        // Первый запуск без кода и без сохранённых билдов начинается со стартового экрана.
        let home = start.home || (start.screenshot.is_none() && start.code.is_none() && last.is_none());
        let home_builds = library.as_ref().filter(|_| home).map(Library::list).unwrap_or_default();
        worker.send(match (start.code, last) {
            (Some(code), _) => Cmd::LoadCode(code),
            (None, Some(build)) => Cmd::LoadNamed(build.code, build.name),
            (None, None) => Cmd::Demo,
        });
        App {
            worker,
            art,
            build: None,
            tree_state: Default::default(),
            tree: None,
            items: {
                let mut items = ItemsView::default();
                if let Some(slot) = start.slot {
                    items.selected = slot;
                }
                if let Some(base) = start.craft_base.clone() {
                    items.craft_mode = true;
                    items.craft.base = Some(base);
                    items.craft.fill_now = start.craft_fill;
                }
                if let Some(text) = start.try_text {
                    items.try_text = text;
                    items.try_now = true;
                }
                items
            },
            damage: DamageView::default(),
            compare: {
                let mut compare = CompareView::with_code(start.compare.clone());
                if let Some(slot) = start.compare_slot.clone() {
                    compare.open_slot(slot);
                }
                compare.tree_now = start.compare_tree;
                compare
            },
            config: ConfigView::default(),
            tree_popup: false,
            overview: OverviewView::default(),
            start_switch: start.switch,
            tab: if start.tree {
                Tab::Tree
            } else if start.items || start.craft_base.is_some() {
                Tab::Items
            } else if start.skills.is_some() {
                Tab::Skills
            } else if start.damage {
                Tab::Damage
            } else if start.compare.is_some() {
                Tab::Compare
            } else if start.conditions {
                Tab::Conditions
            } else {
                Tab::Overview
            },
            start_hover: start.hover,
            start_take: start.take,
            start_take_part: start.take_part,
            start_view: start.view,
            start_view_back: start.view_back,
            start_undo: start.undo,
            start_attr_menu: start.attr_menu,
            start_search: start.search.map(|query| (query, start.search_go)),
            search: SearchView::default(),
            share: ShareView::default(),
            skills: SkillsView::default(),
            character: CharacterView::default(),
            start_character: start.character,
            start_new_build: start.new_build,
            start_skill_group: start.skills.filter(|g| *g > 0),
            library,
            lib_view: LibraryView::default(),
            saved_id: None,
            next_saved,
            save_pending: None,
            start_builds: start.builds,
            dirty: false,
            ask: None,
            ask_name: String::new(),
            after_save: None,
            todo: None,
            allow_close: false,
            start_replace_demo: start.replace_demo,
            start_save_as: start.save_as,
            header_key: None,
            hide_brand: false,
            short_import: false,
            narrow_name: false,
            notes: NotesView::default(),
            start_notes: start.notes,
            start_share: start.share.then_some(start.share_save),
            undo: None,
            redo: None,
            viewing: None,
            busy: true,
            error: None,
            tr: Tr::new(start.lang.unwrap_or_else(saved_lang)),
            import_open: false,
            home,
            leave_home: false,
            home_builds,
            start_menu: start.menu,
            code: String::new(),
            filter: String::new(),
            shot: start.screenshot.map(|path| Shot { path, frames_ready: 0, asked: false, done: Arc::new(AtomicBool::new(false)) }),
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Some(reply) = self.worker.poll() {
            match reply {
                Reply::Build { summary, state, demo } => {
                    self.busy = false;
                    self.error = None;
                    let was_demo = self.build.as_ref().is_some_and(|b| b.1);
                    self.build = Some((summary, demo.unwrap_or(was_demo)));
                    match demo {
                        // Загружен другой билд: старое дерево больше не подходит, новое придёт следом.
                        Some(is_demo) => {
                            if std::mem::take(&mut self.leave_home) {
                                self.home = false;
                            }
                            if let Some(next) = self.next_saved.take() {
                                self.dirty = false;
                                self.saved_id = next;
                                if let (Some(library), Some(id)) = (&self.library, &self.saved_id) {
                                    library.set_last(Some(id));
                                }
                            }
                            self.tree = None;
                            self.items.reset();
                            self.skills.reset();
                            self.damage.reset();
                            self.overview.reset();
                            self.config.reset();
                            self.compare.invalidate();
                            if !is_demo {
                                self.import_open = false;
                                self.code.clear();
                            }
                        }
                        None => {
                            self.items.invalidate();
                            self.skills.invalidate();
                            self.damage.invalidate();
                            self.overview.invalidate();
                            self.config.invalidate();
                            self.compare.invalidate();
                            if let Some(t) = &mut self.tree {
                                t.set_state(&state);
                            }
                        }
                    }
                    self.tree_state = state;
                }
                Reply::Tree(bundle) => {
                    let mut view = TreeView::new(ctx, *bundle, &self.tree_state);
                    view.forced_hover = self.start_hover;
                    self.tree = Some(view);
                    if let Some(id) = self.start_take.take() {
                        self.busy = true;
                        self.worker.send(Cmd::Toggle(id));
                    }
                    if let Some(code) = self.start_view.take() {
                        self.view(code);
                    }
                    if let Some(id) = self.start_attr_menu {
                        self.worker.send(Cmd::AttrOptions(id));
                    }
                    match self.start_notes.take() {
                        // Текст уходит в движок, окно откроется, когда он вернётся записанным.
                        Some(Some(text)) => {
                            self.start_notes = Some(None);
                            self.worker.send(Cmd::SetNotes(text));
                        }
                        Some(None) => self.open_notes(),
                        None => {}
                    }
                    if let Some((class, ascendancy, level)) = self.start_new_build.take() {
                        self.replace(ctx, Replace::New(class, ascendancy, level));
                    } else if let Some(creating) = self.start_character.take() {
                        self.character.show(creating);
                    }
                    if let Some(group) = self.start_skill_group.take() {
                        self.skills.select(group);
                    }
                    if std::mem::take(&mut self.start_builds) {
                        self.open_library();
                    }
                    if let Some(name) = self.start_save_as.take() {
                        self.save_as(name);
                    }
                    if let Some(save) = self.start_share.take() {
                        self.share.show();
                        self.share.save_now = save;
                    }
                    if let Some((query, go)) = self.start_search.take() {
                        self.search.show(&query);
                        self.search.go_now = go;
                    }
                }
                Reply::History(undo, redo) => {
                    self.undo = undo;
                    self.redo = redo;
                    if undo.is_some() && std::mem::take(&mut self.start_undo) {
                        self.busy = true;
                        self.worker.send(Cmd::Undo);
                    }
                }
                Reply::Viewing(code) => {
                    if code.is_some() && std::mem::take(&mut self.start_view_back) {
                        self.worker.send(Cmd::Return);
                    }
                    self.viewing = code;
                }
                Reply::Preview { id, preview } => {
                    if let Some(t) = &mut self.tree {
                        t.set_preview(id, preview);
                    }
                }
                Reply::Slots(slots) => self.items.set_slots(slots),
                Reply::Item(detail) => self.items.set_detail(detail),
                Reply::Trial(detail) => self.items.set_trial(detail),
                Reply::CraftBases(slot, bases) => self.items.craft.set_bases(&slot, bases),
                Reply::Crafted { slot, crafted, trial } => self.items.craft.set_crafted(&slot, *crafted, *trial),
                Reply::CraftFilled(slot, picks) => self.items.craft.set_picks(&slot, picks),
                Reply::Damage(data) => self.damage.set(*data),
                Reply::Overview { overview, damage, slots, art_coming } => {
                    self.overview.set(OverviewData { overview: *overview, damage: *damage, slots }, art_coming)
                }
                Reply::Art(w, h, rgba) => self.overview.set_art(ctx, w, h, &rgba),
                Reply::Notes(text) => {
                    if self.start_notes.take().is_some() {
                        self.notes.show(&text);
                    }
                    if let Some((summary, _)) = &mut self.build {
                        summary.notes = text;
                    }
                }
                Reply::Classes(data) => self.character.set(*data),
                Reply::Skills(data) => self.skills.set(*data),
                Reply::SupportOptions(group, options) => self.skills.set_options(group, options),
                Reply::ActiveSkills(names) => self.skills.set_names(names),
                Reply::SkillAdded(group) => self.skills.select(group),
                Reply::Code(code) => {
                    ctx.copy_text(code);
                    self.share.code_copied(&self.tr);
                }
                Reply::AttrOptions(options) => {
                    self.start_attr_menu = None;
                    if let Some(tree) = &mut self.tree {
                        tree.set_attr_options(*options);
                    }
                }
                Reply::Suggestions(found) => self.overview.set_suggestions(*found),
                Reply::Config(data) => {
                    self.config.set(*data);
                    if let Some(var) = self.start_switch.take() {
                        self.busy = true;
                        self.worker.send(Cmd::SetConfig(var, serde_json::Value::Bool(true)));
                    }
                }
                Reply::OtherArt(w, h, rgba) => self.compare.set_other_art(ctx, w, h, &rgba),
                Reply::CompareCards(left, right) => self.compare.set_cards(left, right),
                Reply::Compared(data, art_coming) => {
                    self.compare.set(*data, art_coming);
                    // Окно дерева показывает узлы другого билда: после пересчёта они могли измениться.
                    if self.tree_popup {
                        if let Some(tree) = &mut self.tree {
                            if let Some(nodes) = self.compare.other_nodes() {
                                tree.set_overlay_keep_view(nodes);
                            }
                        }
                    }
                    if let Some(part) = self.start_take_part.take() {
                        self.busy = true;
                        self.worker.send(Cmd::Take(part));
                    }
                }
                Reply::CompareFailed(e) => {
                    self.compare.failed();
                    self.error = Some(e);
                }
                Reply::Failed(e) => {
                    self.busy = false;
                    self.error = Some(e);
                    self.leave_home = false;
                    self.save_pending = None;
                    // Сохранённый билд не открылся при запуске: показываем пример, ошибка остаётся на экране.
                    if self.next_saved.take().flatten().is_some() && self.build.is_none() {
                        self.busy = true;
                        self.worker.send(Cmd::Demo);
                    }
                }
                Reply::Renamed(name) => {
                    if let Some((summary, demo)) = &mut self.build {
                        summary.name = name;
                        *demo = false;
                    }
                    if let Some(id) = self.save_pending.take() {
                        self.dirty = false;
                        if let Some(library) = &self.library {
                            library.set_last(Some(&id));
                        }
                        self.saved_id = Some(id);
                    }
                }
                Reply::Changed(code) => {
                    if self.saved_id.is_none() {
                        self.dirty = true;
                    }
                    self.autosave(code);
                    if self.dirty && std::mem::take(&mut self.start_replace_demo) {
                        self.replace(ctx, Replace::Demo);
                    }
                }
            }
        }
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else { return };
        if shot.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Для снимка дерева ждём и само дерево, и расчёт прибавки под мышью.
        let tree_ready = match self.tab {
            Tab::Tree => {
                !self.busy && !self.start_undo && self.start_attr_menu.is_none() && self.tree.as_ref().is_some_and(|t| t.settled())
            }
            Tab::Items => !self.busy && self.items.settled(),
            Tab::Skills => !self.busy && self.skills.settled(),
            Tab::Damage => !self.busy && self.damage.settled(),
            Tab::Conditions => !self.busy && self.start_switch.is_none() && self.config.settled(),
            Tab::Compare => {
                !self.busy
                    && self.start_take_part.is_none()
                    && self.compare.settled()
                    && (!self.tree_popup || self.tree.as_ref().is_some_and(|t| t.settled()))
            }
            Tab::Overview => !self.busy && !self.start_undo && self.overview.settled(),
            Tab::Numbers => true,
        };
        // Картинки ещё скачиваются: для снимка ждём и их.
        let tree_ready = tree_ready
            && !self.art.busy()
            && self.start_search.is_none()
            && self.search.settled(self.config.settled())
            && self.start_share.is_none()
            && self.share.settled()
            && self.start_notes.is_none()
            && self.save_pending.is_none()
            && !self.start_replace_demo
            && self.start_new_build.is_none()
            && self.start_character.is_none()
            && self.character.settled()
            && !self.start_menu;
        if (self.build.is_some() && tree_ready) || self.error.is_some() {
            shot.frames_ready += 1;
        }
        if shot.frames_ready == 45 && !shot.asked {
            shot.asked = true;
            let (path, done, wake) = (shot.path.clone(), shot.done.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.resolution();
                match image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) {
                    Some(png) => {
                        if let Err(e) = png.save(&path) {
                            eprintln!("could not save the screenshot: {e}");
                        }
                    }
                    None => eprintln!("the window screenshot came in an unexpected shape"),
                }
                done.store(true, Ordering::Relaxed);
                wake.request_repaint();
            })));
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.art.poll();
        if self.build.is_some() && !self.busy && self.overview.wants_load() {
            self.worker.send(Cmd::Overview);
        }
        if self.tab == Tab::Overview && !self.busy && self.overview.wants_suggestions() {
            self.worker.send(Cmd::Suggest);
        }
        if let Some(action) = self.todo.take() {
            self.do_replace(&ctx, action);
        }
        // Окно закрывают с несохранённым билдом: сначала вопрос. При снимке окна программа закрывается сама.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.at_risk() && self.shot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.replace(&ctx, Replace::Quit);
        }
        self.ask_window(&ctx);
        self.shortcuts(&ctx);
        self.screenshot(&ctx);

        egui::Panel::top("top")
            .exact_size(64.0)
            .show_separator_line(true)
            .frame(Frame::new().fill(BG).inner_margin(Margin { left: 24, right: if OWN_FRAME { 8 } else { 24 }, top: 0, bottom: 0 }))
            .show(ui, |ui| self.top(ui));
        resize_edges(&ctx);
        if self.viewing.is_some() && !self.home {
            egui::Panel::top("viewing")
                .exact_size(48.0)
                .show_separator_line(true)
                .frame(Frame::new().fill(PANEL).inner_margin(Margin::symmetric(24, 0)))
                .show(ui, |ui| self.view_bar(ui));
        }
        if self.home {
            // Стартовый экран занимает всё окно: показателей билда на нём нет.
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(26, 22)))
                .show(ui, |ui| self.home_screen(ui));
        } else {
            egui::Panel::left("stats")
                .exact_size(300.0)
                .resizable(false)
                .frame(Frame::new().fill(BG).inner_margin(Margin { left: 16, right: 6, top: 16, bottom: 0 }))
                .show(ui, |ui| self.side(ui));
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(26, 22)))
                .show(ui, |ui| self.center(ui));
        }
        self.import_window(&ctx);
        self.tree_window(&ctx);
        self.search_window(&ctx);
        self.share_window(&ctx);
        self.library_window(&ctx);
        let wish = self.character.ui(&ctx, &self.tr, self.busy);
        if wish.load {
            self.worker.send(Cmd::Classes);
        }
        if let Some((class, ascendancy, level)) = wish.create {
            self.replace(&ctx, Replace::New(class, ascendancy, level));
        }
        if let Some((ascendancy, level)) = wish.apply {
            self.busy = true;
            self.worker.send(Cmd::SetCharacter(ascendancy, level));
        }
        if let Some(text) = self.notes.ui(&ctx, &self.tr, self.viewing.is_some()) {
            self.worker.send(Cmd::SetNotes(text));
        }
    }
}

impl App {
    /// Дерево окном поверх сравнения: два билда наложены друг на друга.
    fn tree_window(&mut self, ctx: &egui::Context) {
        if !self.tree_popup {
            return;
        }
        let Some(tree) = &mut self.tree else { return };
        if self.tab != Tab::Compare {
            tree.set_overlay(None);
            self.tree_popup = false;
            return;
        }
        let size = ctx.content_rect().size() - egui::vec2(110.0, 110.0);
        let frame = Frame::new().fill(BG).stroke(Stroke::new(1.0, LINE)).corner_radius(12).inner_margin(Margin::same(16));
        let mut close = false;
        let tr = &self.tr;
        let modal = egui::Modal::new(egui::Id::unique("tree-window")).frame(frame).show(ctx, |ui| {
            ui.set_min_size(size);
            ui.set_max_size(size);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t("cmp.part_tree")).family(display()).size(19.0).variation("wght", 500.0));
                ui.label(RichText::new(tr.t("cmp.tree_hint")).size(13.0).color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            tree.ui(ui, tr)
        });
        if close || modal.should_close() {
            tree.set_overlay(None);
            self.tree_popup = false;
        }
        self.tree_wish(modal.inner);
    }

    /// Выполняет то, о чём попросил экран дерева.
    fn tree_wish(&mut self, wish: crate::tree_view::Wish) {
        if let Some(id) = wish.toggle {
            self.busy = true;
            self.worker.send(Cmd::Toggle(id));
        }
        if let Some(id) = wish.preview {
            self.worker.send(Cmd::Preview(id));
        }
        if let Some(attr) = wish.attr_default {
            self.busy = true;
            self.worker.send(Cmd::AttrDefault(attr));
        }
        if let Some(id) = wish.attr_options {
            self.worker.send(Cmd::AttrOptions(id));
        }
        if let Some((id, index)) = wish.set_attr {
            self.busy = true;
            self.worker.send(Cmd::SetAttr(id, index));
        }
        if let Some(attr) = wish.attr_all {
            self.busy = true;
            self.worker.send(Cmd::SetAttrAll(attr));
        }
    }

    /// Ctrl+Z отменяет изменение, Ctrl+Shift+Z и Ctrl+Y возвращают. В поле ввода клавиши остаются полю.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Поиск открывается отовсюду, даже из поля ввода.
        let search = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
        if self.build.is_some() && ctx.input_mut(|i| i.consume_shortcut(&search)) {
            if self.search.open {
                self.search.open = false;
            } else {
                self.search.show("");
            }
        }
        if self.busy || ctx.egui_wants_keyboard_input() {
            return;
        }
        use egui::{Key, KeyboardShortcut, Modifiers};
        let pressed = |ctx: &egui::Context, modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        let redo = pressed(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(ctx, Modifiers::COMMAND, Key::Y);
        let undo = !redo && pressed(ctx, Modifiers::COMMAND, Key::Z);
        if undo && self.undo.is_some() {
            self.busy = true;
            self.worker.send(Cmd::Undo);
        }
        if redo && self.redo.is_some() {
            self.busy = true;
            self.worker.send(Cmd::Redo);
        }
    }

    /// Пропадут ли изменения, если открытый свой билд заменить или закрыть программу.
    fn at_risk(&self) -> bool {
        self.dirty && self.saved_id.is_none() && self.library.is_some()
    }

    /// Заменяет открытый билд. Если в нём есть несохранённые изменения, сначала спрашивает.
    fn replace(&mut self, ctx: &egui::Context, action: Replace) {
        if !self.at_risk() {
            return self.do_replace(ctx, action);
        }
        self.ask_name = match &self.build {
            Some((s, _)) if !s.main_skill.is_empty() => self.tr.name(&s.main_skill).to_owned(),
            _ => String::new(),
        };
        self.ask = Some(action);
    }

    fn do_replace(&mut self, ctx: &egui::Context, action: Replace) {
        let cmd = match action {
            Replace::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            Replace::Code(code) => {
                self.next_saved = Some(None);
                Cmd::LoadCode(code)
            }
            Replace::Demo => {
                self.next_saved = Some(None);
                Cmd::Demo
            }
            Replace::New(class, ascendancy, level) => {
                self.next_saved = Some(None);
                Cmd::NewCharacter(class, ascendancy, level)
            }
            Replace::Saved(id) => {
                let Some(build) = self.library.as_ref().and_then(|l| l.get(&id)) else { return };
                self.next_saved = Some(Some(build.id));
                Cmd::LoadNamed(build.code, build.name)
            }
        };
        self.busy = true;
        self.error = None;
        self.viewing = None;
        self.worker.send(cmd);
    }

    /// Вопрос о несохранённом билде: сохранить и продолжить, продолжить без сохранения или остаться.
    fn ask_window(&mut self, ctx: &egui::Context) {
        if self.ask.is_none() {
            return;
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        // Чужой билд на просмотре сохранить в свои нельзя: остаётся продолжить или остаться.
        let can_save = self.viewing.is_none() && !self.busy;
        let (mut save, mut drop, mut cancel) = (false, false, false);
        let tr = &self.tr;
        let name = &mut self.ask_name;
        let modal = egui::Modal::new(egui::Id::unique("ask-unsaved")).frame(frame).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new(tr.t("lib.ask_title")).family(display()).size(19.0).variation("wght", 500.0));
            ui.add_space(4.0);
            ui.label(RichText::new(tr.t("lib.ask_text")).color(MID));
            ui.add_space(10.0);
            if can_save {
                ui.add(
                    egui::TextEdit::singleline(name)
                        .hint_text(tr.t("lib.name_hint"))
                        .desired_width(f32::INFINITY)
                        .background_color(FIELD)
                        .margin(Margin::symmetric(10, 7)),
                );
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                if can_save && ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr.t("lib.ask_save"))).clicked() {
                    save = true;
                }
                if ui.button(RichText::new(tr.t("lib.ask_drop")).color(WARN)).clicked() {
                    drop = true;
                }
                if ui.button(tr.t("lib.ask_cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if save {
            self.after_save = self.ask.take();
            let name = self.ask_name.trim().to_owned();
            self.save_as(name);
        } else if drop {
            if let Some(action) = self.ask.take() {
                self.dirty = false;
                self.do_replace(ctx, action);
            }
        } else if cancel || modal.should_close() {
            self.ask = None;
        }
    }

    fn open_library(&mut self) {
        let builds = self.library.as_ref().map(Library::list).unwrap_or_default();
        self.lib_view.show(builds);
    }

    /// Сохраняет открытый билд в библиотеку под именем. Файл пишется, когда движок вернёт код.
    fn save_as(&mut self, name: String) {
        let Some(library) = &self.library else { return };
        self.save_pending = Some(library.new_id());
        self.worker.send(Cmd::Rename(name));
    }

    /// Записывает свой билд на диск после изменения, если он есть в библиотеке.
    fn autosave(&mut self, code: String) {
        let (Some(library), Some(id), Some((s, _))) = (&self.library, &self.saved_id, &self.build) else { return };
        let mut build = Saved {
            id: id.clone(),
            name: s.name.clone(),
            class: s.class.clone(),
            ascendancy: s.ascendancy.clone(),
            level: s.level,
            skill: s.main_skill.clone(),
            dps: s.stat("CombinedDPS").max(s.stat("TotalDPS")),
            saved_at: 0,
            code,
        };
        self.lib_view.error = library.save(&mut build).err();
        if self.lib_view.error.is_some() {
            // Не получилось записать: открываем окно, чтобы причина была видна. Отложенное действие отменяется.
            self.lib_view.open = true;
            self.after_save = None;
        } else {
            self.todo = self.after_save.take();
        }
        self.lib_view.builds = library.list();
    }

    /// Окно «Мои билды».
    fn library_window(&mut self, ctx: &egui::Context) {
        if !self.lib_view.open {
            return;
        }
        let Some((summary, demo)) = &self.build else { return };
        let (name, _) = build_title(&self.tr, summary, *demo);
        let suggestion = if summary.main_skill.is_empty() { name.clone() } else { self.tr.name(&summary.main_skill).to_owned() };
        let current = crate::library_view::Current {
            saved_id: self.saved_id.as_deref(),
            name: &name,
            suggestion: &suggestion,
            viewing: self.viewing.is_some(),
            busy: self.busy,
        };
        let wish = self.lib_view.ui(ctx, &self.tr, &current);
        if let Some(name) = wish.save_as {
            self.save_as(name);
        }
        if let Some(name) = wish.rename {
            self.worker.send(Cmd::Rename(name));
        }
        if let Some(id) = wish.open {
            self.lib_view.open = false;
            self.replace(ctx, Replace::Saved(id));
        }
        if let Some(id) = wish.delete {
            if let Some(library) = &self.library {
                self.lib_view.error = library.delete(&id).err();
                self.lib_view.builds = library.list();
            }
            if self.saved_id.as_deref() == Some(id.as_str()) {
                self.saved_id = None;
            }
        }
    }

    fn open_notes(&mut self) {
        let notes = self.build.as_ref().map_or("", |b| b.0.notes.as_str());
        self.notes.show(notes);
    }

    /// Окно «Поделиться»: карточка билда и его код.
    fn share_window(&mut self, ctx: &egui::Context) {
        if !self.share.open {
            return;
        }
        let Some((summary, demo)) = &self.build else { return };
        let (name, class_line) = build_title(&self.tr, summary, *demo);
        let sources = crate::share_view::Sources {
            tr: &self.tr,
            name: &name,
            class_line: &class_line,
            summary,
            overview: self.overview.data(),
            class_art: self.overview.art(),
            tree: self.tree.as_ref(),
        };
        let wish = self.share.ui(ctx, &mut self.art, &sources);
        if wish.code {
            self.worker.send(Cmd::ExportCode);
        }
    }

    /// Окно общего поиска и переход по выбранной находке.
    fn search_window(&mut self, ctx: &egui::Context) {
        if !self.search.open {
            return;
        }
        // Условия боя обычно читаются при открытии своего экрана. Поиску они нужны сразу.
        if self.build.is_some() && !self.busy && self.config.wants_load() {
            self.worker.send(Cmd::Config);
        }
        if let Some(tree) = &mut self.tree {
            tree.index_text(&self.tr);
        }
        let sources = Sources {
            tr: &self.tr,
            tree: self.tree.as_ref(),
            overview: self.overview.data(),
            conditions: self.config.options(),
            summary: self.build.as_ref().map(|b| &b.0),
            undo: self.undo.is_some() && !self.busy,
            redo: self.redo.is_some() && !self.busy,
        };
        let Some(hit) = self.search.ui(ctx, &sources) else { return };
        match hit {
            Hit::Tab(tab) => self.tab = tab,
            Hit::OpenCode => self.import_open = true,
            Hit::Share => self.share.show(),
            Hit::Notes => self.open_notes(),
            Hit::Library => self.open_library(),
            Hit::NewBuild => self.character.show(true),
            Hit::Character => self.character.show(false),
            Hit::Undo | Hit::Redo => {
                self.busy = true;
                self.worker.send(if hit == Hit::Undo { Cmd::Undo } else { Cmd::Redo });
            }
            Hit::Slot(slot) => {
                self.items.select(slot);
                self.tab = Tab::Items;
            }
            Hit::Skill(index) => {
                self.busy = true;
                self.tab = Tab::Overview;
                self.worker.send(Cmd::MainSkill(index));
            }
            Hit::Node(id) => {
                self.tab = Tab::Tree;
                if let Some(tree) = &mut self.tree {
                    tree.focus(id);
                }
            }
            Hit::Condition(label) => {
                self.config.set_search(label);
                self.tab = Tab::Conditions;
            }
            Hit::Number(name) => {
                self.filter = name;
                self.tab = Tab::Numbers;
            }
        }
    }

    /// Открывает чужой билд целиком. Свой билд движок откладывает до возврата.
    fn view(&mut self, code: String) {
        self.busy = true;
        self.error = None;
        self.tab = Tab::Overview;
        self.worker.send(Cmd::View(code));
    }

    /// Полоса под шапкой, пока открыт чужой билд: что происходит и как вернуться.
    fn view_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, WARN);
            ui.label(RichText::new(self.tr.t("view.title")).color(WARN).variation("wght", 500.0));
            ui.add(egui::Label::new(RichText::new(self.tr.t("view.note")).size(13.0).color(DIM)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let free = !self.busy;
                if ui.add_enabled(free, egui::Button::new(self.tr.t("view.compare"))).clicked() {
                    // Чужой билд становится правой стороной сравнения, свой возвращается слева.
                    self.compare = CompareView::with_code(self.viewing.clone());
                    self.tab = Tab::Compare;
                    self.busy = true;
                    self.worker.send(Cmd::Return);
                }
                if ui.add_enabled(free, egui::Button::new(self.tr.t("view.back"))).clicked() {
                    self.busy = true;
                    self.worker.send(Cmd::Return);
                }
            });
        });
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        // Для какой ширины окна и языка решено, что помещается в шапку.
        let key = (ui.available_width().round() as i32, self.tr.lang);
        if self.header_key != Some(key) {
            self.header_key = Some(key);
            self.hide_brand = false;
            self.short_import = false;
            self.narrow_name = false;
        }
        if OWN_FRAME {
            // Шапка заменяет системную полосу: за пустое место окно тащат, двойное нажатие разворачивает.
            ui.style_mut().interaction.selectable_labels = false;
            let bar = ui.max_rect().expand2(egui::vec2(24.0, 0.0));
            let drag = ui.interact(bar, egui::Id::unique("window-drag"), egui::Sense::click_and_drag());
            if drag.double_clicked() {
                let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        let mut picked: Option<MenuItem> = None;
        let mut tabs_end = 0.0_f32;
        let mut controls_start = f32::MAX;
        ui.horizontal_centered(|ui| {
            if !self.hide_brand || self.home {
                ui.label(RichText::new("Exile Lens").family(display()).size(19.0).variation("wght", 500.0));
                ui.add_space(18.0);
            }
            if self.home {
                // На стартовом экране в шапке только язык: билда ещё нет.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    window_buttons(ui);
                    self.language(ui);
                });
                return;
            }
            match &self.build {
                Some((s, demo)) => {
                    let (name, class_line) = build_title(&self.tr, s, *demo);
                    let unsaved = !*demo && self.saved_id.is_none() && self.viewing.is_none() && self.library.is_some();
                    let narrow = self.narrow_name;
                    // Имя билда это кнопка меню: всё, что делается с билдом целиком, лежит в нём.
                    let block = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.vertical(|ui| {
                            if narrow {
                                ui.set_max_width(170.0);
                            }
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(egui::Label::new(RichText::new(&name).variation("wght", 500.0)).truncate().selectable(false));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add(egui::Label::new(RichText::new(&class_line).size(13.0).color(DIM)).truncate().selectable(false));
                                if unsaved {
                                    ui.add(
                                        egui::Label::new(RichText::new(self.tr.t("lib.unsaved")).size(13.0).color(WARN)).selectable(false),
                                    );
                                }
                            });
                        });
                        let (mark, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        let c = mark.center();
                        let points = vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)];
                        ui.painter().add(egui::Shape::convex_polygon(points, MID, Stroke::NONE));
                    });
                    let rect = block.response.rect.expand2(egui::vec2(8.0, 0.0));
                    let click = ui
                        .interact(rect, egui::Id::unique("build-menu"), egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if click.hovered() {
                        ui.painter().rect_filled(
                            rect.shrink2(egui::vec2(0.0, 8.0)),
                            8.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                        );
                    }
                    if std::mem::take(&mut self.start_menu) {
                        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&click));
                    }
                    let has_notes = !s.notes.trim().is_empty();
                    let tr = &self.tr;
                    let menu = egui::Popup::menu(&click).gap(4.0).width(260.0).layout(egui::Layout::top_down_justified(egui::Align::Min));
                    menu.show(|ui| {
                        ui.spacing_mut().button_padding = egui::vec2(12.0, 7.0);
                        // Строка меню во всю ширину, с подсветкой под мышью.
                        let mut item = |ui: &mut egui::Ui, key: &str, what: MenuItem| {
                            if ui.selectable_label(false, tr.t(key)).clicked() {
                                picked = Some(what);
                            }
                        };
                        item(ui, "lib.title", MenuItem::Library);
                        item(ui, "char.new", MenuItem::New);
                        item(ui, "import.open", MenuItem::Code);
                        ui.separator();
                        item(ui, "menu.character", MenuItem::Character);
                        item(ui, if has_notes { "menu.notes_filled" } else { "notes.title" }, MenuItem::Notes);
                        item(ui, "share.title", MenuItem::Share);
                        item(ui, "menu.numbers", MenuItem::Numbers);
                        ui.separator();
                        item(ui, "menu.home", MenuItem::Home);
                    });
                }
                None if self.error.is_none() => {
                    ui.label(RichText::new(self.tr.t("app.starting")).color(DIM));
                }
                None => {}
            }
            ui.add_space(22.0);
            for (tab, key) in [
                (Tab::Overview, "tab.overview"),
                (Tab::Tree, "tab.tree"),
                (Tab::Items, "tab.items"),
                (Tab::Skills, "tab.skills"),
                (Tab::Damage, "tab.damage"),
                (Tab::Conditions, "tab.conditions"),
                (Tab::Compare, "tab.compare"),
            ] {
                let title = self.tr.t(key);
                let text = RichText::new(title).color(if self.tab == tab { INK } else { DIM });
                let button = ui.add(egui::Button::new(text).frame(false));
                tabs_end = tabs_end.max(button.rect.right());
                if button.clicked() {
                    self.tab = tab;
                }
                // Текущая вкладка подчёркнута по нижнему краю шапки.
                if self.tab == tab {
                    let y = ui.max_rect().bottom() - 1.0;
                    ui.painter().hline(button.rect.x_range(), y, Stroke::new(1.5, INK));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                window_buttons(ui);
                self.language(ui);
                if self.build.is_some() {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let hint = match self.redo {
                        Some(kind) => {
                            let what = self.tr.t(&format!("undo.{kind}")).to_owned();
                            format!("{} (Ctrl+Y)", self.tr.f("redo.what", &[("what", &what)]))
                        }
                        None => self.tr.t("redo.do").to_owned(),
                    };
                    if arrow_button(ui, self.redo.is_some() && !self.busy, true, &hint) {
                        self.busy = true;
                        self.worker.send(Cmd::Redo);
                    }
                    let hint = match self.undo {
                        Some(kind) => {
                            let what = self.tr.t(&format!("undo.{kind}")).to_owned();
                            format!("{} (Ctrl+Z)", self.tr.f("undo.what", &[("what", &what)]))
                        }
                        None => self.tr.t("undo.none").to_owned(),
                    };
                    if arrow_button(ui, self.undo.is_some() && !self.busy, false, &hint) {
                        self.busy = true;
                        self.worker.send(Cmd::Undo);
                    }
                    ui.add_space(6.0);
                    // Поиск стоит полем с подписью: по нему находится всё остальное. В тесноте остаётся лупа.
                    if search_field(ui, self.tr.t("search.open"), self.short_import) {
                        self.search.show("");
                    }
                    ui.spacing_mut().item_spacing.x = 10.0;
                }
                if self.busy && self.build.is_some() {
                    ui.add(egui::Spinner::new().size(14.0).color(DIM)).on_hover_text(self.tr.t("app.calculating"));
                }
                controls_start = ui.min_rect().left();
            });
        });
        match picked {
            Some(MenuItem::Library) => self.open_library(),
            Some(MenuItem::New) => self.character.show(true),
            Some(MenuItem::Code) => self.import_open = true,
            Some(MenuItem::Character) => self.character.show(false),
            Some(MenuItem::Notes) => self.open_notes(),
            Some(MenuItem::Share) => self.share.show(),
            Some(MenuItem::Numbers) => self.tab = Tab::Numbers,
            Some(MenuItem::Home) => self.go_home(),
            None => {}
        }
        // Вкладки доехали до кнопок справа: шапка ужимается по шагам.
        if tabs_end + 10.0 > controls_start && !self.narrow_name {
            // Сначала уходит название программы, потом поиск сжимается до лупы, потом обрезается имя билда.
            if self.short_import {
                self.narrow_name = true;
            }
            if self.hide_brand {
                self.short_import = true;
            }
            self.hide_brand = true;
            ui.ctx().request_repaint();
        }
    }

    /// Выбор языка. В шапке язык стоит коротким кодом, полные названия видны в списке.
    fn language(&mut self, ui: &mut egui::Ui) {
        let mut chosen = self.tr.lang;
        egui::ComboBox::from_id_salt("lang").selected_text(chosen.code().to_uppercase()).width(48.0).show_ui(ui, |ui| {
            for lang in Lang::ALL {
                ui.selectable_value(&mut chosen, lang, lang.native());
            }
        });
        if chosen != self.tr.lang {
            self.tr = Tr::new(chosen);
            save_lang(chosen);
        }
    }

    /// Возвращает на стартовый экран. Открытый билд остаётся загруженным.
    fn go_home(&mut self) {
        self.home = true;
        self.home_builds = self.library.as_ref().map(Library::list).unwrap_or_default();
    }

    /// Стартовый экран: с чего начать. Код билда, новый билд, пример и свои сохранённые билды.
    fn home_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut action: Option<Replace> = None;
        let mut view_only = false;
        let mut new_build = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width().min(760.0);
            let side = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(side);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(26.0);
                    ui.label(RichText::new(self.tr.t("home.title")).family(display()).size(32.0).variation("wght", 500.0));
                    ui.add_space(2.0);
                    ui.label(RichText::new(self.tr.t("home.points")).size(15.0).color(MID));
                    ui.add_space(18.0);
                    if let Some(e) = &self.error {
                        let text = match e.key {
                            Some(key) => self.tr.t(key).to_owned(),
                            None => self.tr.f("err.other", &[("detail", &e.detail)]),
                        };
                        ui.label(RichText::new(text).color(WARN));
                        ui.add_space(8.0);
                    }
                    let card = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(12).inner_margin(Margin::same(18));
                    card.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(self.tr.t("home.code_title")).size(17.0).variation("wght", 500.0));
                        ui.label(RichText::new(self.tr.t("import.hint")).size(13.0).color(DIM));
                        ui.add_space(6.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.code)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text(self.tr.t("import.placeholder")),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let ready = !self.code.trim().is_empty() && !self.busy && self.build.is_some();
                            if ui.add_enabled(ready, egui::Button::new(self.tr.t("import.load"))).clicked() {
                                action = Some(Replace::Code(self.code.clone()));
                            }
                            if ui.add_enabled(ready, egui::Button::new(self.tr.t("import.view"))).clicked() {
                                view_only = true;
                            }
                        });
                    });
                    ui.add_space(12.0);
                    ui.columns(2, |cols| {
                        let ready = !self.busy && self.build.is_some();
                        for (col, title, text, button) in [
                            (0, "char.new", "home.new_desc", "home.new_go"),
                            (1, "home.example_title", "home.example_desc", "home.example_go"),
                        ] {
                            card.show(&mut cols[col], |ui| {
                                ui.set_width(ui.available_width());
                                // Колонки растягивают содержимое по ширине: внутри карточки оно стоит слева.
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.label(RichText::new(self.tr.t(title)).size(17.0).variation("wght", 500.0));
                                    ui.add(egui::Label::new(RichText::new(self.tr.t(text)).size(13.0).color(DIM)).wrap());
                                    ui.add_space(8.0);
                                    if ui.add_enabled(ready, egui::Button::new(self.tr.t(button))).clicked() {
                                        if col == 0 {
                                            new_build = true;
                                        } else {
                                            action = Some(Replace::Demo);
                                        }
                                    }
                                });
                            });
                        }
                    });
                    if !self.home_builds.is_empty() {
                        ui.add_space(22.0);
                        ui.label(RichText::new(self.tr.t("lib.title")).size(17.0).variation("wght", 500.0));
                        ui.add_space(4.0);
                        for build in &self.home_builds {
                            let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), egui::Sense::click());
                            if response.hovered() {
                                ui.painter().rect_filled(rect, 8.0, Color32::from_rgb(0x16, 0x16, 0x18));
                            }
                            let class = if build.ascendancy.is_empty() || build.ascendancy == "None" {
                                self.tr.name(&build.class).to_owned()
                            } else {
                                format!("{}, {}", self.tr.name(&build.ascendancy), self.tr.name(&build.class))
                            };
                            let mut line = self.tr.f("app.level", &[("class", &class), ("level", &build.level.to_string())]);
                            if !build.skill.is_empty() {
                                line = format!("{line} · {} · {}", self.tr.name(&build.skill), self.tr.num(build.dps, 0));
                            }
                            let painter = ui.painter_at(rect);
                            let left = rect.left() + 12.0;
                            painter.text(
                                egui::pos2(left, rect.top() + 16.0),
                                egui::Align2::LEFT_CENTER,
                                &build.name,
                                egui::FontId::proportional(15.5),
                                INK,
                            );
                            painter.text(
                                egui::pos2(left, rect.top() + 35.0),
                                egui::Align2::LEFT_CENTER,
                                line,
                                egui::FontId::proportional(13.0),
                                DIM,
                            );
                            painter.text(
                                rect.right_center() - egui::vec2(12.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                self.tr.t("lib.open"),
                                egui::FontId::proportional(13.0),
                                MID,
                            );
                            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !self.busy {
                                action = Some(Replace::Saved(build.id.clone()));
                            }
                            let line = egui::Rect::from_min_max(
                                egui::pos2(rect.left(), rect.bottom()),
                                egui::pos2(rect.right(), rect.bottom() + 1.0),
                            );
                            ui.painter().rect_filled(line, 0.0, LINE);
                        }
                    }
                    ui.add_space(24.0);
                });
            });
        });
        if let Some(action) = action {
            self.leave_home = true;
            self.replace(&ctx, action);
        }
        if view_only {
            self.leave_home = true;
            self.view(self.code.clone());
        }
        if new_build {
            self.character.show(true);
        }
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        let Some((s, _)) = &self.build else {
            ui.label(RichText::new(self.tr.t("side.empty")).color(DIM));
            return;
        };
        let tr = &self.tr;
        let data = self.overview.data();
        let dps = [s.stat("CombinedDPS"), s.stat("TotalDPS")].into_iter().fold(0.0, f64::max);
        let mut why = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            // Главное число билда: урон основного умения и из чего он состоит.
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                let skill = if s.main_skill.is_empty() { tr.t("side.no_skill") } else { tr.name(&s.main_skill) };
                caps(ui, &format!("{skill}{}", tr.t("side.dps")));
                ui.label(RichText::new(tr.num(dps, 0)).family(display()).size(50.0).variation("wght", 500.0));
                if let Some(d) = data.map(|d| &d.damage).filter(|d| !d.empty && d.hit > 0.0) {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 5.0), egui::Sense::hover());
                    let mut x = rect.left();
                    for t in &d.types {
                        let w = rect.width() * (t.hit / d.hit) as f32;
                        let part = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2((w - 2.0).max(1.0), 4.0));
                        ui.painter().rect_filled(part, 2.0, element_color(&t.kind));
                        x += w;
                    }
                    ui.add_space(2.0);
                    for t in &d.types {
                        let share = format!("{}%", tr.num(t.hit / d.hit * 100.0, 0));
                        stat_row(
                            ui,
                            Some(element_color(&t.kind)),
                            tr.t(element_key(&t.kind)),
                            &tr.num(t.hit / d.hit * dps, 0),
                            Some(&share),
                            INK,
                        );
                    }
                }
                ui.add_space(6.0);
                if self.tab != Tab::Damage && ui.button(tr.t("side.why")).clicked() {
                    why = true;
                }
            });

            let life = Color32::from_rgb(0xe8, 0x7a, 0x74);
            let shield = Color32::from_rgb(0x8f, 0xc3, 0xf0);
            let mana = Color32::from_rgb(0x8a, 0xa0, 0xf5);
            let green = Color32::from_rgb(0x7c, 0xc8, 0x8a);
            let sand = Color32::from_rgb(0xd9, 0xc7, 0x8f);
            let hit = [
                ("stat.avg_hit", "AverageHit", 0, "", None),
                ("stat.rate", "Speed", 2, "", None),
                ("stat.crit", "CritChance", 1, "%", None),
                ("stat.crit_mult", "CritMultiplier", 2, "×", None),
                ("stat.cost", "ManaCost", 0, "", None),
            ];
            let pools = [
                ("stat.life", "Life", 0, "", Some(life)),
                ("stat.es", "EnergyShield", 0, "", Some(shield)),
                ("stat.mana", "Mana", 0, "", Some(mana)),
                ("stat.spirit", "Spirit", 0, "", Some(sand)),
                ("stat.armour", "Armour", 0, "", Some(sand)),
                ("stat.evasion", "Evasion", 0, "", Some(green)),
                ("side.ehp", "TotalEHP", 0, "", Some(INK)),
            ];
            let res = [
                ("res.fire", "FireResist", 0, "%", Some(element_color("Fire"))),
                ("res.cold", "ColdResist", 0, "%", Some(element_color("Cold"))),
                ("res.lightning", "LightningResist", 0, "%", Some(element_color("Lightning"))),
                ("res.chaos", "ChaosResist", 0, "%", Some(element_color("Chaos"))),
            ];
            let attrs =
                [("attr.str", "Str", 0, "", Some(life)), ("attr.dex", "Dex", 0, "", Some(green)), ("attr.int", "Int", 0, "", Some(shield))];
            section(ui, tr, "side.hit", s, &hit);
            section(ui, tr, "side.pools", s, &pools);
            section(ui, tr, "side.res", s, &res);
            // Какой удар выдержит персонаж по каждому виду урона.
            if let Some(o) = data.map(|d| &d.overview).filter(|o| !o.max_hits.is_empty()) {
                card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;
                    caps(ui, tr.t("side.maxhit"));
                    for m in &o.max_hits {
                        let resist = format!("{}%", tr.num(m.resist, 0));
                        stat_row(ui, Some(element_color(&m.kind)), tr.t(element_key(&m.kind)), &tr.num(m.hit, 0), Some(&resist), INK);
                    }
                });
            }
            section(ui, tr, "side.attrs", s, &attrs);
        });
        if why {
            self.tab = Tab::Damage;
        }
    }

    fn center(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.error {
            let text = match e.key {
                Some(key) => self.tr.t(key).to_owned(),
                None => self.tr.f("err.other", &[("detail", &e.detail)]),
            };
            ui.label(RichText::new(text).color(WARN));
            ui.add_space(10.0);
        }
        if self.build.is_none() {
            if self.error.is_none() {
                ui.label(RichText::new(self.tr.t("all.loading")).color(DIM));
            }
            return;
        }
        if self.tab == Tab::Tree {
            match &mut self.tree {
                Some(tree) => {
                    let wish = tree.ui(ui, &self.tr);
                    self.tree_wish(wish);
                }
                None => {
                    ui.label(RichText::new(self.tr.t("all.tree_loading")).color(DIM));
                }
            }
            return;
        }
        if self.tab == Tab::Conditions {
            let wish = self.config.ui(ui, &self.tr, self.busy);
            if wish.load {
                self.worker.send(Cmd::Config);
            }
            if let Some((var, value)) = wish.set {
                self.busy = true;
                self.worker.send(Cmd::SetConfig(var, value));
            }
            return;
        }
        if self.tab == Tab::Compare && self.viewing.is_some() {
            ui.label(RichText::new(self.tr.t("view.cmp_hint")).color(DIM));
            return;
        }
        if self.tab == Tab::Compare {
            let wish = self.compare.ui(ui, &self.tr, &mut self.art, self.overview.art(), self.busy);
            if let Some((left, right)) = wish.cards {
                self.worker.send(Cmd::CompareCards(left, right));
            }
            if wish.open_tree {
                if let (Some(tree), Some(nodes)) = (&mut self.tree, self.compare.other_nodes()) {
                    tree.set_overlay(Some(nodes));
                    self.tree_popup = true;
                }
            }
            if let Some(code) = wish.compare {
                self.error = None;
                self.worker.send(Cmd::Compare(code));
            }
            if let Some(part) = wish.take {
                self.busy = true;
                self.worker.send(Cmd::Take(part));
            }
            if let Some(code) = wish.view {
                self.view(code);
            }
            return;
        }
        if self.tab == Tab::Damage {
            if self.damage.ui(ui, &self.tr) {
                self.worker.send(Cmd::Damage);
            }
            return;
        }
        if self.tab == Tab::Skills {
            let wish = self.skills.ui(ui, &self.tr, &mut self.art, self.busy);
            if let Some(detail) = wish.load {
                self.worker.send(Cmd::Skills(detail));
            }
            if let Some(group) = wish.options {
                self.worker.send(Cmd::SupportOptions(group));
            }
            if wish.names {
                self.worker.send(Cmd::ActiveSkills);
            }
            let change = wish
                .add_support
                .map(|(group, name)| Cmd::AddSupport(group, name))
                .or(wish.remove_gem.map(|(group, slot)| Cmd::RemoveGem(group, slot)))
                .or(wish.level.map(|(group, slot, level)| Cmd::GemLevel(group, slot, level)))
                .or(wish.quality.map(|(group, slot, quality)| Cmd::GemQuality(group, slot, quality)))
                .or(wish.enabled.map(|(group, slot, enabled)| Cmd::GemEnabled(group, slot, enabled)))
                .or(wish.add_skill.map(Cmd::AddSkill))
                .or(wish.remove_group.map(Cmd::RemoveGroup))
                .or(wish.main.map(Cmd::MainSkill));
            if let Some(cmd) = change {
                self.busy = true;
                self.worker.send(cmd);
            }
            return;
        }
        if self.tab == Tab::Items {
            let wish = self.items.ui(ui, &self.tr, &mut self.art, self.busy);
            if let Some(slot) = wish.craft.bases {
                self.worker.send(Cmd::CraftBases(slot));
            }
            if let Some((slot, base, picks)) = wish.craft.craft {
                self.worker.send(Cmd::Craft(slot, base, picks));
            }
            if let Some((slot, base)) = wish.craft.fill {
                self.worker.send(Cmd::CraftFill(slot, base));
            }
            if let Some((slot, raw)) = wish.craft.equip {
                self.busy = true;
                self.worker.send(Cmd::Equip(slot, raw));
            }
            if wish.slots {
                self.worker.send(Cmd::Slots);
            }
            if let Some(slot) = wish.detail {
                self.worker.send(Cmd::Item(slot));
            }
            if let Some((slot, text)) = wish.try_item {
                self.worker.send(Cmd::TryItem(slot, text));
            }
            if let Some((slot, text)) = wish.equip {
                self.busy = true;
                self.worker.send(Cmd::Equip(slot, text));
            }
            return;
        }
        if self.tab == Tab::Overview {
            let Some((s, demo)) = &self.build else { return };
            let (name, class_line) = build_title(&self.tr, s, *demo);
            let wish = self.overview.ui(ui, &self.tr, &mut self.art, &name, &class_line, self.busy);
            match wish.go {
                Some(Go::Slot(slot)) => {
                    self.items.select(slot);
                    self.tab = Tab::Items;
                }
                Some(Go::MainSkill(index)) => {
                    self.busy = true;
                    self.worker.send(Cmd::MainSkill(index));
                }
                Some(Go::Equip(slot, raw)) => {
                    self.busy = true;
                    self.worker.send(Cmd::Equip(slot, raw));
                }
                Some(Go::Node(id)) => {
                    self.busy = true;
                    self.worker.send(Cmd::Toggle(id));
                }
                Some(Go::Character) => self.character.show(false),
                None => {}
            }
            return;
        }
        let Some((s, demo)) = &self.build else { return };
        ui.label(RichText::new(self.tr.t("all.title")).family(display()).size(22.0).variation("wght", 500.0));
        let about = self.tr.t(if *demo { "all.about_example" } else { "all.about" });
        ui.label(RichText::new(about).color(DIM));
        ui.add_space(10.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(self.tr.t("all.filter")).desired_width(380.0));
        ui.add_space(8.0);

        let needle = self.filter.trim().to_lowercase();
        let rows: Vec<(&String, &f64)> =
            s.stats.iter().filter(|(k, v)| **v != 0.0 && (needle.is_empty() || k.to_lowercase().contains(&needle))).collect();
        ui.label(RichText::new(self.tr.f("all.shown", &[("n", &rows.len().to_string())])).size(13.0).color(DIM));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width();
            let cols = ((width / 330.0).floor() as usize).clamp(1, 4);
            egui::Grid::new("all").num_columns(cols * 2).spacing([18.0, 5.0]).min_col_width(80.0).show(ui, |ui| {
                for (i, (k, v)) in rows.iter().enumerate() {
                    ui.label(RichText::new(k.as_str()).color(MID));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(26.0);
                        ui.label(self.tr.num(**v, if v.fract() == 0.0 { 0 } else { 2 }));
                    });
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    }

    /// Окно «Открыть код билда».
    fn import_window(&mut self, ctx: &egui::Context) {
        if !self.import_open {
            return;
        }
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        let mut close = false;
        let mut load = false;
        let mut view = false;
        let modal = egui::Modal::new(egui::Id::unique("import")).frame(frame).show(ctx, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.tr.t("import.open")).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(self.tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.label(RichText::new(self.tr.t("import.hint")).size(13.0).color(DIM));
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.code)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text(self.tr.t("import.placeholder")),
            );
            if let Some(e) = &self.error {
                let text = match e.key {
                    Some(key) => self.tr.t(key).to_owned(),
                    None => self.tr.f("err.other", &[("detail", &e.detail)]),
                };
                ui.label(RichText::new(text).size(13.0).color(WARN));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ready = !self.code.trim().is_empty() && !self.busy;
                load = ui.add_enabled(ready, egui::Button::new(self.tr.t("import.load"))).clicked();
                view = ui.add_enabled(ready, egui::Button::new(self.tr.t("import.view"))).clicked();
            });
            ui.add_space(2.0);
            ui.label(RichText::new(self.tr.t("import.view_note")).size(13.0).color(DIM));
        });
        if load {
            self.replace(ctx, Replace::Code(self.code.clone()));
        } else if view {
            self.import_open = false;
            self.view(self.code.clone());
        } else if close || modal.should_close() {
            self.import_open = false;
        }
    }
}

/// Название билда и строка «класс, уровень» для шапки и карточки.
fn build_title(tr: &Tr, s: &Summary, demo: bool) -> (String, String) {
    let name = if demo {
        tr.t("app.example")
    } else if s.name.is_empty() {
        tr.t("app.from_code")
    } else if s.name == exile_lens_engine::NEW_BUILD_NAME {
        tr.t("char.new")
    } else {
        &s.name
    };
    let class = if s.ascendancy.is_empty() || s.ascendancy == "None" {
        tr.name(&s.class).to_owned()
    } else {
        format!("{}, {}", tr.name(&s.ascendancy), tr.name(&s.class))
    };
    (name.to_owned(), tr.f("app.level", &[("class", &class), ("level", &s.level.to_string())]))
}

/// Пункты меню билда.
enum MenuItem {
    Library,
    New,
    Code,
    Character,
    Notes,
    Share,
    Numbers,
    Home,
}

/// Поле поиска в шапке: лупа, подпись и сочетание клавиш. В тесноте остаётся одна лупа. Возвращает нажатие.
fn search_field(ui: &mut egui::Ui, label: &str, compact: bool) -> bool {
    if compact {
        return search_button(ui, &format!("{label} (Ctrl+K)"));
    }
    let font = egui::FontId::proportional(14.0);
    let text = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), DIM);
    let keys = ui.painter().layout_no_wrap("Ctrl+K".to_owned(), egui::FontId::proportional(12.0), Color32::from_rgb(0x6a, 0x6a, 0x66));
    let width = 34.0 + text.size().x + 22.0 + keys.size().x + 12.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 32.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let painter = ui.painter();
    let hovered = response.hovered();
    painter.rect_filled(rect, 8.0, if hovered { Color32::from_rgb(0x22, 0x22, 0x24) } else { FIELD });
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let stroke = Stroke::new(1.5, if hovered { INK } else { MID });
    let center = egui::pos2(rect.left() + 16.0, rect.center().y - 1.0);
    painter.circle_stroke(center, 4.6, stroke);
    painter.line_segment([center + egui::vec2(3.4, 3.4), center + egui::vec2(7.0, 7.0)], stroke);
    painter.galley(egui::pos2(rect.left() + 34.0, rect.center().y - text.size().y / 2.0), text, DIM);
    painter.galley(egui::pos2(rect.right() - 12.0 - keys.size().x, rect.center().y - keys.size().y / 2.0), keys, DIM);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Кнопка с лупой: открывает общий поиск. Возвращает, нажата ли она.
fn search_button(ui: &mut egui::Ui, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let response = response.on_hover_text(hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 8.0, Color32::from_rgb(0x2a, 0x2a, 0x2c));
    }
    let stroke = Stroke::new(1.6, if response.hovered() { INK } else { MID });
    let center = rect.center() - egui::vec2(1.5, 1.5);
    painter.circle_stroke(center, 5.2, stroke);
    painter.line_segment([center + egui::vec2(3.9, 3.9), center + egui::vec2(8.0, 8.0)], stroke);
    response.clicked()
}

/// Кнопка со стрелкой по дуге: назад или, зеркально, вперёд. Возвращает, нажата ли она.
fn arrow_button(ui: &mut egui::Ui, enabled: bool, forward: bool, hint: &str) -> bool {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), sense);
    let response = response.on_hover_text(hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, hint));
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.rect_filled(rect, 8.0, Color32::from_rgb(0x2a, 0x2a, 0x2c));
    }
    let color = if !enabled {
        Color32::from_rgb(0x4a, 0x4a, 0x4c)
    } else if response.hovered() {
        INK
    } else {
        MID
    };
    let side = if forward { -1.0 } else { 1.0 };
    let center = rect.center() + egui::vec2(0.0, 1.0);
    let radius = 6.5;
    let at = |deg: f32| {
        let a = deg.to_radians();
        center + egui::vec2(a.cos() * radius * side, a.sin() * radius)
    };
    // Дуга начинается слева сверху и идёт по часовой стрелке, наконечник стоит в её начале.
    let arc: Vec<egui::Pos2> = (0..=26).map(|i| at(215.0 + i as f32 * 10.0)).collect();
    painter.add(egui::Shape::line(arc, Stroke::new(1.6, color)));
    let start = at(215.0);
    let a = 215.0_f32.to_radians();
    let along = egui::vec2(a.sin() * side, -a.cos());
    let across = egui::vec2(a.cos() * side, a.sin());
    let head = vec![start + along * 5.0, start + across * 3.6, start - across * 3.6];
    painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
    enabled && response.clicked()
}

/// Строка показателя: цветная метка, название, значение и приписка перед ним.
fn stat_row(ui: &mut egui::Ui, dot: Option<Color32>, label: &str, value: &str, note: Option<&str>, value_color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        if let Some(color) = dot {
            let (mark, _) = ui.allocate_exact_size(egui::vec2(7.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(mark.center(), 3.0, color);
        }
        ui.label(RichText::new(label).color(MID));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).color(value_color).variation("wght", 500.0));
            if let Some(note) = note {
                ui.label(RichText::new(note).size(13.0).color(DIM));
            }
        });
    });
}

/// Карточка с показателями одного раздела. Нулевые показатели не показываются.
fn section(ui: &mut egui::Ui, tr: &Tr, title: &str, s: &Summary, rows: &[(&str, &str, usize, &str, Option<Color32>)]) {
    let shown: Vec<_> = rows.iter().filter(|r| s.stat(r.1) != 0.0).collect();
    if shown.is_empty() {
        return;
    }
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        caps(ui, tr.t(title));
        for (label, key, decimals, unit, dot) in shown {
            let value = s.stat(key);
            let text = format!("{}{}", tr.num(value, *decimals), unit);
            // Отрицательное значение, например сопротивление ниже нуля, выделено.
            stat_row(ui, *dot, tr.t(label), &text, None, if value < 0.0 { WARN } else { INK });
        }
    });
}
