//! Окно приложения в стиле «Графит».

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Result};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Frame, Margin, RichText, Stroke};
use exile_lens_engine::Summary;

use crate::paths;
use crate::tree_view::TreeView;
use crate::worker::{Cmd, Reply, Worker};

pub const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
pub const PANEL: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0f);
pub const FIELD: Color32 = Color32::from_rgb(0x14, 0x14, 0x15);
pub const LINE: Color32 = Color32::from_rgb(0x24, 0x24, 0x26);
pub const INK: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf1);
pub const MID: Color32 = Color32::from_rgb(0xb3, 0xb3, 0xaf);
pub const DIM: Color32 = Color32::from_rgb(0x8b, 0x8b, 0x87);
pub const WARN: Color32 = Color32::from_rgb(0xea, 0xb6, 0x76);
pub const UP: Color32 = Color32::from_rgb(0x86, 0xe0, 0xae);

/// С чем открыть окно: нужно для снимков и для запуска сразу с билдом.
#[derive(Default)]
pub struct Start {
    pub screenshot: Option<PathBuf>,
    pub code: Option<String>,
    pub tree: bool,
    pub hover: Option<u32>,
    /// Взять этот узел сразу после загрузки, тем же путём, что и клик.
    pub take: Option<u32>,
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Overview,
    Tree,
}

pub fn run(start: Start) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Exile Lens")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([920.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("Exile Lens", options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, start)))))
        .map_err(|e| anyhow!("окно не открылось: {e}"))
}

fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("golos".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/GolosText.ttf"))));
    fonts.font_data.insert("geologica".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Geologica.ttf"))));
    fonts.families.insert(FontFamily::Proportional, vec!["golos".into()]);
    fonts.families.insert(FontFamily::Monospace, vec!["golos".into()]);
    fonts.families.insert(display(), vec!["geologica".into(), "golos".into()]);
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

struct App {
    worker: Worker,
    build: Option<(Summary, bool)>,
    tree_state: exile_lens_engine::TreeState,
    tree: Option<TreeView>,
    tab: Tab,
    start_hover: Option<u32>,
    start_take: Option<u32>,
    busy: bool,
    error: Option<String>,
    import_open: bool,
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
        worker.send(start.code.map_or(Cmd::Demo, Cmd::LoadCode));
        App {
            worker,
            build: None,
            tree_state: Default::default(),
            tree: None,
            tab: if start.tree { Tab::Tree } else { Tab::Overview },
            start_hover: start.hover,
            start_take: start.take,
            busy: true,
            error: None,
            import_open: false,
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
                            self.tree = None;
                            if !is_demo {
                                self.import_open = false;
                                self.code.clear();
                            }
                        }
                        None => {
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
                }
                Reply::Preview { id, preview } => {
                    if let Some(t) = &mut self.tree {
                        t.set_preview(id, preview);
                    }
                }
                Reply::Failed(e) => {
                    self.busy = false;
                    self.error = Some(e);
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
        let tree_ready = self.tab != Tab::Tree || (!self.busy && self.tree.as_ref().is_some_and(|t| t.settled()));
        if (self.build.is_some() && tree_ready) || self.error.is_some() {
            shot.frames_ready += 1;
        }
        if shot.frames_ready == 5 && !shot.asked {
            shot.asked = true;
            let (path, done, wake) = (shot.path.clone(), shot.done.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.resolution();
                match image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) {
                    Some(png) => {
                        if let Err(e) = png.save(&path) {
                            eprintln!("не удалось сохранить снимок: {e}");
                        }
                    }
                    None => eprintln!("снимок окна пришёл в неожиданном виде"),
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
        self.screenshot(&ctx);

        egui::Panel::top("top")
            .exact_size(64.0)
            .show_separator_line(true)
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(24, 0)))
            .show(ui, |ui| self.top(ui));
        egui::Panel::left("stats")
            .exact_size(300.0)
            .resizable(false)
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(22, 18)))
            .show(ui, |ui| self.side(ui));
        egui::CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(26, 22))).show(ui, |ui| self.center(ui));
    }
}

impl App {
    fn top(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("Exile Lens").family(display()).size(19.0).variation("wght", 500.0));
            ui.add_space(18.0);
            match &self.build {
                Some((s, demo)) => {
                    let name = if *demo {
                        "Пример: Искра"
                    } else if s.name.is_empty() {
                        "Билд из кода"
                    } else {
                        &s.name
                    };
                    ui.vertical(|ui| {
                        ui.add_space(12.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(name).variation("wght", 500.0));
                        let class = if s.ascendancy.is_empty() || s.ascendancy == "None" {
                            s.class.clone()
                        } else {
                            format!("{}, {}", s.ascendancy, s.class)
                        };
                        ui.label(RichText::new(format!("{class}, {} уровень", s.level)).size(13.0).color(DIM));
                    });
                }
                None if self.error.is_none() => {
                    ui.label(RichText::new("Запускаю движок расчёта…").color(DIM));
                }
                None => {}
            }
            ui.add_space(26.0);
            for (tab, title) in [(Tab::Overview, "Обзор"), (Tab::Tree, "Дерево")] {
                let text = RichText::new(title).color(if self.tab == tab { INK } else { DIM });
                if ui.add(egui::Button::new(text).frame(false)).clicked() {
                    self.tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.import_open { "Закрыть" } else { "Открыть код билда" };
                if ui.button(label).clicked() {
                    self.import_open = !self.import_open;
                }
                if self.busy && self.build.is_some() {
                    ui.label(RichText::new("Считаю…").color(DIM));
                }
            });
        });
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        let Some((s, _)) = &self.build else {
            ui.label(RichText::new("Здесь появятся урон и запас персонажа.").color(DIM));
            return;
        };
        let skill = if s.main_skill.is_empty() { "Умение не выбрано" } else { &s.main_skill };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new(skill).variation("wght", 500.0));
            ui.label(RichText::new(", урон в секунду").color(DIM));
        });
        let dps = [s.stat("CombinedDPS"), s.stat("TotalDPS")].into_iter().fold(0.0, f64::max);
        ui.label(RichText::new(num(dps, 0)).family(display()).size(58.0).variation("wght", 500.0));
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            section(
                ui,
                "Удар",
                s,
                &[
                    ("Средний удар", "AverageHit", 0, ""),
                    ("Ударов в секунду", "Speed", 2, ""),
                    ("Шанс крита", "CritChance", 1, "%"),
                    ("Множитель крита", "CritMultiplier", 2, "×"),
                    ("Стоимость, маны", "ManaCost", 0, ""),
                ],
            );
            section(
                ui,
                "Запас",
                s,
                &[
                    ("Здоровье", "Life", 0, ""),
                    ("Энергощит", "EnergyShield", 0, ""),
                    ("Мана", "Mana", 0, ""),
                    ("Дух", "Spirit", 0, ""),
                    ("Броня", "Armour", 0, ""),
                    ("Уклонение", "Evasion", 0, ""),
                ],
            );
            section(
                ui,
                "Сопротивления",
                s,
                &[
                    ("Огонь", "FireResist", 0, "%"),
                    ("Холод", "ColdResist", 0, "%"),
                    ("Молния", "LightningResist", 0, "%"),
                    ("Хаос", "ChaosResist", 0, "%"),
                ],
            );
            section(ui, "Характеристики", s, &[("Сила", "Str", 0, ""), ("Ловкость", "Dex", 0, ""), ("Интеллект", "Int", 0, "")]);
        });
    }

    fn center(&mut self, ui: &mut egui::Ui) {
        if self.import_open {
            self.import(ui);
            ui.add_space(14.0);
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(WARN));
            ui.add_space(10.0);
        }
        if self.build.is_none() {
            if self.error.is_none() {
                ui.label(RichText::new("Загружаю данные игры, это занимает пару секунд.").color(DIM));
            }
            return;
        }
        if self.tab == Tab::Tree {
            match &mut self.tree {
                Some(tree) => {
                    let wish = tree.ui(ui);
                    if let Some(id) = wish.toggle {
                        self.busy = true;
                        self.worker.send(Cmd::Toggle(id));
                    }
                    if let Some(id) = wish.preview {
                        self.worker.send(Cmd::Preview(id));
                    }
                }
                None => {
                    ui.label(RichText::new("Готовлю дерево…").color(DIM));
                }
            }
            return;
        }
        let Some((s, demo)) = &self.build else { return };
        ui.label(RichText::new("Все числа расчёта").family(display()).size(22.0).variation("wght", 500.0));
        let about = if *demo {
            "Это билд-пример. Нажми «Открыть код билда» и вставь код из Path of Building 2, чтобы увидеть свой."
        } else {
            "Числа считает движок Path of Building 2, поэтому они совпадают с оригиналом."
        };
        ui.label(RichText::new(about).color(DIM));
        ui.add_space(10.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Найти показатель, например Life или DPS").desired_width(380.0));
        ui.add_space(8.0);

        let needle = self.filter.trim().to_lowercase();
        let rows: Vec<(&String, &f64)> =
            s.stats.iter().filter(|(k, v)| **v != 0.0 && (needle.is_empty() || k.to_lowercase().contains(&needle))).collect();
        ui.label(RichText::new(format!("Показано: {}. Нулевые скрыты.", rows.len())).size(13.0).color(DIM));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width();
            let cols = ((width / 330.0).floor() as usize).clamp(1, 4);
            egui::Grid::new("all").num_columns(cols * 2).spacing([18.0, 5.0]).min_col_width(80.0).show(ui, |ui| {
                for (i, (k, v)) in rows.iter().enumerate() {
                    ui.label(RichText::new(k.as_str()).color(MID));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(26.0);
                        ui.label(num(**v, if v.fract() == 0.0 { 0 } else { 2 }));
                    });
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    }

    fn import(&mut self, ui: &mut egui::Ui) {
        Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(10).inner_margin(Margin::same(16)).show(ui, |ui| {
            ui.label(RichText::new("Код билда").variation("wght", 500.0));
            ui.label(RichText::new("В Path of Building 2 он лежит в разделе Import/Export, кнопка Generate.").size(13.0).color(DIM));
            ui.add_space(4.0);
            ui.add(egui::TextEdit::multiline(&mut self.code).desired_rows(3).desired_width(f32::INFINITY).hint_text("Вставь код сюда"));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = !self.code.trim().is_empty() && !self.busy;
                if ui.add_enabled(ready, egui::Button::new("Открыть билд")).clicked() {
                    self.busy = true;
                    self.error = None;
                    self.worker.send(Cmd::LoadCode(self.code.clone()));
                }
                if ui.button("Вернуть пример").clicked() && !self.busy {
                    self.busy = true;
                    self.worker.send(Cmd::Demo);
                }
            });
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str, s: &Summary, rows: &[(&str, &str, usize, &str)]) {
    let shown: Vec<_> = rows.iter().filter(|r| s.stat(r.1) != 0.0).collect();
    if shown.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(13.0).color(DIM));
    for (label, key, decimals, unit) in shown {
        ui.horizontal(|ui| {
            ui.label(RichText::new(*label).color(MID));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{}{}", num(s.stat(key), *decimals), unit));
            });
        });
    }
}

/// Число по-русски: разряды через пробел, дробная часть через запятую.
pub fn num(v: f64, decimals: usize) -> String {
    let text = format!("{:.*}", decimals, v.abs());
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    let zero = int.chars().all(|c| c == '0') && frac.chars().all(|c| c == '0');
    let sign = if v < 0.0 && !zero { "−" } else { "" };
    if frac.is_empty() {
        format!("{sign}{out}")
    } else {
        format!("{sign}{out},{frac}")
    }
}

#[cfg(test)]
mod tests {
    use super::num;

    #[test]
    fn numbers_read_like_russian_text() {
        assert_eq!(num(5319.4, 0), "5\u{a0}319");
        assert_eq!(num(1234567.0, 0), "1\u{a0}234\u{a0}567");
        assert_eq!(num(14.94, 1), "14,9");
        assert_eq!(num(-12.0, 0), "−12");
        assert_eq!(num(-0.001, 2), "0,00");
        assert_eq!(num(999.0, 0), "999");
    }
}
