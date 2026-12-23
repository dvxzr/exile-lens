//! Картинки узлов дерева. PoB хранит их в файлах `.dds.zst`: сжатый zstd набор
//! одинаковых по размеру картинок в формате BC1. Здесь они распаковываются
//! в обычные листы RGBA, которые можно отдать видеокарте как есть.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};

use crate::tree::{NodeKind, Tree};

/// Лист с квадратными ячейками. Картинки обрезаны по кругу.
pub struct IconSheet {
    pub cell: u32,
    pub cols: u32,
    pub rows: u32,
    pub rgba: Vec<u8>,
}

/// Где лежит картинка узла: номер листа и номер ячейки.
#[derive(Debug, Clone, Copy)]
pub struct IconRef {
    pub sheet: usize,
    pub index: u32,
}

/// Собирает два листа: мелкий для обычных узлов и крупный для значимых и ключевых.
/// Возвращает листы и таблицу «номер узла → картинка».
pub fn build_icon_sheets(pob_root: &Path, tree: &Tree) -> Result<(Vec<IconSheet>, HashMap<u32, IconRef>)> {
    let dir = pob_root.join("src/TreeData").join(&tree.version);
    let mut files: HashMap<String, Option<Dds>> = HashMap::new();
    let mut slots: [HashMap<(String, u32), u32>; 2] = [HashMap::new(), HashMap::new()];
    let mut refs = HashMap::new();
    for node in &tree.nodes {
        let (Some(file), Some(index)) = (&node.icon_file, node.icon_index) else { continue };
        let sheet = if node.kind == NodeKind::Normal { 0 } else { 1 };
        let dds = files.entry(file.clone()).or_insert_with(|| Dds::open(&dir.join(file)).ok());
        if dds.as_ref().is_none_or(|d| index == 0 || index > d.layers) {
            continue;
        }
        let next = slots[sheet].len() as u32;
        let slot = *slots[sheet].entry((file.clone(), index)).or_insert(next);
        refs.insert(node.id, IconRef { sheet, index: slot });
    }
    let mut sheets = Vec::new();
    for (i, cell) in [64u32, 128].into_iter().enumerate() {
        let count = slots[i].len() as u32;
        let cols = (count as f32).sqrt().ceil().max(1.0) as u32;
        let rows = count.div_ceil(cols).max(1);
        let mut rgba = vec![0u8; (cols * cell * rows * cell * 4) as usize];
        for ((file, index), slot) in &slots[i] {
            let dds = files[file].as_ref().expect("the file was opened above");
            let icon = round(&resize(&dds.layer(*index)?, dds.width, dds.height, cell), cell);
            let (ox, oy) = ((slot % cols) * cell, (slot / cols) * cell);
            for y in 0..cell {
                let from = (y * cell * 4) as usize;
                let to = (((oy + y) * cols * cell + ox) * 4) as usize;
                rgba[to..to + (cell * 4) as usize].copy_from_slice(&icon[from..from + (cell * 4) as usize]);
            }
        }
        sheets.push(IconSheet { cell, cols, rows, rgba });
    }
    Ok((sheets, refs))
}

struct Dds {
    data: Vec<u8>,
    width: u32,
    height: u32,
    layers: u32,
    /// Сколько байт занимает одна картинка со всеми уменьшенными копиями.
    stride: usize,
    /// Байт на блок 4×4: 8 у BC1, 16 у BC7.
    block: usize,
}

const HEADER: usize = 148;

impl Dds {
    fn open(path: &Path) -> Result<Dds> {
        let packed = std::fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
        let mut data = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(packed.as_slice())
            .map_err(|e| anyhow!("{}: {e}", path.display()))?
            .read_to_end(&mut data)
            .with_context(|| format!("{} is damaged", path.display()))?;
        let u32_at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let (Some(height), Some(width), Some(mips), Some(format), Some(layers)) =
            (u32_at(12), u32_at(16), u32_at(28), u32_at(128), u32_at(140))
        else {
            bail!("{} is too short", path.display());
        };
        let block = match format {
            70..=72 => 8,
            97..=99 => 16,
            _ => bail!("{} is not a set of BC1 or BC7 images", path.display()),
        };
        if &data[..4] != b"DDS " {
            bail!("{} is not a DDS file", path.display());
        }
        let stride = (0..mips.max(1)).map(|k| blocks(width >> k) * blocks(height >> k) * block).sum();
        Ok(Dds { data, width, height, layers, stride, block })
    }

    /// Картинка с номером `index` (с единицы) в RGBA.
    fn layer(&self, index: u32) -> Result<Vec<u8>> {
        let (bw, bh) = (blocks(self.width), blocks(self.height));
        let start = HEADER + self.stride * (index as usize - 1);
        let src = self.data.get(start..start + bw * bh * self.block).ok_or_else(|| anyhow!("the file has no image number {index}"))?;
        let (w, h) = (self.width as usize, self.height as usize);
        if self.block == 16 {
            // BC7 разбирает готовая библиотека, она отдаёт точки как B, G, R, A.
            let mut pixels = vec![0u32; w * h];
            texture2ddecoder::decode_bc7(src, w, h, &mut pixels).map_err(|e| anyhow!("image {index} cannot be decoded: {e}"))?;
            return Ok(pixels
                .iter()
                .flat_map(|p| {
                    let [b, g, r, a] = p.to_le_bytes();
                    [r, g, b, a]
                })
                .collect());
        }
        let mut out = vec![0u8; w * h * 4];
        for (i, block) in src.as_chunks::<8>().0.iter().enumerate() {
            let colors = bc1_palette(u16::from_le_bytes([block[0], block[1]]), u16::from_le_bytes([block[2], block[3]]));
            let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
            let (bx, by) = ((i % bw) * 4, (i / bw) * 4);
            for p in 0..16 {
                let (x, y) = (bx + p % 4, by + p / 4);
                if x < w && y < h {
                    out[(y * w + x) * 4..][..4].copy_from_slice(&colors[((bits >> (p * 2)) & 3) as usize]);
                }
            }
        }
        Ok(out)
    }
}

fn blocks(px: u32) -> usize {
    (px.max(1) as usize).div_ceil(4)
}

/// Четыре цвета блока BC1: два заданы, два получаются смешением.
fn bc1_palette(c0: u16, c1: u16) -> [[u8; 4]; 4] {
    let rgb = |c: u16| {
        let (r, g, b) = ((c >> 11) & 31, (c >> 5) & 63, c & 31);
        [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
    };
    let (a, b) = (rgb(c0), rgb(c1));
    let mix = |x: u16, y: u16, wx: u16, wy: u16| ((x * wx + y * wy) / (wx + wy)) as u8;
    let solid = |c: [u16; 3]| [c[0] as u8, c[1] as u8, c[2] as u8, 255];
    if c0 > c1 {
        let third = |wx, wy| [mix(a[0], b[0], wx, wy), mix(a[1], b[1], wx, wy), mix(a[2], b[2], wx, wy), 255];
        [solid(a), solid(b), third(2, 1), third(1, 2)]
    } else {
        [solid(a), solid(b), [mix(a[0], b[0], 1, 1), mix(a[1], b[1], 1, 1), mix(a[2], b[2], 1, 1), 255], [0, 0, 0, 0]]
    }
}

/// Приводит картинку к квадрату `cell` на `cell`, усредняя соседние точки.
fn resize(src: &[u8], w: u32, h: u32, cell: u32) -> Vec<u8> {
    if w == cell && h == cell {
        return src.to_vec();
    }
    let mut out = vec![0u8; (cell * cell * 4) as usize];
    for y in 0..cell {
        for x in 0..cell {
            let (fx, fy) = ((x as f32 + 0.5) * w as f32 / cell as f32 - 0.5, (y as f32 + 0.5) * h as f32 / cell as f32 - 0.5);
            let (x0, y0) = (fx.floor().max(0.0) as u32, fy.floor().max(0.0) as u32);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (tx, ty) = ((fx - x0 as f32).clamp(0.0, 1.0), (fy - y0 as f32).clamp(0.0, 1.0));
            for c in 0..4 {
                let at = |px: u32, py: u32| src[((py * w + px) * 4 + c) as usize] as f32;
                let v = at(x0, y0) * (1.0 - tx) * (1.0 - ty)
                    + at(x1, y0) * tx * (1.0 - ty)
                    + at(x0, y1) * (1.0 - tx) * ty
                    + at(x1, y1) * tx * ty;
                out[((y * cell + x) * 4 + c) as usize] = v.round() as u8;
            }
        }
    }
    out
}

/// Обрезает картинку по кругу с мягким краем.
fn round(src: &[u8], cell: u32) -> Vec<u8> {
    let mut out = src.to_vec();
    let half = cell as f32 / 2.0;
    for y in 0..cell {
        for x in 0..cell {
            let d = ((x as f32 + 0.5 - half).powi(2) + (y as f32 + 0.5 - half).powi(2)).sqrt();
            let keep = (half - 0.5 - d).clamp(0.0, 1.0);
            let a = &mut out[((y * cell + x) * 4 + 3) as usize];
            *a = (*a as f32 * keep) as u8;
        }
    }
    out
}

/// Картина класса или восхождения из данных дерева, уменьшенная вдвое. Возвращает ширину, высоту и точки RGBA.
pub fn class_art(pob_root: &Path, tree_version: &str, index: u32) -> Result<(u32, u32, Vec<u8>)> {
    let file = pob_root.join("src/TreeData").join(tree_version).join("ascendancy-background_1500_1500_BC7.dds.zst");
    let dds = Dds::open(&file)?;
    if index == 0 || index > dds.layers {
        bail!("{} has no image number {index}", file.display());
    }
    let full = dds.layer(index)?;
    let (w, h) = (dds.width / 2, dds.height / 2);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let at = |dx: u32, dy: u32| full[(((y * 2 + dy) * dds.width + x * 2 + dx) * 4 + c) as usize] as u32;
                out[((y * w + x) * 4 + c) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8;
            }
        }
    }
    Ok((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bc1_colors() {
        // Чистый красный и чистый синий, первый больше второго: четыре непрозрачных цвета.
        let p = bc1_palette(0xF800, 0x001F);
        assert_eq!(p[0], [255, 0, 0, 255]);
        assert_eq!(p[1], [0, 0, 255, 255]);
        assert_eq!(p[2], [170, 0, 85, 255]);
        // Первый не больше второго: четвёртый цвет прозрачный.
        assert_eq!(bc1_palette(0x001F, 0xF800)[3], [0, 0, 0, 0]);
    }

    #[test]
    fn corners_become_transparent() {
        let img = round(&[255u8; 8 * 8 * 4], 8);
        assert_eq!(img[3], 0, "угол прозрачный");
        assert_eq!(img[(4 * 8 + 4) * 4 + 3], 255, "середина на месте");
    }

    #[test]
    fn resize_keeps_flat_color() {
        let img = resize(&[100u8; 6 * 6 * 4], 6, 6, 4);
        assert!(img.iter().all(|&v| v == 100));
    }
}
