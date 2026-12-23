//! Общие детали оформления: переключатель, выбор из нескольких, полоска доли, линия и свечение.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Vec2};

use crate::ui::{display, DIM, EDGE, FIELD, INK, MID};

pub const TRACK: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x22);
pub const BAR: Color32 = Color32::from_rgb(0xd9, 0xd6, 0xcf);
/// Заливка выбранной строки в списке.
pub const CHOSEN: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x20);
/// Заливка строки под указателем.
pub const HOVER: Color32 = Color32::from_rgb(0x17, 0x17, 0x19);

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| egui::lerp(f32::from(x)..=f32::from(y), t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// Переключатель «включено / выключено». Меняет значение сам и сообщает об этом через `changed()`.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    let state = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, state, ""));
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let mut track = mix(Color32::from_rgb(0x27, 0x27, 0x2b), Color32::from_rgb(0xe4, 0xe2, 0xdc), t);
    let mut knob = mix(Color32::from_rgb(0x8c, 0x8c, 0x88), Color32::from_rgb(0x0c, 0x0c, 0x0d), t);
    if response.hovered() && enabled {
        track = mix(track, INK, 0.12);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !enabled {
        track = track.gamma_multiply(0.5);
        knob = knob.gamma_multiply(0.5);
    }
    let radius = rect.height() / 2.0;
    ui.painter().rect_filled(rect, radius, track);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, knob);
    response
}

/// Выбор одного из нескольких вариантов в общей рамке. Возвращает `true`, если выбор поменяли.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, salt: &str, current: &mut T, options: &[(T, &str)]) -> bool {
    const PAD: f32 = 3.0;
    let font = egui::FontId::proportional(13.5);
    let widths: Vec<f32> =
        options.iter().map(|o| (ui.painter().layout_no_wrap(o.1.to_owned(), font.clone(), INK).size().x + 26.0).max(40.0)).collect();
    let size = Vec2::new(widths.iter().sum::<f32>() + PAD * 2.0, 30.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 9.0, FIELD);
    ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
    let mut changed = false;
    let mut left = rect.left() + PAD;
    for (i, ((value, label), width)) in options.iter().zip(widths).enumerate() {
        let part = Rect::from_min_size(egui::pos2(left, rect.top() + PAD), Vec2::new(width, rect.height() - PAD * 2.0));
        left += width;
        let response = ui.interact(part, ui.scope_id().with((salt, i)), Sense::click());
        let chosen = *current == *value;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, *label));
        if chosen {
            ui.painter().rect_filled(part, 7.0, Color32::from_rgb(0x29, 0x29, 0x2d));
        } else if response.hovered() {
            ui.painter().rect_filled(part, 7.0, CHOSEN);
        }
        let color = if chosen {
            INK
        } else if response.hovered() {
            MID
        } else {
            DIM
        };
        ui.painter().text(part.center(), egui::Align2::CENTER_CENTER, *label, font.clone(), color);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !chosen {
            *current = *value;
            changed = true;
        }
    }
    changed
}

/// Тонкая линия между строками внутри карточки.
pub fn hairline(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, EDGE);
}

/// Заголовок экрана с пояснением под ним.
pub fn page_title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).family(display()).size(24.0).variation("wght", 500.0));
    if !sub.is_empty() {
        ui.add(egui::Label::new(RichText::new(sub).color(DIM)).wrap());
    }
}

/// Заголовок внутри карточки.
pub fn card_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0).variation("wght", 550.0));
}

/// Полоска доли: дорожка и заполненная часть со скруглёнными концами.
pub fn meter(ui: &mut egui::Ui, width: f32, room: f32, thick: f32, share: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, room), Sense::hover());
    let track = Rect::from_center_size(rect.center(), Vec2::new(width, thick));
    ui.painter().rect_filled(track, thick / 2.0, TRACK);
    let share = share.clamp(0.0, 1.0);
    if share > 0.0 {
        let fill = Rect::from_min_size(track.min, Vec2::new((width * share).max(thick), thick));
        ui.painter().rect_filled(fill, thick / 2.0, color);
    }
}

/// Свечение внутри скруглённой плитки: цвет плавно переходит от верхнего края к нижнему.
pub fn glow(painter: &egui::Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    let at = |p: egui::Pos2| {
        let t = ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| egui::lerp(f32::from(a)..=f32::from(b), t).round() as u8;
        Color32::from_rgba_premultiplied(ch(top.r(), bottom.r()), ch(top.g(), bottom.g()), ch(top.b(), bottom.b()), ch(top.a(), bottom.a()))
    };
    // Контур плитки: четыре угла дугами. Заливка идёт полосами между левым и правым краем,
    // поэтому цвет зависит только от высоты.
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut levels: Vec<f32> = Vec::new();
    const STEPS: usize = 6;
    for i in 0..=STEPS {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / STEPS as f32;
        levels.push(rect.top() + r - r * a.cos());
        levels.push(rect.bottom() - r + r * a.cos());
    }
    levels.sort_by(f32::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let inset = |y: f32| {
        let d = if y < rect.top() + r {
            rect.top() + r - y
        } else if y > rect.bottom() - r {
            y - (rect.bottom() - r)
        } else {
            return 0.0;
        };
        r - (r * r - d * d).max(0.0).sqrt()
    };
    let mut mesh = egui::Mesh::default();
    for (i, y) in levels.iter().enumerate() {
        let dx = inset(*y);
        for x in [rect.left() + dx, rect.right() - dx] {
            let p = egui::pos2(x, *y);
            mesh.colored_vertex(p, at(p));
        }
        if i > 0 {
            let n = (i * 2) as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Метка-плашка: короткое слово на подложке своего цвета.
pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.5), color);
    let (rect, _) = ui.allocate_exact_size(galley.size() + Vec2::new(20.0, 9.0), Sense::hover());
    ui.painter().rect_filled(rect, rect.height() / 2.0, color.gamma_multiply(0.12));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}
