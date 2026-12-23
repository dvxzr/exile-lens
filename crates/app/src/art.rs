//! Картинки вещей и камней. В данных Path of Building их нет, поэтому они скачиваются
//! с poe2db.tw по пути из данных игры и сохраняются на диск: второй раз сеть не нужна.
//!
//! Наружу уходит только путь картинки. Переменная `EXILE_LENS_NO_ART=1` выключает загрузку.

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, Rect, Vec2};
use serde::Deserialize;

const HOST: &str = "https://cdn.poe2db.tw/image/";

#[derive(Deserialize, Default)]
struct Paths {
    items: HashMap<String, String>,
    gems: HashMap<String, String>,
    /// Уникальные вещи по английскому названию: у них своя картинка.
    #[serde(default)]
    uniques: HashMap<String, String>,
}

enum Slot {
    Loading,
    /// Исходная картинка и её копии, уменьшенные под размеры, в которых её рисуют.
    Ready(Picture),
    Missing,
}

struct Picture {
    full: image::RgbaImage,
    sized: HashMap<(u32, u32), egui::TextureHandle>,
}

/// Сколько уменьшенных копий одной картинки держать. При растягивании окна размеры плиток
/// меняются на каждом кадре, и без предела копии копились бы.
const COPIES: usize = 6;

type Loaded = (String, Option<image::RgbaImage>);

pub struct Art {
    paths: Paths,
    slots: HashMap<String, Slot>,
    jobs: Option<Sender<String>>,
    done: Receiver<Loaded>,
}

impl Art {
    /// `wake` вызывается, когда картинка готова, чтобы окно перерисовалось.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Art {
        let paths = {
            let mut text = String::new();
            let packed: &[u8] = include_bytes!("../assets/art.json.gz");
            match flate2::read::GzDecoder::new(packed).read_to_string(&mut text) {
                Ok(_) => serde_json::from_str(&text).unwrap_or_default(),
                Err(_) => Paths::default(),
            }
        };
        let (job_tx, job_rx) = channel::<String>();
        let (done_tx, done) = channel::<Loaded>();
        let enabled = std::env::var_os("EXILE_LENS_NO_ART").is_none();
        if enabled {
            let job_rx = Arc::new(Mutex::new(job_rx));
            let wake = Arc::new(wake);
            let dir = crate::paths::data_dir().join("art");
            // Два потока: картинок на экране десятки, а сайт чужой, не стоит открывать много соединений.
            for i in 0..2 {
                let (job_rx, done_tx, wake, dir) = (job_rx.clone(), done_tx.clone(), wake.clone(), dir.clone());
                let _ = std::thread::Builder::new().name(format!("art-{i}")).spawn(move || {
                    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).user_agent("exile-lens").build();
                    loop {
                        let job = job_rx.lock().ok().and_then(|rx| rx.recv().ok());
                        let Some(path) = job else { return };
                        let image = fetch(&agent, &dir, &path);
                        if done_tx.send((path, image)).is_err() {
                            return;
                        }
                        wake();
                    }
                });
            }
        }
        Art { paths, slots: HashMap::new(), jobs: enabled.then_some(job_tx), done }
    }

    /// Забирает готовые картинки. Вызывается раз в кадр.
    pub fn poll(&mut self) {
        while let Ok((path, image)) = self.done.try_recv() {
            let slot = match image {
                Some(full) => Slot::Ready(Picture { full, sized: HashMap::new() }),
                None => Slot::Missing,
            };
            self.slots.insert(path, slot);
        }
    }

    /// Есть ли картинки, которые ещё скачиваются.
    pub fn busy(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading))
    }

    /// Картинка, уменьшенная ровно до `fit` точек экрана. Видеокарта при сильном уменьшении
    /// берёт лишь соседние точки и картинка выходит мутной, поэтому уменьшаем сами, с хорошим фильтром.
    fn texture(&mut self, ctx: &egui::Context, path: Option<String>, fit: Vec2) -> Option<(&egui::TextureHandle, Vec2)> {
        let path = path?;
        if !self.slots.contains_key(&path) {
            let sent = self.jobs.as_ref().is_some_and(|tx| tx.send(path.clone()).is_ok());
            self.slots.insert(path.clone(), if sent { Slot::Loading } else { Slot::Missing });
        }
        let Some(Slot::Ready(picture)) = self.slots.get_mut(&path) else { return None };
        let (w, h) = (picture.full.width() as f32, picture.full.height() as f32);
        // Увеличивать исходник незачем: больше точек, чем в нём есть, не станет.
        let scale = (fit.x / w).min(fit.y / h).min(1.0);
        let size = ((w * scale).round().max(1.0) as u32, (h * scale).round().max(1.0) as u32);
        if !picture.sized.contains_key(&size) {
            if picture.sized.len() >= COPIES {
                picture.sized.clear();
            }
            let small = if size == picture.full.dimensions() {
                picture.full.clone()
            } else {
                image::imageops::resize(&picture.full, size.0, size.1, image::imageops::FilterType::Lanczos3)
            };
            let pixels = egui::ColorImage::from_rgba_unmultiplied([size.0 as usize, size.1 as usize], small.as_raw());
            let name = format!("{path}@{}x{}", size.0, size.1);
            picture.sized.insert(size, ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR));
        }
        picture.sized.get(&size).map(|t| (t, Vec2::new(size.0 as f32, size.1 as f32)))
    }

    /// Рисует картинку вещи, вписывая её в прямоугольник. Место занимается всегда.
    /// `unique` это английское название уникальной вещи или пустая строка, `base` название базы.
    /// Если своей картинки у уникальной вещи нет или она не скачалась, рисуется картинка базы.
    pub fn item(&mut self, ui: &mut egui::Ui, unique: &str, base: &str, size: Vec2) {
        let own = self.paths.uniques.get(unique).filter(|path| !matches!(self.slots.get(*path), Some(Slot::Missing)));
        let path = own.or_else(|| self.paths.items.get(base)).cloned();
        self.paint(ui, path, size, 0);
    }

    /// Рисует значок камня по английскому названию умения или камня поддержки.
    pub fn gem(&mut self, ui: &mut egui::Ui, name: &str, size: f32) {
        let path = self.paths.gems.get(name).cloned();
        self.paint(ui, path, Vec2::splat(size), (size * 0.22) as u8);
    }

    fn paint(&mut self, ui: &mut egui::Ui, path: Option<String>, size: Vec2, radius: u8) {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let ctx = ui.ctx().clone();
        let points = ctx.pixels_per_point();
        let Some((texture, pixels)) = self.texture(&ctx, path, size * points) else { return };
        // Картинка рисуется точка в точку и встаёт на сетку экрана: так она не размывается.
        let shown = pixels / points;
        let corner = (rect.center() - shown / 2.0).to_vec2() * points;
        let min = egui::pos2(corner.x.round(), corner.y.round()) / points;
        egui::Image::new(texture).corner_radius(radius).paint_at(ui, Rect::from_min_size(min, shown));
    }
}

/// Название для поиска своей картинки: оно есть только у уникальных вещей.
pub fn unique_name<'a>(rarity: &str, name: &'a str) -> &'a str {
    if matches!(rarity, "UNIQUE" | "RELIC") {
        name
    } else {
        ""
    }
}

/// Берёт картинку с диска, а если её там нет, скачивает и сохраняет. Возвращает ширину, высоту и точки RGBA.
fn fetch(agent: &ureq::Agent, dir: &std::path::Path, path: &str) -> Option<image::RgbaImage> {
    // Путь приходит из собранного заранее словаря, но имя файла всё равно делаем безопасным.
    let safe: String = path.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let file: PathBuf = dir.join(format!("{safe}.webp"));
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(_) => {
            let url = format!("{HOST}{}.webp", path.replace(' ', "%20"));
            let mut bytes = Vec::new();
            agent.get(&url).call().ok()?.into_reader().take(4_000_000).read_to_end(&mut bytes).ok()?;
            if std::fs::create_dir_all(dir).is_ok() {
                let _ = std::fs::write(&file, &bytes);
            }
            bytes
        }
    };
    Some(image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP).ok()?.to_rgba8())
}
