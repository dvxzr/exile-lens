//! Делает из билда-примера «другой билд» для проверки сравнения: другое оружие, кольцо и узлы дерева.
//! Печатает его код: `cargo run --example other_build > other.txt`.
use std::path::PathBuf;

use exile_lens_engine::Engine;

fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let engine = Engine::start(&root.join("vendor/PathOfBuilding-PoE2"), &root.join("target/test-pob-user"))?;
    engine.load_demo()?;
    let wand = engine.craft_best("Weapon 1", "Siphoning Wand")?;
    let wand = engine.craft("Weapon 1", "Siphoning Wand", &wand)?;
    engine.equip_item("Weapon 1", &wand.raw)?;
    let ring = "Rarity: RARE\nTest Band\nSapphire Ring\nImplicits: 1\n+25% to Cold Resistance\n60% increased Lightning Damage\n+150 to maximum Life\n18% increased Cast Speed";
    engine.equip_item("Ring 1", ring)?;
    // Узлы, которых в примере нет: значимые рядом с уже взятыми.
    let tree = engine.tree()?;
    let mut taken = 0;
    for node in tree.nodes.iter().filter(|n| n.kind == exile_lens_engine::NodeKind::Notable && n.ascendancy.is_none()) {
        let preview = engine.node_preview(node.id)?;
        if !preview.removing
            && (1..=4).contains(&preview.path.len())
            && preview.changes.iter().any(|c| c.key == "CombinedDPS" && c.after > c.before)
        {
            engine.toggle_node(node.id)?;
            taken += 1;
            if taken == 4 {
                break;
            }
        }
    }
    eprintln!("другой билд: урон {:.0}", engine.summary()?.stat("CombinedDPS"));
    println!("{}", engine.export_code()?);
    Ok(())
}
