//! «Поделиться»: карточка билда одной картинкой и код билда для другого игрока.
//!
//! Картинка это снимок самой карточки из окна: что видно на экране, то и сохраняется.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, Frame, Margin, Rect, RichText, Stroke, Vec2};
use exile_lens_engine::Summary;

use crate::art::{unique_name, Art};
use crate::i18n::Tr;
use crate::overview_view::{element_color, element_key, OverviewData};
use crate::tree_view::TreeView;
use crate::ui::{display, BG, DIM, INK, LINE, MID, PANEL, UP, WARN};

const CARD: Vec2 = Vec2::new(860.0, 440.0);
const CARD_FILL: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0d);

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Copy,
    Save,
}

/// Что нужно карточке от приложения.
pub struct Sources<'a> {
    pub tr: &'a Tr,
    pub name: &'a str,
    pub class_line: &'a str,
    pub summary: &'a Summary,
    pub overview: Option<&'a OverviewData>,
    pub class_art: Option<&'a egui::TextureHandle>,
    pub tree: Option<&'a TreeView>,
}

#[derive(Default)]
pub struct Wish {
    /// Нужен код билда: приложение попросит его у движка и положит в буфер обмена.
    pub code: bool,
}

#[derive(Default)]
pub struct ShareView {
    pub open: bool,
    /// Действие ждёт снимка окна. Кадр со снимком должен быть уже с карточкой на экране.
    pending: Option<Action>,
    asked: bool,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    card: Option<Rect>,
    /// Сообщение под кнопками и признак, что всё получилось.
    message: Option<(String, bool)>,
    /// Сохранить картинку сразу после открытия. Нужно для проверки из командной строки.
    pub save_now: bool,
    /// Куда легла последняя сохранённая картинка.
    pub saved: Option<PathBuf>,
}

impl ShareView {
    pub fn show(&mut self) {
        self.open = true;
        self.message = None;
        self.pending = None;
        self.asked = false;
    }

    pub fn code_copied(&mut self, tr: &Tr) {
        self.message = Some((tr.t("share.copied_code").to_owned(), true));
    }

    /// Окно ничего не ждёт. Нужно для снимков окна.
    pub fn settled(&self) -> bool {
        !self.open || (self.pending.is_none() && !self.save_now)
    }

    pub fn ui(&mut self, ctx: &egui::Context, art: &mut Art, src: &Sources) -> Wish {
        let mut wish = Wish::default();
        if !self.open {
            return wish;
        }
        let tr = src.tr;
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(14).inner_margin(Margin::same(18));
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("share")).frame(frame).show(ctx, |ui| {
            ui.set_width(CARD.x);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.t("share.title")).family(display()).size(19.0).variation("wght", 500.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr.t("import.close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(10.0);
            self.card = Some(card(ui, art, src));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let free = self.pending.is_none();
                if ui.add_enabled(free, egui::Button::new(tr.t("share.copy_image"))).clicked() {
                    self.pending = Some(Action::Copy);
                }
                if ui.add_enabled(free, egui::Button::new(tr.t("share.save_image"))).clicked() {
                    self.pending = Some(Action::Save);
                }
                if ui.button(tr.t("share.copy_code")).clicked() {
                    wish.code = true;
                }
            });
            if let Some((text, good)) = &self.message {
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(if *good { UP } else { WARN })).wrap());
            }
        });
        if close || modal.should_close() {
            self.open = false;
            return wish;
        }
        // Картинки вещей ещё скачиваются: сохранение из командной строки ждёт их.
        if self.save_now && self.pending.is_none() && !art.busy() && src.overview.is_some() && src.tree.is_some() {
            self.save_now = false;
            self.pending = Some(Action::Save);
        }
        self.work(ctx, src);
        wish
    }

    /// Просит снимок окна и, когда он пришёл, вырезает из него карточку.
    fn work(&mut self, ctx: &egui::Context, src: &Sources) {
        let Some(action) = self.pending else { return };
        if !self.asked {
            self.asked = true;
            let (slot, wake) = (self.shot.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some(image);
                }
                wake.request_repaint();
            })));
            ctx.request_repaint();
            return;
        }
        let Some(image) = self.shot.lock().ok().and_then(|mut slot| slot.take()) else { return };
        self.pending = None;
        self.asked = false;
        let Some(rect) = self.card else { return };
        let picture = image.region(&rect, Some(ctx.pixels_per_point()));
        let tr = src.tr;
        self.message = Some(match action {
            Action::Copy => {
                ctx.copy_image(picture);
                (tr.t("share.copied_image").to_owned(), true)
            }
            Action::Save => match save(&picture, src) {
                Ok(path) => {
                    let text = tr.f("share.saved", &[("path", &path.display().to_string())]);
                    self.saved = Some(path);
                    (text, true)
                }
                Err(e) => (tr.f("share.failed", &[("detail", &e)]), false),
            },
        });
    }
}

/// Папка для картинок билдов: «Изображения» пользователя, а если её нет, папка данных программы.
fn pictures_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("EXILE_LENS_SHARE_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    match home.map(|h| h.join("Pictures")).filter(|p| p.is_dir()) {
        Some(pictures) => pictures.join("Exile Lens"),
        None => crate::paths::data_dir().join("share"),
    }
}

fn save(picture: &egui::ColorImage, src: &Sources) -> Result<PathBuf, String> {
    let dir = pictures_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Имя из умения и урона: по нему картинку легко найти. Существующие файлы не затираются.
    let skill: String =
        src.summary.main_skill.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let stem = format!("exile-lens-{}-{:.0}", if skill.is_empty() { "build" } else { &skill }, dps(src.summary));
    let path = (0..1000)
        .map(|n| dir.join(if n == 0 { format!("{stem}.png") } else { format!("{stem}-{n}.png") }))
        .find(|p| !p.exists())
        .ok_or_else(|| "too many pictures with the same name".to_owned())?;
    let [w, h] = picture.resolution();
    let png = image::RgbaImage::from_raw(w as u32, h as u32, picture.as_raw().to_vec())
        .ok_or_else(|| "the picture has an unexpected shape".to_owned())?;
    png.save(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn dps(summary: &Summary) -> f64 {
    summary.stat("CombinedDPS").max(summary.stat("TotalDPS"))
}

/// Рисует карточку билда и возвращает место, которое она заняла.
fn card(ui: &mut egui::Ui, art: &mut Art, src: &Sources) -> Rect {
    let tr = src.tr;
    let (rect, _) = ui.allocate_exact_size(CARD, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, CARD_FILL);
    let text = |pos: egui::Pos2, align: egui::Align2, s: &str, size: f32, color: Color32| {
        painter.text(pos, align, s, egui::FontId::proportional(size), color)
    };

    // Слева картина класса во всю высоту, снизу на ней имя билда.
    let left = Rect::from_min_size(rect.min, Vec2::new(300.0, rect.height()));
    if let Some(class_art) = src.class_art {
        // Картина вписана в круг с тёмными углами: берём её середину, чтобы круга не было видно.
        let tall = 0.84;
        let wide = tall * left.width() / left.height();
        let uv = Rect::from_min_max(egui::pos2(0.5 - wide / 2.0, 0.05), egui::pos2(0.5 + wide / 2.0, 0.05 + tall));
        let corners = egui::CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 };
        egui::Image::new(class_art).uv(uv).corner_radius(corners).paint_at(ui, left);
        let mut shade = egui::Mesh::default();
        let dark = Color32::from_rgba_unmultiplied(CARD_FILL.r(), CARD_FILL.g(), CARD_FILL.b(), 240);
        let clear = Color32::from_rgba_unmultiplied(CARD_FILL.r(), CARD_FILL.g(), CARD_FILL.b(), 0);
        for (y, color) in [(left.top() + left.height() * 0.45, clear), (left.bottom(), dark)] {
            shade.colored_vertex(egui::pos2(left.left(), y), color);
            shade.colored_vertex(egui::pos2(left.right(), y), color);
        }
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(1, 2, 3);
        painter.add(shade);
    }
    let name_at = egui::pos2(left.left() + 22.0, left.bottom() - 62.0);
    let name_clip = painter.with_clip_rect(left.shrink2(Vec2::new(14.0, 0.0)));
    name_clip.text(name_at, egui::Align2::LEFT_TOP, src.name, egui::FontId::new(23.0, display()), INK);
    name_clip.text(name_at + Vec2::new(0.0, 30.0), egui::Align2::LEFT_TOP, src.class_line, egui::FontId::proportional(13.5), MID);

    // Посередине урон основного умения и запас.
    let x = left.right() + 26.0;
    let mut y = rect.top() + 26.0;
    let skill = if src.summary.main_skill.is_empty() { tr.t("side.no_skill") } else { tr.name(&src.summary.main_skill) };
    text(egui::pos2(x, y), egui::Align2::LEFT_TOP, &format!("{skill}{}", tr.t("side.dps")), 13.5, MID);
    y += 20.0;
    let total = dps(src.summary);
    painter.text(egui::pos2(x - 2.0, y), egui::Align2::LEFT_TOP, tr.num(total, 0), egui::FontId::new(50.0, display()), INK);
    y += 66.0;
    let column = 262.0;
    if let Some(damage) = src.overview.map(|d| &d.damage).filter(|d| !d.empty && d.hit > 0.0) {
        let mut at = x;
        for kind in &damage.types {
            let w = column * (kind.hit / damage.hit) as f32;
            painter.rect_filled(Rect::from_min_size(egui::pos2(at, y), Vec2::new((w - 2.0).max(1.0), 4.0)), 2.0, element_color(&kind.kind));
            at += w;
        }
        y += 14.0;
        for kind in damage.types.iter().take(3) {
            painter.circle_filled(egui::pos2(x + 4.0, y + 8.0), 3.0, element_color(&kind.kind));
            text(egui::pos2(x + 16.0, y), egui::Align2::LEFT_TOP, tr.t(element_key(&kind.kind)), 13.5, MID);
            let share = format!("{}%", tr.num(kind.hit / damage.hit * 100.0, 0));
            text(egui::pos2(x + column, y), egui::Align2::RIGHT_TOP, &share, 13.5, DIM);
            y += 20.0;
        }
    }
    y += 8.0;
    // Удар основного умения, затем запас персонажа.
    for (label, key, decimals) in [("stat.avg_hit", "AverageHit", 0), ("stat.rate", "Speed", 2)] {
        if src.summary.stat(key) > 0.0 {
            text(egui::pos2(x, y), egui::Align2::LEFT_TOP, tr.t(label), 14.0, MID);
            text(egui::pos2(x + column, y), egui::Align2::RIGHT_TOP, &tr.num(src.summary.stat(key), decimals), 14.0, INK);
            y += 22.0;
        }
    }
    y += 8.0;
    let rows = [
        ("stat.life", "Life"),
        ("stat.es", "EnergyShield"),
        ("stat.mana", "Mana"),
        ("stat.spirit", "Spirit"),
        ("stat.armour", "Armour"),
        ("stat.evasion", "Evasion"),
    ];
    for (label, key) in rows.iter().filter(|r| src.summary.stat(r.1) > 0.0).take(4) {
        text(egui::pos2(x, y), egui::Align2::LEFT_TOP, tr.t(label), 14.0, MID);
        text(egui::pos2(x + column, y), egui::Align2::RIGHT_TOP, &tr.num(src.summary.stat(key), 0), 14.0, INK);
        y += 22.0;
    }
    y += 8.0;
    // Сопротивления одной строкой: цветная точка и число.
    let mut at = x;
    for (kind, key) in [("Fire", "FireResist"), ("Cold", "ColdResist"), ("Lightning", "LightningResist"), ("Chaos", "ChaosResist")] {
        painter.circle_filled(egui::pos2(at + 4.0, y + 8.0), 3.0, element_color(kind));
        let shown = text(egui::pos2(at + 13.0, y), egui::Align2::LEFT_TOP, &format!("{}%", tr.num(src.summary.stat(key), 0)), 13.5, INK);
        at = shown.right() + 14.0;
    }

    // Справа дерево: взятые узлы и связи между ними.
    let tree_box = Rect::from_min_size(egui::pos2(rect.right() - 246.0, rect.top() + 22.0), Vec2::new(224.0, 224.0));
    painter.rect_filled(tree_box, 10.0, BG);
    if let Some(tree) = src.tree {
        tree.paint_mini(&painter.with_clip_rect(tree_box), tree_box.shrink(10.0));
        let used = tr.f("tree.used", &[("n", &tree.used().to_string())]);
        text(egui::pos2(tree_box.left(), tree_box.bottom() + 8.0), egui::Align2::LEFT_TOP, &used, 13.0, DIM);
    }

    // Внизу снаряжение и подпись.
    let strip = Rect::from_min_max(egui::pos2(x - 6.0, rect.bottom() - 70.0), egui::pos2(rect.right() - 20.0, rect.bottom() - 18.0));
    if let Some(data) = src.overview {
        let mut gear = ui.new_child(egui::UiBuilder::new().max_rect(strip).layout(egui::Layout::left_to_right(egui::Align::Center)));
        gear.spacing_mut().item_spacing.x = 3.0;
        for item in data.slots.iter().filter_map(|s| s.item.as_ref()).take(12) {
            art.item(&mut gear, unique_name(&item.rarity, &item.name), &item.base, Vec2::new(36.0, 48.0));
        }
    }
    painter.text(
        egui::pos2(rect.right() - 22.0, rect.bottom() - 18.0),
        egui::Align2::RIGHT_BOTTOM,
        "Exile Lens",
        egui::FontId::new(15.0, display()),
        MID,
    );
    ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    rect
}
