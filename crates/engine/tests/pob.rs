//! Проверка на настоящем движке Path of Building 2 из `vendor/`.

use std::path::PathBuf;

use exile_lens_engine::Engine;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn spark_build_survives_export_and_import() {
    let user = root().join("target/test-pob-user");
    let engine = Engine::start(&root().join("vendor/PathOfBuilding-PoE2"), &user).expect("движок запускается");

    engine.new_build().unwrap();
    let empty = engine.summary().unwrap();
    assert!(empty.stat("Life") > 0.0, "у пустого персонажа есть здоровье");

    engine.run(r#"build.skillsTab:PasteSocketGroup("Spark 20/0  1\n")"#).unwrap();
    engine.recalc().unwrap();
    let spark = engine.summary().unwrap();
    assert_eq!(spark.main_skill, "Spark");
    assert!(spark.stat("TotalDPS") > 0.0, "Искра наносит урон: {:?}", spark.stat("TotalDPS"));

    let code = engine.export_code().unwrap();
    engine.new_build().unwrap();
    assert_ne!(engine.summary().unwrap().main_skill, "Spark");

    engine.load_code(&code).unwrap();
    let again = engine.summary().unwrap();
    assert_eq!(again.main_skill, "Spark");
    assert_eq!(again.stat("TotalDPS"), spark.stat("TotalDPS"));
    assert_eq!(again.stat("Life"), spark.stat("Life"));
    assert_eq!(again.stat("Mana"), spark.stat("Mana"));

    assert!(engine.load_code("мусор").is_err());

    engine.load_demo().unwrap();
    let demo = engine.summary().unwrap();
    assert_eq!((demo.class.as_str(), demo.level, demo.main_skill.as_str()), ("Sorceress", 90, "Spark"));
    assert!(demo.stat("Life") > spark.stat("Life"), "на 90 уровне здоровья больше, чем на первом");
    // Дерево: узлы и связи выгружаются, узел берётся вместе с путём и убирается обратно.
    let tree = engine.tree().unwrap();
    assert!(tree.nodes.len() > 2000 && tree.edges.len() > 2000, "узлов {}, связей {}", tree.nodes.len(), tree.edges.len());
    assert!(tree.edges.iter().any(|e| e.r.is_some()) && tree.edges.iter().any(|e| e.r.is_none()), "есть и дуги, и прямые");
    let before = engine.tree_state().unwrap();
    let target = tree
        .nodes
        .iter()
        .filter(|n| n.kind == exile_lens_engine::NodeKind::Notable && n.ascendancy.is_none())
        .find(|n| {
            let p = engine.node_preview(n.id).unwrap();
            (2..=8).contains(&p.path.len()) && p.changes.iter().any(|c| c.key == "Life" || c.key == "CombinedDPS")
        })
        .expect("рядом со стартом есть значимый узел, который что-то меняет");
    let preview = engine.node_preview(target.id).unwrap();
    assert!(!preview.removing);
    assert_eq!(engine.tree_state().unwrap().used, before.used, "предварительный расчёт не меняет билд");
    assert!(engine.toggle_node(target.id).unwrap());
    let after = engine.tree_state().unwrap();
    assert_eq!(after.used as usize, before.used as usize + preview.path.len());
    let now = engine.summary().unwrap();
    for c in &preview.changes {
        assert!(
            (now.stat(&c.key) - c.after).abs() < 1e-6 * c.after.abs().max(1.0),
            "{}: обещано {}, стало {}",
            c.key,
            c.after,
            now.stat(&c.key)
        );
    }
    println!("узел {} ({}), путь {}, изменения {:?}", target.name, target.id, preview.path.len(), preview.changes);
    // Обратный клик убирает сам узел и всё, что от него зависит. Путь до него остаётся.
    let removal = engine.node_preview(target.id).unwrap();
    assert!(removal.removing && !removal.path.is_empty());
    assert!(engine.toggle_node(target.id).unwrap());
    assert_eq!(engine.tree_state().unwrap().used as usize, after.used as usize - removal.path.len());

    std::fs::write(root().join("target/demo-code.txt"), engine.export_code().unwrap()).unwrap();
}
