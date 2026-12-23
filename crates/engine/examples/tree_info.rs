//! Печатает сводку по дереву: сколько узлов каждого вида, размеры и границы.
use std::collections::BTreeMap;
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let engine = exile_lens_engine::Engine::start(&root.join("vendor/PathOfBuilding-PoE2"), &root.join("target/test-pob-user"))?;
    engine.load_demo()?;
    let tree = engine.tree()?;
    let mut kinds: BTreeMap<String, (usize, f32, f32)> = BTreeMap::new();
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for n in &tree.nodes {
        let e = kinds.entry(format!("{:?}{}", n.kind, if n.ascendancy.is_some() { " (восхождение)" } else { "" })).or_insert((
            0,
            f32::MAX,
            0.0,
        ));
        *e = (e.0 + 1, e.1.min(n.size), e.2.max(n.size));
        (x0, x1, y0, y1) = (x0.min(n.x), x1.max(n.x), y0.min(n.y), y1.max(n.y));
    }
    println!("узлов {}, связей {}, границы x {x0}..{x1}, y {y0}..{y1}", tree.nodes.len(), tree.edges.len());
    for (k, (n, a, b)) in kinds {
        println!("{k}: {n}, размер {a}..{b}");
    }
    let s = engine.tree_state()?;
    println!("взято {:?}, очков {}, восхождение {:?}", s.alloc, s.used, s.ascendancy);
    for n in tree.nodes.iter().filter(|n| s.alloc.contains(&n.id) || n.icon_file.is_some()).take(4) {
        println!("{:?}", n);
    }
    let t = std::time::Instant::now();
    let (sheets, refs) = exile_lens_engine::build_icon_sheets(&root.join("vendor/PathOfBuilding-PoE2"), &tree)?;
    for s in &sheets {
        println!("лист иконок: ячейка {}, {}x{}", s.cell, s.cols, s.rows);
    }
    println!("иконок у узлов {}, за {:?}", refs.len(), t.elapsed());
    Ok(())
}
