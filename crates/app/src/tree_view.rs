//! Экран дерева умений: движение, масштаб, подсказка с прибавкой и взятие узлов.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use exile_lens_engine::{AttrOptions, NodeKind, NodePreview, Tree, TreeState};

use crate::gains::changes;
use crate::i18n::Tr;
use crate::ui::{DIM, INK, MID, UP, WARN};
use crate::worker::TreeBundle;

const EDGE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x33);
const TAKEN: Color32 = Color32::from_rgb(0xd9, 0xd6, 0xcf);
const NODE_FILL: Color32 = Color32::from_rgb(0x17, 0x17, 0x1a);
const NODE_RING: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x52);
const COMMON: Color32 = Color32::from_rgb(0x6d, 0x6d, 0x6a);
const JEWEL: Color32 = Color32::from_rgb(0x8f, 0xd6, 0xe6);
const TIP: Color32 = Color32::from_rgb(0x16, 0x16, 0x18);
const TIP_LINE: Color32 = Color32::from_rgb(0x34, 0x34, 0x38);

struct Node {
    id: u32,
    pos: Vec2,
    radius: f32,
    kind: NodeKind,
    name: String,
    stats: Vec<String>,
    ascendancy: Option<String>,
    /// Узел характеристики: при взятии выбирается сила, ловкость или интеллект.
    attribute: bool,
    /// Для поиска: название и свойства строчными буквами, по-английски и на выбранном языке.
    text: String,
    icon: Option<(usize, Rect)>,
}

struct Edge {
    a: usize,
    b: usize,
    points: Vec<Vec2>,
    min: Vec2,
    max: Vec2,
}

/// Что экран просит сделать после кадра.
#[derive(Default)]
pub struct Wish {
    pub toggle: Option<u32>,
    pub preview: Option<u32>,
    /// Характеристика для новых узлов: 1 сила, 2 ловкость, 3 интеллект.
    pub attr_default: Option<u8>,
    /// Показать варианты взятого узла характеристики.
    pub attr_options: Option<u32>,
    /// Выбрать вариант узла: узел и номер варианта.
    pub set_attr: Option<(u32, u32)>,
    /// Поставить характеристику всем взятым узлам характеристик.
    pub attr_all: Option<u8>,
}

/// Узел, найденный общим поиском.
pub struct Found<'a> {
    pub id: u32,
    pub name: &'a str,
    pub stats: &'a [String],
    pub kind: NodeKind,
    pub taken: bool,
}

pub struct TreeView {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    index: HashMap<u32, usize>,
    textures: Vec<egui::TextureHandle>,
    taken: HashSet<u32>,
    used: u32,
    ascendancy: Option<String>,
    center: Vec2,
    zoom: f32,
    target: Option<(Vec2, f32)>,
    fitted: bool,
    hover: Option<u32>,
    /// Узел под мышью задаётся снаружи, когда нужен снимок окна с подсказкой.
    pub forced_hover: Option<u32>,
    asked: Option<u32>,
    preview: Option<(u32, NodePreview)>,
    pub search: String,
    /// Узел, к которому привёл общий поиск: он обведён, пока по дереву не щёлкнут.
    focus: Option<u32>,
    /// Выбор у взятых узлов характеристик: 1 сила, 2 ловкость, 3 интеллект.
    attrs: HashMap<u32, u8>,
    attr_default: u8,
    /// Взятые гнёзда самоцветов и название самоцвета в каждом, пустое у свободного.
    sockets: HashMap<u32, String>,
    /// Радиусы самоцветов: гнездо, внутренняя и внешняя граница в координатах дерева.
    rings: Vec<(u32, f32, f32)>,
    /// Открытое окно вариантов узла характеристики.
    menu: Option<AttrOptions>,
    /// Для какого языка собран текст поиска.
    text_lang: Option<crate::i18n::Lang>,
    /// Узлы другого билда: с ними дерево показывает, что есть у обоих, только у меня и только у него.
    overlay: Option<HashSet<u32>>,
}

impl TreeView {
    pub fn new(ctx: &egui::Context, bundle: TreeBundle, state: &TreeState) -> TreeView {
        let textures: Vec<_> = bundle
            .sheets
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let image = egui::ColorImage::from_rgba_unmultiplied([(s.cols * s.cell) as usize, (s.rows * s.cell) as usize], &s.rgba);
                ctx.load_texture(format!("tree-icons-{i}"), image, egui::TextureOptions::LINEAR)
            })
            .collect();
        let nodes: Vec<Node> = bundle
            .tree
            .nodes
            .iter()
            .map(|n| {
                let icon = bundle.icons.get(&n.id).map(|r| {
                    let s = &bundle.sheets[r.sheet];
                    let (cx, cy) = ((r.index % s.cols) as f32, (r.index / s.cols) as f32);
                    let uv = Rect::from_min_size(
                        Pos2::new(cx / s.cols as f32, cy / s.rows as f32),
                        Vec2::new(1.0 / s.cols as f32, 1.0 / s.rows as f32),
                    );
                    (r.sheet, uv)
                });
                let radius = match n.kind {
                    NodeKind::Normal => 46.0,
                    NodeKind::Notable => 78.0,
                    NodeKind::Keystone => 110.0,
                    NodeKind::Socket => 70.0,
                    NodeKind::Mastery => 60.0,
                    NodeKind::ClassStart | NodeKind::AscendClassStart => 60.0,
                };
                Node {
                    id: n.id,
                    pos: Vec2::new(n.x, n.y),
                    radius,
                    kind: n.kind,
                    text: format!("{} {}", n.name, n.stats.join(" ")).to_lowercase(),
                    name: n.name.clone(),
                    stats: n.stats.clone(),
                    ascendancy: n.ascendancy.clone(),
                    attribute: n.attribute,
                    icon,
                }
            })
            .collect();
        let index: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let edges = build_edges(&bundle.tree, &nodes, &index);
        let mut view = TreeView {
            nodes,
            edges,
            index,
            textures,
            taken: HashSet::new(),
            used: 0,
            ascendancy: None,
            center: Vec2::ZERO,
            zoom: 0.03,
            target: None,
            fitted: false,
            hover: None,
            forced_hover: None,
            asked: None,
            preview: None,
            search: String::new(),
            focus: None,
            attrs: state.attrs.iter().copied().collect(),
            attr_default: state.attr_default,
            sockets: state.sockets.iter().cloned().collect(),
            rings: state.rings.clone(),
            menu: None,
            text_lang: None,
            overlay: None,
        };
        view.set_state(state);
        view
    }

    pub fn set_state(&mut self, state: &TreeState) {
        self.taken = state.alloc.iter().copied().collect();
        self.used = state.used;
        self.ascendancy = state.ascendancy.clone();
        self.attrs = state.attrs.iter().copied().collect();
        self.attr_default = state.attr_default;
        self.sockets = state.sockets.iter().cloned().collect();
        self.rings = state.rings.clone();
        self.menu = None;
        // После изменения дерева старый расчёт прибавки уже неверен.
        self.preview = None;
        self.asked = None;
    }

    pub fn set_attr_options(&mut self, options: AttrOptions) {
        self.menu = Some(options);
    }

    pub fn set_preview(&mut self, id: u32, preview: NodePreview) {
        if self.hover == Some(id) {
            self.preview = Some((id, preview));
        }
    }

    /// Дерево дорисовано: переход закончен и прибавка для узла под мышью посчитана.
    pub fn settled(&self) -> bool {
        self.fitted && self.target.is_none() && self.hover.is_none_or(|id| self.preview.as_ref().is_some_and(|p| p.0 == id))
    }

    /// Узлы, в названии или свойствах которых есть все слова запроса. Слова строчными буквами.
    pub fn matches<'a>(&'a self, words: &'a [String]) -> impl Iterator<Item = Found<'a>> + 'a {
        self.nodes
            .iter()
            .filter(move |n| {
                self.visible(n)
                    && !n.name.is_empty()
                    && !matches!(n.kind, NodeKind::ClassStart | NodeKind::AscendClassStart)
                    && words.iter().all(|w| n.text.contains(w.as_str()))
            })
            .map(|n| Found { id: n.id, name: &n.name, stats: &n.stats, kind: n.kind, taken: self.taken.contains(&n.id) })
    }

    pub fn used(&self) -> u32 {
        self.used
    }

    /// Рисует взятую часть дерева в заданном прямоугольнике: для карточки билда.
    pub fn paint_mini(&self, painter: &egui::Painter, rect: Rect) {
        let taken: Vec<&Node> = self.nodes.iter().filter(|n| self.taken.contains(&n.id) && self.visible(n)).collect();
        if taken.is_empty() {
            return;
        }
        let min = taken.iter().fold(Vec2::splat(f32::MAX), |m, n| m.min(n.pos));
        let max = taken.iter().fold(Vec2::splat(f32::MIN), |m, n| m.max(n.pos));
        let size = (max - min).max(Vec2::splat(1.0));
        let zoom = (rect.width() / size.x).min(rect.height() / size.y);
        let middle = (min + max) / 2.0;
        let place = |p: Vec2| rect.center() + (p - middle) * zoom;
        // Соседние узлы вокруг билда видны бледно: понятно, в какой части дерева он растёт.
        for n in self.nodes.iter().filter(|n| self.visible(n) && !self.taken.contains(&n.id)) {
            let p = place(n.pos);
            if rect.expand(8.0).contains(p) {
                painter.circle_filled(p, 0.9, Color32::from_rgb(0x2c, 0x2c, 0x31));
            }
        }
        for e in self.edges.iter().filter(|e| self.taken.contains(&self.nodes[e.a].id) && self.taken.contains(&self.nodes[e.b].id)) {
            let points: Vec<Pos2> = e.points.iter().map(|p| place(*p)).collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.3, TAKEN)));
        }
        for n in taken {
            let r = match n.kind {
                NodeKind::Keystone => 3.6,
                NodeKind::Notable | NodeKind::Socket => 2.8,
                _ => 1.5,
            };
            painter.circle_filled(place(n.pos), r, if n.kind == NodeKind::Socket { JEWEL } else { INK });
        }
    }

    /// Плавно подводит вид к узлу и обводит его.
    pub fn focus(&mut self, id: u32) {
        if let Some(n) = self.index.get(&id).map(|i| &self.nodes[*i]) {
            self.target = Some((n.pos, self.zoom.max(0.16)));
            self.fitted = true;
            self.focus = Some(id);
        }
    }

    fn visible(&self, n: &Node) -> bool {
        match &n.ascendancy {
            Some(a) => self.ascendancy.as_ref() == Some(a),
            None => true,
        }
    }

    /// Включает или выключает наложение другого билда и заново наводит вид.
    pub fn set_overlay(&mut self, other: Option<HashSet<u32>>) {
        self.overlay = other;
        self.fitted = false;
        self.target = None;
    }

    /// Обновляет узлы другого билда, не сдвигая вид: пользователь уже смотрит на дерево.
    pub fn set_overlay_keep_view(&mut self, other: HashSet<u32>) {
        self.overlay = Some(other);
    }

    /// Цвет взятого узла. При наложении: серый у обоих, светлый только у меня, тёплый только у другого.
    fn mark(&self, id: u32) -> Option<Color32> {
        let mine = self.taken.contains(&id);
        match &self.overlay {
            None => mine.then_some(TAKEN),
            Some(other) => match (mine, other.contains(&id)) {
                (true, true) => Some(COMMON),
                (true, false) => Some(INK),
                (false, true) => Some(WARN),
                (false, false) => None,
            },
        }
    }

    /// Куда смотреть, чтобы в окно поместились все взятые узлы, или всё дерево.
    fn fit(&self, rect: Rect, all: bool) -> (Vec2, f32) {
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        let mut count = 0;
        // Узлы восхождения стоят в стороне от дерева: вид на билд наводится без них.
        for n in self.nodes.iter().filter(|n| self.visible(n) && (all || (self.mark(n.id).is_some() && n.ascendancy.is_none()))) {
            min = min.min(n.pos);
            max = max.max(n.pos);
            count += 1;
        }
        if count == 0 {
            return (Vec2::ZERO, 0.03);
        }
        // Вокруг билда оставляем место, чтобы было видно, куда расти.
        let pad = if all { 600.0 } else { 2600.0 };
        let size = max - min + Vec2::splat(pad * 2.0);
        let zoom = (rect.width() / size.x).min(rect.height() / size.y).clamp(0.012, 0.45);
        ((min + max) / 2.0, zoom)
    }

    /// Готовит текст узлов для поиска. Искать можно и английскими словами, и словами выбранного языка.
    pub fn index_text(&mut self, tr: &Tr) {
        if self.text_lang != Some(tr.lang) {
            self.text_lang = Some(tr.lang);
            for n in &mut self.nodes {
                let local: Vec<String> = n.stats.iter().map(|l| tr.stat(l)).collect();
                n.text = format!("{} {} {} {}", n.name, n.stats.join(" "), tr.node(n.id, &n.name), local.join(" ")).to_lowercase();
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &Tr) -> Wish {
        self.index_text(tr);
        let mut wish = Wish::default();
        let mut fit_to: Option<bool> = None;
        let mut zoom_by = 1.0;
        ui.horizontal(|ui| {
            if ui.button(tr.t("tree.fit")).clicked() {
                fit_to = Some(false);
            }
            if ui.button(tr.t("tree.all")).clicked() {
                fit_to = Some(true);
            }
            if ui.button("−").on_hover_text(tr.t("tree.zoom_out")).clicked() {
                zoom_by = 1.0 / 1.5;
            }
            if ui.button("+").on_hover_text(tr.t("tree.zoom_in")).clicked() {
                zoom_by = 1.5;
            }
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr.t("tree.search")).desired_width(260.0));
            let needle = self.search.trim().to_lowercase();
            if !needle.is_empty() {
                let found = self.nodes.iter().filter(|n| self.visible(n) && n.text.contains(&needle)).count();
                ui.label(RichText::new(tr.f("tree.found", &[("n", &found.to_string())])).color(DIM));
            }
            if self.overlay.is_some() {
                for (color, key) in [(COMMON, "cmp.tree_common"), (INK, "cmp.tree_mine"), (WARN, "cmp.tree_other")] {
                    let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.5, color);
                    ui.label(RichText::new(tr.t(key)).size(13.0).color(MID));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(tr.f("tree.used", &[("n", &self.used.to_string())])).color(MID));
            });
        });
        if self.overlay.is_none() {
            self.attr_row(ui, tr, &mut wish);
        }
        ui.add_space(6.0);

        let (rect, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, Color32::from_rgb(0x0c, 0x0c, 0x0e));

        if !self.fitted {
            self.fitted = true;
            (self.center, self.zoom) = self.fit(rect, false);
        }
        if let Some(all) = fit_to {
            self.target = Some(self.fit(rect, all));
        }
        if zoom_by != 1.0 {
            self.target = Some((self.center, (self.zoom * zoom_by).clamp(0.012, 1.4)));
        }
        // Плавный переход к цели.
        if let Some((c, z)) = self.target {
            let k = 1.0 - (-ui.input(|i| i.stable_dt).min(0.05) / 0.09).exp();
            self.center += (c - self.center) * k;
            self.zoom *= (z / self.zoom).powf(k);
            if (z / self.zoom).ln().abs() < 0.002 && ((c - self.center) * self.zoom).length() < 0.4 {
                (self.center, self.zoom) = (c, z);
                self.target = None;
            }
            ui.ctx().request_repaint();
        }
        if response.clicked() {
            self.focus = None;
        }
        if response.dragged() {
            self.target = None;
            self.center -= response.drag_delta() / self.zoom;
        }
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p) && response.contains_pointer());
        if let Some(p) = pointer {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = (scroll * 0.004).exp() * pinch;
            if factor != 1.0 {
                self.target = None;
                let before = self.to_world(rect, p);
                self.zoom = (self.zoom * factor).clamp(0.012, 1.4);
                self.center += before - self.to_world(rect, p);
            }
        }

        let (zoom, center) = (self.zoom, self.center);
        let to_screen = |w: Vec2| rect.center() + (w - center) * zoom;
        let half = rect.size() / 2.0 / zoom + Vec2::splat(200.0);
        let (view_min, view_max) = (center - half, center + half);
        let needle = self.search.trim().to_lowercase();

        // Узел под мышью: ближайший из тех, до которых мышь достаёт.
        let hover = self.forced_hover.or_else(|| {
            let p = pointer.filter(|_| !response.dragged())?;
            let world = self.to_world(rect, p);
            self.nodes
                .iter()
                .filter(|n| self.visible(n) && n.kind != NodeKind::ClassStart)
                .map(|n| (n, ((n.pos - world).length() * zoom - (n.radius * zoom).max(7.0))))
                .filter(|(_, d)| *d < 4.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(n, _)| n.id)
        });
        if hover != self.hover {
            self.hover = hover;
            self.preview = None;
        }
        if let Some(id) = self.hover {
            if self.asked != Some(id) && self.preview.as_ref().map(|p| p.0) != Some(id) {
                self.asked = Some(id);
                wish.preview = Some(id);
            }
        }
        let path: HashSet<u32> = match &self.preview {
            Some((id, p)) if Some(*id) == self.hover => p.path.iter().copied().collect(),
            _ => HashSet::new(),
        };
        let removing = self.preview.as_ref().is_some_and(|p| p.1.removing);
        let path_color = if removing { WARN } else { UP };

        // Связи: сначала обычные, поверх взятые и путь.
        let base_w = (9.0 * zoom).max(1.0);
        let lit_w = (16.0 * zoom).max(2.0);
        let mut lit = Vec::new();
        for e in &self.edges {
            if e.max.x < view_min.x || e.min.x > view_max.x || e.max.y < view_min.y || e.min.y > view_max.y {
                continue;
            }
            let (a, b) = (&self.nodes[e.a], &self.nodes[e.b]);
            if !self.visible(a) {
                continue;
            }
            let points: Vec<Pos2> = e.points.iter().map(|p| to_screen(*p)).collect();
            let on_path = path.contains(&a.id) && (path.contains(&b.id) || self.taken.contains(&b.id))
                || path.contains(&b.id) && self.taken.contains(&a.id);
            if on_path {
                lit.push((points, path_color));
            } else if let (Some(ca), Some(cb)) = (self.mark(a.id), self.mark(b.id)) {
                // Связь красится как её концы; если концы разные, она общая для обоих билдов лишь частично.
                lit.push((
                    points,
                    if ca == cb {
                        ca
                    } else if ca == COMMON {
                        cb
                    } else {
                        ca
                    },
                ));
            } else {
                painter.line(points, Stroke::new(base_w, EDGE));
            }
        }
        for (points, color) in lit {
            painter.line(points, Stroke::new(lit_w, color));
        }

        // Радиус самоцвета: узлы внутри кольца получают его свойства.
        if self.overlay.is_none() {
            for (id, inner, outer) in &self.rings {
                let Some(n) = self.index.get(id).map(|i| &self.nodes[*i]).filter(|n| self.visible(n)) else { continue };
                let p = to_screen(n.pos);
                painter.circle_filled(p, outer * zoom, Color32::from_rgba_unmultiplied(JEWEL.r(), JEWEL.g(), JEWEL.b(), 9));
                painter.circle_stroke(p, outer * zoom, Stroke::new(1.2, JEWEL.gamma_multiply(0.55)));
                if *inner > 0.0 {
                    painter.circle_stroke(p, inner * zoom, Stroke::new(1.0, JEWEL.gamma_multiply(0.3)));
                }
            }
        }

        // Узлы.
        for n in &self.nodes {
            if n.pos.x < view_min.x || n.pos.x > view_max.x || n.pos.y < view_min.y || n.pos.y > view_max.y || !self.visible(n) {
                continue;
            }
            let mark = self.mark(n.id);
            let taken = mark.is_some();
            let hovered = self.hover == Some(n.id);
            let found = !needle.is_empty() && n.text.contains(&needle);
            let on_path = path.contains(&n.id);
            let min_px = match n.kind {
                NodeKind::Normal => 1.6,
                NodeKind::Notable => 3.4,
                NodeKind::Keystone => 4.6,
                _ => 3.0,
            };
            let lift = if taken || on_path || found { 1.5 } else { 1.0 };
            let r = (n.radius * zoom).max(min_px * lift) * if hovered { 1.12 } else { 1.0 };
            let p = to_screen(n.pos);
            if self.focus == Some(n.id) {
                painter.circle_stroke(p, r + 9.0, Stroke::new(2.0, WARN));
            }
            if n.kind == NodeKind::ClassStart {
                painter.circle_stroke(p, r, Stroke::new((r * 0.12).max(1.0), mark.unwrap_or(NODE_RING)));
                continue;
            }
            let ring = if on_path {
                path_color
            } else if let Some(color) = mark.filter(|_| self.overlay.is_some()) {
                color
            } else if taken {
                INK
            } else if found {
                WARN
            } else if hovered {
                INK
            } else {
                NODE_RING
            };
            match n.icon.filter(|_| r >= 6.0) {
                Some((sheet, uv)) => {
                    painter.circle_filled(p, r, NODE_FILL);
                    let tint = if taken || hovered || on_path { Color32::WHITE } else { Color32::from_gray(if found { 200 } else { 120 }) };
                    painter.image(self.textures[sheet].id(), Rect::from_center_size(p, Vec2::splat(r * 2.0)), uv, tint);
                    let w = if taken || on_path || found { (r * 0.14).clamp(1.5, 4.0) } else { (r * 0.08).clamp(1.0, 2.0) };
                    painter.circle_stroke(p, r, Stroke::new(w, ring));
                }
                None => {
                    let fill = if let Some(color) = mark {
                        color
                    } else if on_path {
                        path_color
                    } else if found {
                        WARN
                    } else {
                        NODE_RING
                    };
                    painter.circle_filled(p, r, fill);
                    if hovered {
                        painter.circle_stroke(p, r + 2.0, Stroke::new(1.5, INK));
                    }
                }
            }
            // Гнездо с самоцветом помечено точкой в середине.
            if self.sockets.get(&n.id).is_some_and(|name| !name.is_empty()) && self.overlay.is_none() {
                painter.circle_filled(p, (r * 0.42).max(2.5) + 1.5, NODE_FILL);
                painter.circle_filled(p, (r * 0.42).max(2.5), JEWEL);
            }
            // Взятый узел характеристики помечен цветом выбора: видно, куда ушли очки.
            if let Some(color) = self.attrs.get(&n.id).and_then(|a| attr_color(*a)).filter(|_| self.overlay.is_none()) {
                if r >= 6.0 {
                    let at = p + Vec2::new(r, -r) * 0.72;
                    painter.circle_filled(at, (r * 0.3).max(3.0) + 1.5, NODE_FILL);
                    painter.circle_filled(at, (r * 0.3).max(3.0), color);
                } else {
                    painter.circle_filled(p, r * 0.68, color);
                }
            }
        }

        if response.clicked() {
            if let Some(id) = self.hover {
                wish.toggle = Some(id);
            }
        }
        // Правый клик по взятому узлу характеристики открывает его варианты.
        if response.secondary_clicked() {
            if let Some(id) = self.hover.filter(|id| self.attrs.contains_key(id)) {
                wish.attr_options = Some(id);
            }
        }
        self.attr_menu(ui.ctx(), tr, &mut wish);
        if let Some(i) = self.hover.and_then(|id| self.index.get(&id)) {
            let n = &self.nodes[*i];
            let anchor = to_screen(n.pos) + Vec2::new((n.radius * zoom).max(8.0) + 16.0, -20.0);
            self.tooltip(ui.ctx(), tr, rect, anchor, n);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        wish
    }

    /// Строка под кнопками дерева: какую характеристику получают новые узлы и сколько каких уже взято.
    fn attr_row(&mut self, ui: &mut egui::Ui, tr: &Tr, wish: &mut Wish) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(tr.t("tree.attr_new")).size(13.0).color(DIM));
            for attr in 1..=3u8 {
                let (Some(key), Some(color)) = (attr_key(attr), attr_color(attr)) else { continue };
                let count = self.attrs.values().filter(|a| **a == attr).count();
                let chosen = self.attr_default == attr;
                let text = RichText::new(format!("{} · {count}", tr.t(key))).size(13.0).color(if chosen { INK } else { MID });
                let button = egui::Button::new(text).selected(chosen).corner_radius(8.0);
                let response = ui.add(button);
                ui.painter().circle_filled(egui::pos2(response.rect.right() - 7.0, response.rect.top() + 7.0), 3.0, color);
                if response.clicked() && !chosen {
                    wish.attr_default = Some(attr);
                }
            }
            // Одной кнопкой все взятые узлы получают выбранную характеристику.
            let others = self.attrs.values().filter(|a| **a != self.attr_default).count();
            if let Some(key) = attr_key(self.attr_default).filter(|_| others > 0) {
                ui.add_space(8.0);
                let text = tr.f("tree.attr_all", &[("attr", tr.t(key)), ("n", &others.to_string())]);
                if ui.add(egui::Button::new(RichText::new(text).size(13.0).color(MID)).frame(false)).clicked() {
                    wish.attr_all = Some(self.attr_default);
                }
            }
        });
    }

    /// Окно вариантов взятого узла характеристики: у каждого написано, что он изменит.
    fn attr_menu(&mut self, ctx: &egui::Context, tr: &Tr, wish: &mut Wish) {
        let Some(menu) = &self.menu else { return };
        let frame = egui::Frame::new().fill(TIP).stroke(Stroke::new(1.0, TIP_LINE)).corner_radius(12).inner_margin(egui::Margin::same(16));
        let mut picked = None;
        let modal = egui::Modal::new(egui::Id::unique("attr-menu")).frame(frame).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(tr.t("tree.attr_title")).size(17.0).variation("wght", 500.0));
            ui.add_space(6.0);
            for option in &menu.options {
                let name = attr_key(option.attr).map_or_else(|| tr.name(&option.name).to_owned(), |k| tr.t(k).to_owned());
                let color = attr_color(option.attr).unwrap_or(MID);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());
                if option.current || response.hovered() {
                    let fill = if option.current { Color32::from_rgb(0x26, 0x26, 0x29) } else { Color32::from_rgb(0x1e, 0x1e, 0x21) };
                    ui.painter().rect_filled(rect, 8.0, fill);
                }
                let painter = ui.painter_at(rect);
                painter.circle_filled(egui::pos2(rect.left() + 16.0, rect.top() + 14.0), 4.0, color);
                painter.text(
                    egui::pos2(rect.left() + 30.0, rect.top() + 14.0),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    egui::FontId::proportional(15.0),
                    INK,
                );
                let (text, text_color) = if option.current {
                    (tr.t("tree.attr_now").to_owned(), DIM)
                } else {
                    let gains = changes(&option.changes, tr);
                    let good = gains.first().is_none_or(|g| g.1);
                    let text = gains.iter().take(3).map(|g| g.0.as_str()).collect::<Vec<_>>().join(", ");
                    if text.is_empty() {
                        (tr.t("tip.no_change").to_owned(), DIM)
                    } else {
                        (text, if good { UP } else { WARN })
                    }
                };
                painter.text(
                    egui::pos2(rect.left() + 30.0, rect.top() + 33.0),
                    egui::Align2::LEFT_CENTER,
                    text,
                    egui::FontId::proportional(12.5),
                    text_color,
                );
                if response.clicked() && !option.current {
                    picked = Some((menu.id, option.index));
                }
            }
        });
        if picked.is_some() || modal.should_close() {
            wish.set_attr = picked;
            self.menu = None;
        }
    }

    fn to_world(&self, rect: Rect, p: Pos2) -> Vec2 {
        self.center + (p - rect.center()) / self.zoom
    }

    fn tooltip(&self, ctx: &egui::Context, tr: &Tr, rect: Rect, anchor: Pos2, n: &Node) {
        let width = 330.0;
        // Если справа не помещается, показываем слева от узла.
        let x = if anchor.x + width + 30.0 > rect.right() {
            anchor.x - width - 2.0 * ((n.radius * self.zoom).max(8.0) + 16.0) - 28.0
        } else {
            anchor.x
        };
        let pos = Pos2::new(x.max(rect.left() + 8.0), anchor.y.clamp(rect.top() + 8.0, (rect.bottom() - 220.0).max(rect.top() + 8.0)));
        egui::Area::new(egui::Id::unique("tree-tip")).order(egui::Order::Tooltip).fixed_pos(pos).interactable(false).fade_in(false).show(
            ctx,
            |ui| {
                egui::Frame::new()
                    .fill(TIP)
                    .stroke(Stroke::new(1.0, TIP_LINE))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(RichText::new(tr.node(n.id, &n.name)).size(17.0).variation("wght", 500.0));
                        let kind = match n.kind {
                            NodeKind::Normal => "kind.normal",
                            NodeKind::Notable => "kind.notable",
                            NodeKind::Keystone => "kind.keystone",
                            NodeKind::Socket => "kind.socket",
                            NodeKind::Mastery => "kind.mastery",
                            NodeKind::ClassStart | NodeKind::AscendClassStart => "kind.start",
                        };
                        ui.label(RichText::new(tr.t(kind)).size(13.0).color(DIM));
                        ui.add_space(4.0);
                        // Свойства узла характеристики прочитаны при загрузке билда и после смены выбора устаревают:
                        // строку собираем из текущего выбора, число берём из исходной.
                        let chosen = self.attrs.get(&n.id).copied().or(n.attribute.then_some(self.attr_default));
                        let own_line = chosen.and_then(|attr| {
                            let name = ["Strength", "Dexterity", "Intelligence"].get(attr.checked_sub(1)? as usize)?;
                            let (amount, _) = n.stats.first()?.split_once(" to ")?;
                            Some(format!("{amount} to {name}"))
                        });
                        match own_line {
                            Some(line) => {
                                ui.label(RichText::new(tr.stat(&line)).color(MID));
                            }
                            None => {
                                for line in &n.stats {
                                    ui.label(RichText::new(tr.stat(line)).color(MID));
                                }
                            }
                        }
                        match self.sockets.get(&n.id) {
                            Some(name) if !name.is_empty() => {
                                ui.label(RichText::new(tr.f("tree.socket_has", &[("name", tr.name(name))])).color(JEWEL));
                            }
                            Some(_) => {
                                ui.label(RichText::new(tr.t("tree.socket_empty")).color(DIM));
                            }
                            None => {}
                        }
                        if n.attribute {
                            // У взятого узла показываем выбор, у свободного то, что он получит.
                            let (key, attr) = match self.attrs.get(&n.id) {
                                Some(attr) => ("tree.attr_chosen", *attr),
                                None => ("tree.attr_will", self.attr_default),
                            };
                            if let (Some(name), Some(color)) = (attr_key(attr), attr_color(attr)) {
                                ui.label(RichText::new(tr.f(key, &[("attr", tr.t(name))])).color(color));
                            }
                            if self.attrs.contains_key(&n.id) {
                                ui.label(RichText::new(tr.t("tree.attr_hint")).size(13.0).color(DIM));
                            }
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(2.0);
                        match &self.preview {
                            Some((id, p)) if *id == n.id => {
                                let cost = p.path.len();
                                if cost == 0 {
                                    ui.label(RichText::new(tr.t("tip.no_path")).color(DIM));
                                    return;
                                }
                                let key = match (p.removing, cost > 1) {
                                    (false, false) => "tip.add_one",
                                    (false, true) => "tip.add_path",
                                    (true, false) => "tip.remove_one",
                                    (true, true) => "tip.remove_path",
                                };
                                ui.label(RichText::new(tr.f(key, &[("points", &tr.points(cost))])).color(DIM));
                                let lines = changes(&p.changes, tr);
                                if lines.is_empty() {
                                    ui.label(RichText::new(tr.t("tip.no_change")).color(DIM));
                                }
                                for (text, good) in lines {
                                    ui.label(RichText::new(text).color(if good { UP } else { WARN }));
                                }
                            }
                            _ => {
                                ui.label(RichText::new(tr.t("tip.wait")).color(DIM));
                            }
                        }
                    });
            },
        );
    }
}

/// Цвет характеристики: 1 сила, 2 ловкость, 3 интеллект.
fn attr_color(attr: u8) -> Option<Color32> {
    Some(match attr {
        1 => Color32::from_rgb(0xe0, 0x7a, 0x5f),
        2 => Color32::from_rgb(0x7c, 0xc8, 0x8a),
        3 => Color32::from_rgb(0x6f, 0xa8, 0xf0),
        _ => return None,
    })
}

fn attr_key(attr: u8) -> Option<&'static str> {
    Some(match attr {
        1 => "attr.str",
        2 => "attr.dex",
        3 => "attr.int",
        _ => return None,
    })
}

fn build_edges(tree: &Tree, nodes: &[Node], index: &HashMap<u32, usize>) -> Vec<Edge> {
    let mut seen = HashSet::new();
    let mut edges = Vec::new();
    for e in &tree.edges {
        let (Some(&a), Some(&b)) = (index.get(&e.a), index.get(&e.b)) else { continue };
        if !seen.insert((a.min(b), a.max(b))) {
            continue;
        }
        let (pa, pb) = (nodes[a].pos, nodes[b].pos);
        let mut points = vec![pa];
        if let (Some(cx), Some(cy), Some(_)) = (e.cx, e.cy, e.r) {
            // Дуга по меньшей стороне окружности, как рисует PoB.
            let c = Vec2::new(cx, cy);
            let (a0, a1) = ((pa - c).angle(), (pb - c).angle());
            let mut sweep = a1 - a0;
            if sweep > std::f32::consts::PI {
                sweep -= std::f32::consts::TAU;
            } else if sweep < -std::f32::consts::PI {
                sweep += std::f32::consts::TAU;
            }
            let steps = (sweep.abs() / 0.1).ceil().max(1.0) as usize;
            let (ra, rb) = ((pa - c).length(), (pb - c).length());
            for i in 1..steps {
                let t = i as f32 / steps as f32;
                points.push(c + Vec2::angled(a0 + sweep * t) * (ra + (rb - ra) * t));
            }
        }
        points.push(pb);
        let min = points.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let max = points.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        edges.push(Edge { a, b, points, min, max });
    }
    edges
}
