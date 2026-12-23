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
    assert!(demo.stat("TotalDPS") > spark.stat("TotalDPS") * 2.0, "вещи примера поднимают урон");
    // Обзор: дерево держит урон, пробные прибавки что-то дают, умений четыре, картина класса читается.
    let ov = engine.overview().unwrap();
    assert!(ov.tree_points > 20 && ov.tree.iter().any(|c| c.key == "CombinedDPS" && c.after > c.before));
    assert!(ov.boosts.iter().any(|b| b.kind == "damage") && ov.boosts.iter().any(|b| b.kind == "life"));
    assert_eq!(ov.skills.len(), 4);
    assert!(ov.skills[0].main && ov.skills[0].name == "Spark" && ov.skills[0].supports.len() == 4);
    assert!((ov.skills[0].dps - engine.summary().unwrap().stat("CombinedDPS")).abs() < 1e-6, "обзор не меняет основное умение");
    assert_eq!(ov.max_hits.len(), 5);
    let (w, h, rgba) = exile_lens_engine::class_art(
        &root().join("vendor/PathOfBuilding-PoE2"),
        &ov.tree_version,
        ov.art_index.expect("у чародейки есть картина"),
    )
    .unwrap();
    assert_eq!((w, h, rgba.len()), (750, 750, 750 * 750 * 4));
    assert!(rgba.chunks(4).filter(|p| p[3] > 0 && (p[0] > 30 || p[1] > 30 || p[2] > 30)).count() > 50_000, "картина не пустая");
    assert!(engine.set_main_skill(3).unwrap());
    assert_eq!(engine.summary().unwrap().main_skill, "Arc");
    assert!(!engine.set_main_skill(99).unwrap());
    engine.load_demo().unwrap();

    // Что усилит умение: обещанное сбывается и для уникальной вещи, и для узла дерева.
    let before_sug = engine.summary().unwrap();
    let sug = engine.suggestions().unwrap();
    assert_eq!(engine.summary().unwrap(), before_sug, "подбор не меняет билд");
    assert!(!sug.items.is_empty() && !sug.nodes.is_empty(), "вещей {}, узлов {}", sug.items.len(), sug.nodes.len());
    let dps_of = |list: &[exile_lens_engine::StatChange]| list.iter().find(|c| c.key == "CombinedDPS").map(|c| c.after).unwrap();
    assert!(sug.items.windows(2).all(|w| dps_of(&w[0].changes) >= dps_of(&w[1].changes)), "вещи идут от самой выгодной");
    let best = &sug.items[0];
    assert_eq!(best.rarity, "UNIQUE");
    assert!(engine.equip_item(&best.slot, &best.raw).unwrap());
    let got_dps = engine.summary().unwrap().stat("CombinedDPS");
    assert!((got_dps / dps_of(&best.changes) - 1.0).abs() < 1e-6, "{}: обещано {}, стало {got_dps}", best.name, dps_of(&best.changes));
    engine.load_demo().unwrap();
    let node = &sug.nodes[0];
    assert!(engine.toggle_node(node.id).unwrap());
    assert!((engine.summary().unwrap().stat("CombinedDPS") / dps_of(&node.changes) - 1.0).abs() < 1e-6);
    engine.load_demo().unwrap();

    // Сборка вещи: базы для слота, свойства с уровнями, обещанная прибавка сбывается.
    use exile_lens_engine::CraftPick;
    let bases = engine.craft_bases("Weapon 1").unwrap();
    assert!(bases.len() > 50 && bases.iter().any(|b| b.name == "Siphoning Wand" && b.kind == "Wand"));
    assert!(bases.iter().any(|b| b.phys_max.is_some()), "у оружия с атакой есть урон");
    assert!(engine.craft_bases("Ring 1").unwrap().iter().all(|b| b.kind == "Ring"));
    let empty = engine.craft("Weapon 1", "Siphoning Wand", &[]).unwrap();
    assert!(empty.families.len() > 20 && empty.families.iter().any(|f| f.prefix) && empty.families.iter().any(|f| !f.prefix));
    let more =
        empty.families.iter().find(|f| f.tiers[0].text.ends_with("% more Spell Damage")).expect("у жезла есть «больше урона от чар»");
    assert!(more.tiers.len() >= 5 && more.tiers.windows(2).all(|w| w[0].level >= w[1].level), "первый уровень лучший");
    let promised = more.gain.iter().find(|c| c.key == "CombinedDPS").expect("свойство меняет урон").clone();
    let pick = CraftPick { id: more.tiers[0].id.clone(), range: 0.5 };
    let one = engine.craft("Weapon 1", "Siphoning Wand", std::slice::from_ref(&pick)).unwrap();
    assert_eq!(one.families.iter().find(|f| f.key == more.key).unwrap().chosen, Some(1));
    assert!(one.raw.contains("more Spell Damage"), "{}", one.raw);
    // Примерка собранной вещи даёт тот же урон, что обещало свойство.
    let worn = engine.try_item("Weapon 1", &one.raw).unwrap();
    let got = worn.changes.iter().find(|c| c.key == "CombinedDPS").unwrap().after;
    assert!((got / promised.after - 1.0).abs() < 1e-9, "обещано {}, вышло {got}", promised.after);
    // Три префикса занимают все места: остальные префиксы недоступны, суффиксы доступны.
    let prefixes: Vec<CraftPick> =
        empty.families.iter().filter(|f| f.prefix).take(3).map(|f| CraftPick { id: f.tiers[0].id.clone(), range: 1.0 }).collect();
    let full = engine.craft("Weapon 1", "Siphoning Wand", &prefixes).unwrap();
    assert!(full.families.iter().filter(|f| f.prefix && f.chosen.is_none()).all(|f| f.blocked && f.gain.is_empty()));
    assert!(full.families.iter().any(|f| !f.prefix && !f.blocked));
    assert!(engine.equip_item("Weapon 1", &full.raw).unwrap());
    assert_eq!(engine.item_detail("Weapon 1").unwrap().lines.len(), 3);
    let best = engine.craft_best("Weapon 1", "Siphoning Wand").unwrap();
    assert!(best.len() >= 4 && best.len() <= 6, "{best:?}");
    let best_item = engine.craft("Weapon 1", "Siphoning Wand", &best).unwrap();
    let best_dps = engine.try_item("Weapon 1", &best_item.raw).unwrap().changes.iter().find(|c| c.key == "CombinedDPS").unwrap().after;
    assert!(best_dps > got, "вещь, заполненная по урону, сильнее вещи с одним свойством: {best_dps} и {got}");
    assert!(engine.craft("Weapon 1", "No Such Base", &[]).is_err());
    engine.load_demo().unwrap();

    // Условия боя: показаны только относящиеся к билду, эффект переключателя сбывается.
    let cfg = engine.config().unwrap();
    assert!(cfg.total > 400 && cfg.options.len() > 20 && cfg.options.len() < cfg.total / 2, "{} из {}", cfg.options.len(), cfg.total);
    let shock = cfg.options.iter().find(|o| o.var == "conditionEnemyShocked").expect("шок относится к билду с молнией");
    assert_eq!(shock.kind, "check");
    let promised = shock.effect.iter().find(|c| c.key == "CombinedDPS").expect("шок меняет урон").after;
    let dps_before = engine.summary().unwrap().stat("CombinedDPS");
    assert!(promised > dps_before * 1.1);
    assert!(engine.set_config("conditionEnemyShocked", &serde_json::json!(true)).unwrap());
    assert!((engine.summary().unwrap().stat("CombinedDPS") / promised - 1.0).abs() < 1e-9);
    let on = engine.config().unwrap();
    assert_eq!(on.options.iter().find(|o| o.var == "conditionEnemyShocked").unwrap().value, serde_json::json!(true));
    assert!(engine.set_config("conditionEnemyShocked", &serde_json::Value::Null).unwrap());
    assert!((engine.summary().unwrap().stat("CombinedDPS") / dps_before - 1.0).abs() < 1e-9);
    // Обычный враг вместо босса: сопротивление ниже, урон выше.
    let boss = cfg.options.iter().find(|o| o.var == "enemyIsBoss").unwrap();
    assert!(boss.choices.len() >= 3 && boss.choices.iter().any(|c| c.value == boss.value));
    assert!(engine.set_config("enemyIsBoss", &boss.choices[0].value).unwrap());
    assert!(engine.summary().unwrap().stat("CombinedDPS") > dps_before * 1.2);
    assert!(!engine.set_config("noSuchSetting", &serde_json::json!(1)).unwrap());
    engine.load_demo().unwrap();

    // Сравнение: другой билд это пример с другим кольцом и восемью узлами дерева.
    let mine_before = engine.summary().unwrap();
    let better_ring = "Rarity: RARE\nTest Band\nSapphire Ring\nImplicits: 1\n+25% to Cold Resistance\n60% increased Lightning Damage\n+150 to maximum Life";
    assert!(engine.equip_item("Ring 1", better_ring).unwrap());
    assert!(engine.toggle_node(64046).unwrap());
    let other_code = engine.export_code().unwrap();
    let other_dps = engine.summary().unwrap().stat("CombinedDPS");
    std::fs::write(root().join("target/other-code.txt"), &other_code).unwrap();
    engine.load_demo().unwrap();
    let t = std::time::Instant::now();
    let cmp = engine.compare(&other_code).unwrap();
    println!(
        "сравнение заняло {:?}, шаги: {:?}",
        t.elapsed(),
        cmp.steps.iter().map(|s| format!("{} -> {:.0}", s.part, s.dps)).collect::<Vec<_>>()
    );
    assert_eq!(engine.summary().unwrap(), mine_before, "сравнение не меняет свой билд");
    assert!((cmp.mine.dps() - mine_before.stat("CombinedDPS")).abs() < 1e-6 && (cmp.other.dps() - other_dps).abs() < 1e-6);
    let parts: Vec<&str> = cmp.steps.iter().map(|s| s.part.as_str()).collect();
    assert!(parts.contains(&"Ring 1") && parts.contains(&"tree") && parts.len() == 2, "{parts:?}");
    assert!((cmp.steps.last().unwrap().dps / other_dps - 1.0).abs() < 1e-6, "путь приводит к урону другого билда");
    assert!(cmp.residual.is_empty(), "{:?}", cmp.residual);
    assert!(cmp.only_other.iter().any(|n| n == "Principal Infusion") && cmp.only_mine.is_empty());
    assert_eq!(cmp.other.item("Ring 1").unwrap().name, "Test Band");
    assert!(cmp.other.art_index.is_some() && cmp.other.alloc.len() > cmp.mine.alloc.len() && cmp.mine.alloc.len() > 20);
    let their_ring = engine.compare_item("Ring 1").unwrap();
    assert_eq!(their_ring.name, "Test Band");
    assert!(their_ring.changes.iter().any(|c| c.key == "Life") && their_ring.lines.len() == 3);
    assert_eq!(engine.summary().unwrap(), mine_before, "примерка чужой вещи не меняет свой билд");
    assert!(cmp.mine.groups.iter().any(|g| g.main && g.gems.iter().any(|x| x.name == "Spark")));
    // Забираем первый шаг: урон становится таким, как обещал путь, и шагов остаётся меньше.
    let first = cmp.steps[0].clone();
    assert!(engine.take_part(&first.part).unwrap());
    assert!((engine.summary().unwrap().stat("CombinedDPS") / first.dps - 1.0).abs() < 1e-6);
    assert_eq!(engine.compare(&other_code).unwrap().steps.len(), 1);
    assert!(engine.take_part("all").unwrap());
    assert!((engine.summary().unwrap().stat("CombinedDPS") / other_dps - 1.0).abs() < 1e-6);
    assert!(engine.compare(&other_code).unwrap().steps.is_empty());
    assert!(engine.compare("мусор").is_err());
    engine.load_demo().unwrap();

    // Просмотр чужого билда: свой уходит в код, чужой открывается целиком, свой возвращается тем же.
    let own_code = engine.export_code().unwrap();
    engine.load_code(&other_code).unwrap();
    assert!((engine.summary().unwrap().stat("CombinedDPS") / other_dps - 1.0).abs() < 1e-6);
    assert_eq!(engine.slots().unwrap().iter().find(|s| s.slot == "Ring 1").unwrap().item.as_ref().unwrap().name, "Test Band");
    // Имя билда в код не попадает: при возврате оно передаётся отдельно.
    engine.load_xml(&exile_lens_engine::decode_code(&own_code).unwrap(), &mine_before.name).unwrap();
    assert_eq!(engine.summary().unwrap(), mine_before, "после просмотра свой билд тот же");
    engine.load_demo().unwrap();

    // Самоцветы: взятое гнездо дерева это слот, самоцвет в нём считается как любая вещь.
    const SOCKET: &str = "Jewel 28544";
    let dps = |e: &Engine| e.summary().unwrap().stat("CombinedDPS");
    let slots = engine.slots().unwrap();
    let jewel = slots.iter().find(|s| s.slot == SOCKET).expect("гнездо примера есть среди слотов");
    assert_eq!(jewel.socket, Some(28544));
    assert_eq!(slots.iter().filter(|s| s.socket.is_some()).count(), 1);
    let worn = jewel.item.as_ref().unwrap();
    assert!(worn.name == "Storm Shard" && worn.base == "Sapphire" && worn.kind == "Jewel");
    let gain = worn.changes.iter().find(|c| c.key == "CombinedDPS").expect("самоцвет даёт урон");
    assert!(gain.after > gain.before && (gain.after - dps(&engine)).abs() < 1e-6);
    assert!(engine.tree_state().unwrap().sockets.contains(&(28544, "Storm Shard".to_owned())));
    let card = engine.item_detail(SOCKET).unwrap();
    // У «Искры» нет шанса крита, поэтому третья строка самоцвета ей ничего не даёт.
    assert!(card.lines.len() == 3 && card.lines.iter().take(2).all(|l| !l.changes.is_empty()), "{:?}", card.lines);
    // Без гнезда самоцвет не работает, но остаётся в нём и возвращается вместе с гнездом.
    let with_jewel = dps(&engine);
    assert!(engine.toggle_node(28544).unwrap());
    assert!(engine.slots().unwrap().iter().all(|s| s.socket.is_none()));
    assert!((dps(&engine) - gain.before).abs() < 1e-6, "без гнезда урон как без самоцвета");
    assert!(engine.toggle_node(28544).unwrap());
    assert!((dps(&engine) - with_jewel).abs() < 1e-6);
    // Другой самоцвет: примерка обещает, надевание даёт обещанное. Кольцо в гнездо не идёт.
    let other_jewel = "Rarity: RARE\nTest Spark\nSapphire\nImplicits: 0\n30% increased Lightning Damage\n+40 to maximum Life";
    let trial = engine.try_item(SOCKET, other_jewel).unwrap();
    let promised = trial.changes.iter().find(|c| c.key == "CombinedDPS").unwrap().after;
    assert!(engine.equip_item(SOCKET, other_jewel).unwrap());
    assert!((dps(&engine) - promised).abs() < 1e-6);
    assert!(!engine.equip_item(SOCKET, "Rarity: RARE\nWrong Band\nSapphire Ring\nImplicits: 0\n+10 to maximum Life").unwrap());
    // Самоцвет с радиусом: дерево получает кольцо вокруг гнезда, обычный самоцвет кольца не даёт.
    assert!(engine.tree_state().unwrap().rings.is_empty());
    let radius_jewel = "Rarity: RARE\nTest Ring\nTime-Lost Sapphire\nRadius: Medium\nImplicits: 0\nNotable Passive Skills in Radius also grant 5% increased Lightning Damage";
    assert!(engine.equip_item(SOCKET, radius_jewel).unwrap());
    let rings = engine.tree_state().unwrap().rings;
    assert!(rings.len() == 1 && rings[0].0 == 28544 && rings[0].2 > rings[0].1 && rings[0].2 > 500.0, "{rings:?}");
    std::fs::write(root().join("target/ring-code.txt"), engine.export_code().unwrap()).unwrap();
    // Сборка самоцвета: базы есть, заполнение по урону находит свойства.
    let bases = engine.craft_bases(SOCKET).unwrap();
    assert!(
        bases.iter().any(|b| b.name == "Sapphire") && bases.iter().all(|b| b.kind == "Jewel"),
        "{:?}",
        bases.iter().map(|b| &b.name).collect::<Vec<_>>()
    );
    let picks = engine.craft_best(SOCKET, "Sapphire").unwrap();
    assert!(!picks.is_empty(), "заполнение по урону нашло свойства самоцвета");
    let crafted = engine.craft(SOCKET, "Sapphire", &picks).unwrap();
    assert!(engine.equip_item(SOCKET, &crafted.raw).unwrap());
    assert!(dps(&engine) > gain.before);
    // Сравнение: у другого билда гнездо и самоцвет, у своего гнезда нет. Путь переносит и то и другое.
    assert!(engine.equip_item(SOCKET, other_jewel).unwrap());
    let other_code = engine.export_code().unwrap();
    let other_dps = dps(&engine);
    engine.load_demo().unwrap();
    assert!(engine.toggle_node(28544).unwrap());
    let cmp = engine.compare(&other_code).unwrap();
    let parts: Vec<&str> = cmp.steps.iter().map(|s| s.part.as_str()).collect();
    assert_eq!(parts, vec!["tree", SOCKET], "самоцвет ждёт, пока перенесётся дерево с гнездом");
    assert!((cmp.steps.last().unwrap().dps / other_dps - 1.0).abs() < 1e-6 && cmp.residual.is_empty(), "{:?}", cmp.residual);
    assert_eq!(cmp.other.item(SOCKET).unwrap().name, "Test Spark");
    assert!(engine.take_part("tree").unwrap() && engine.take_part(SOCKET).unwrap());
    assert!((dps(&engine) / other_dps - 1.0).abs() < 1e-6);
    assert_eq!(engine.slots().unwrap().iter().find(|s| s.slot == SOCKET).unwrap().item.as_ref().unwrap().name, "Test Spark");
    engine.load_demo().unwrap();

    // Характеристики узлов: пример берёт интеллект, вариант узла меняется, новые узлы получают выбранную.
    let state = engine.tree_state().unwrap();
    assert!(state.attrs.len() > 5 && state.attrs.iter().all(|a| a.1 == 3), "{:?}", state.attrs);
    assert_eq!(state.attr_default, 3, "по умолчанию та характеристика, что чаще взята");
    let node = state.attrs[0].0;
    let options = engine.attribute_options(node).unwrap();
    assert_eq!(options.options.iter().map(|o| o.attr).collect::<Vec<_>>(), vec![1, 2, 3], "особые варианты закрыты");
    let current = options.options.iter().find(|o| o.current).unwrap();
    assert!(current.attr == 3 && current.changes.is_empty());
    let strength = options.options.iter().find(|o| o.attr == 1).unwrap();
    let change = |key: &str| strength.changes.iter().find(|c| c.key == key).map(|c| c.after - c.before);
    assert!(change("Str").unwrap() > 0.0 && change("Int").unwrap() < 0.0, "{:?}", strength.changes);
    let before = engine.summary().unwrap();
    assert!(engine.set_attribute(node, strength.index).unwrap());
    assert!(!engine.set_attribute(node, strength.index).unwrap(), "повторный выбор ничего не меняет");
    let after = engine.summary().unwrap();
    assert!((after.stat("Str") - before.stat("Str") - change("Str").unwrap()).abs() < 1e-6, "выбор даёт обещанное");
    assert!((after.stat("Int") - before.stat("Int") - change("Int").unwrap()).abs() < 1e-6);
    assert!(engine.tree_state().unwrap().attrs.contains(&(node, 1)));
    // Выбор переживает код билда.
    let code = engine.export_code().unwrap();
    engine.load_code(&code).unwrap();
    assert!(engine.tree_state().unwrap().attrs.contains(&(node, 1)));
    assert_eq!(engine.summary().unwrap().stat("Str"), after.stat("Str"));
    // Новый узел характеристики получает ловкость, и подсказка обещает именно её.
    assert!(engine.set_attribute_default(2).unwrap());
    assert_eq!(engine.tree_state().unwrap().attr_default, 2);
    let taken: std::collections::HashSet<u32> = engine.tree_state().unwrap().alloc.into_iter().collect();
    let tree = engine.tree().unwrap();
    let fresh = tree
        .nodes
        .iter()
        .filter(|n| n.attribute && !taken.contains(&n.id))
        .find(|n| engine.node_preview(n.id).is_ok_and(|p| p.path.len() == 1))
        .expect("рядом с билдом есть свободный узел характеристики");
    let preview = engine.node_preview(fresh.id).unwrap();
    let dex = preview.changes.iter().find(|c| c.key == "Dex").expect("подсказка считает узел с ловкостью");
    let before = engine.summary().unwrap().stat("Dex");
    assert!(engine.toggle_node(fresh.id).unwrap());
    assert!(engine.tree_state().unwrap().attrs.contains(&(fresh.id, 2)));
    assert!((engine.summary().unwrap().stat("Dex") - before - (dex.after - dex.before)).abs() < 1e-6);
    // Одна кнопка ставит интеллект всем узлам характеристик.
    assert_eq!(engine.set_attribute_all(3).unwrap(), 2);
    assert!(engine.tree_state().unwrap().attrs.iter().all(|a| a.1 == 3));
    assert_eq!(engine.set_attribute_all(3).unwrap(), 0);
    engine.load_demo().unwrap();

    // Умения: группы камней, вклад камней поддержки, подбор новых, уровни, добавление и удаление.
    let dps = |e: &Engine| e.summary().unwrap().stat("CombinedDPS");
    let start_dps = dps(&engine);
    let skills = engine.skills(Some(1)).unwrap();
    assert_eq!(skills.groups.len(), 4);
    let spark = &skills.groups[0];
    assert!(spark.main && spark.name == "Spark" && spark.gems.len() == 5 && (spark.dps.unwrap() - start_dps).abs() < 1e-6);
    assert!(!spark.gems[0].support && spark.gems[0].level == 20 && spark.gems[0].max_level >= 20);
    let destruction = spark.gems.iter().find(|g| g.name == "Controlled Destruction").unwrap();
    let promised = destruction.changes.iter().find(|c| c.key == "CombinedDPS").expect("камень поддержки даёт урон");
    assert!((promised.after - start_dps).abs() < 1e-6 && promised.before < promised.after);
    assert_eq!(dps(&engine), start_dps, "подробности не меняют билд");
    // Убрали камень: урон стал таким, как обещал его вклад.
    assert!(engine.remove_gem(1, destruction.slot).unwrap());
    assert!((dps(&engine) - promised.before).abs() < 1e-6);
    assert_eq!(engine.skills(None).unwrap().groups[0].gems.len(), 4);
    // Подбор: убранный камень снова среди вариантов и обещает прежний урон. Список идёт от самого выгодного.
    let t = std::time::Instant::now();
    let options = engine.support_options(1).unwrap();
    println!("камней поддержки для Искры: {}, подбор занял {:?}", options.len(), t.elapsed());
    let gain = |o: &exile_lens_engine::SupportOption| o.changes.iter().find(|c| c.key == "CombinedDPS").map_or(0.0, |c| c.after - c.before);
    assert!(options.len() > 20 && options.windows(2).all(|w| gain(&w[0]) >= gain(&w[1]) - 1e-9));
    assert!(
        options.iter().all(|o| !["Pierce I", "Elemental Focus", "Considered Casting"].contains(&o.name.as_str())),
        "камни группы не предлагаются"
    );
    let back = options.iter().find(|o| o.name == "Controlled Destruction").unwrap();
    assert!((back.changes.iter().find(|c| c.key == "CombinedDPS").unwrap().after - start_dps).abs() < 1e-6);
    assert!((dps(&engine) - promised.before).abs() < 1e-6, "подбор не меняет билд");
    assert!(engine.add_support(1, "Controlled Destruction").unwrap());
    assert!((dps(&engine) - start_dps).abs() < 1e-6);
    assert!(!engine.add_support(1, "Controlled Destruction").unwrap(), "второй такой же камень не добавляется");
    assert!(!engine.add_support(1, "Spark").unwrap(), "активное умение не камень поддержки");
    // Уровень камня: ниже уровень, ниже урон. За границы уровень не выходит.
    assert!(engine.set_gem_level(1, 1, 10).unwrap());
    assert!(dps(&engine) < start_dps * 0.8);
    assert!(engine.set_gem_level(1, 1, 999).unwrap());
    let top = engine.skills(None).unwrap().groups[0].gems[0].clone();
    assert_eq!(top.level, top.max_level);
    assert!(engine.set_gem_level(1, 1, 20).unwrap());
    assert!((dps(&engine) - start_dps).abs() < 1e-6);
    // Выключенный камень поддержки не считается: урон такой, как обещал его вклад. Включили, урон вернулся.
    let slot = engine.skills(None).unwrap().groups[0].gems.iter().find(|g| g.name == "Controlled Destruction").unwrap().slot;
    assert!(engine.set_gem_enabled(1, slot, false).unwrap());
    assert!(!engine.set_gem_enabled(1, slot, false).unwrap());
    assert!((dps(&engine) - promised.before).abs() < 1e-6);
    let off = engine.skills(Some(1)).unwrap().groups[0].gems.iter().find(|g| g.slot == slot).unwrap().clone();
    assert!(!off.enabled && off.changes.is_empty());
    assert!(engine.set_gem_enabled(1, slot, true).unwrap());
    assert!((dps(&engine) - start_dps).abs() < 1e-6);
    // Качество камня записывается, переживает код билда и не выходит за 20.
    assert!(engine.set_gem_quality(1, 1, 99).unwrap());
    assert_eq!(engine.skills(None).unwrap().groups[0].gems[0].quality, 20);
    let with_quality = dps(&engine);
    let code = engine.export_code().unwrap();
    engine.load_code(&code).unwrap();
    assert_eq!(engine.skills(None).unwrap().groups[0].gems[0].quality, 20);
    assert!((dps(&engine) - with_quality).abs() < 1e-6);
    println!("качество 20 у Искры: урон {start_dps:.0} -> {with_quality:.0}");
    engine.load_demo().unwrap();
    // Новое умение встаёт отдельной группой. Подбор для неё считается, не трогая основное умение.
    let names = engine.active_skills().unwrap();
    assert!(names.len() > 100 && names.contains(&"Fireball".to_owned()) && !names.contains(&"Pierce I".to_owned()));
    let added = engine.add_skill("Fireball").unwrap().unwrap();
    assert_eq!(added, 5);
    assert!(engine.add_skill("Pierce I").unwrap().is_none());
    let fire = engine.skills(Some(added)).unwrap();
    assert!(fire.groups[4].name == "Fireball" && fire.groups[4].dps.unwrap() > 0.0 && !fire.groups[4].main);
    assert!(!engine.support_options(added).unwrap().is_empty());
    assert!((dps(&engine) - start_dps).abs() < 1e-6 && engine.summary().unwrap().main_skill == "Spark");
    // Удаление группы перед основной сдвигает номер основной, но умение остаётся тем же.
    assert!(engine.set_main_skill(added).unwrap());
    assert!(engine.remove_group(2).unwrap());
    let after = engine.skills(None).unwrap();
    assert!(after.groups.len() == 4 && after.groups[3].main && after.groups[3].name == "Fireball");
    assert_eq!(engine.summary().unwrap().main_skill, "Fireball");
    // Удаление основной группы делает основной первую.
    assert!(engine.remove_group(4).unwrap());
    assert_eq!(engine.summary().unwrap().main_skill, "Spark");
    assert!(!engine.remove_group(9).unwrap());
    engine.load_demo().unwrap();

    // Персонаж: классы игры, смена уровня и восхождения, новый пустой билд.
    let classes = engine.classes().unwrap();
    let sorceress = classes.classes.iter().find(|c| c.name == "Sorceress").unwrap();
    assert!(classes.classes.len() >= 6 && classes.class_id == sorceress.id && classes.ascend_id == 0 && classes.level == 90);
    let stormweaver = sorceress.ascendancies.iter().find(|a| a.name == "Stormweaver").unwrap().id;
    assert!(!engine.set_character(0, 90).unwrap(), "без изменений ничего не происходит");
    let demo_before = engine.summary().unwrap();
    assert!(engine.set_character(stormweaver, 95).unwrap());
    let s = engine.summary().unwrap();
    assert!(s.ascendancy == "Stormweaver" && s.level == 95 && s.main_skill == "Spark");
    assert_eq!(engine.tree_state().unwrap().ascendancy.as_deref(), Some("Stormweaver"));
    assert!(s.stat("Life") > demo_before.stat("Life"), "выше уровень, больше здоровья");
    // Выбор переживает код билда и снимается обратно.
    let code = engine.export_code().unwrap();
    engine.load_code(&code).unwrap();
    let s = engine.summary().unwrap();
    assert!(s.ascendancy == "Stormweaver" && s.level == 95);
    assert!(engine.set_character(0, 90).unwrap());
    assert_eq!(engine.summary().unwrap().stats, demo_before.stats, "вернули уровень и восхождение, числа прежние");
    assert!(engine.set_character(0, 500).unwrap());
    assert_eq!(engine.summary().unwrap().level, 100, "уровень не выходит за 100");
    // Новый билд другого класса пуст: ни вещей, ни умений, только стартовый узел.
    let monk = classes.classes.iter().find(|c| c.name == "Monk").unwrap();
    let invoker = monk.ascendancies.iter().find(|a| a.name == "Invoker").unwrap().id;
    engine.new_character(monk.id, invoker, 70).unwrap();
    let s = engine.summary().unwrap();
    // Без камней основным умением остаётся обычный удар, который есть у любого персонажа.
    println!("умение пустого билда: {:?}", s.main_skill);
    assert!(
        s.class == "Monk" && s.ascendancy == "Invoker" && s.level == 70 && s.main_skill != "Spark",
        "{} {} {}",
        s.class,
        s.ascendancy,
        s.level
    );
    assert!(engine.slots().unwrap().iter().all(|slot| slot.item.is_none()));
    assert!(engine.skills(None).unwrap().groups.is_empty());
    assert!(engine.tree_state().unwrap().used == 0 && s.stat("Life") > 0.0);
    // Пустой билд можно развивать: узел берётся, умение добавляется и считается.
    assert!(engine.overview().is_ok() && engine.suggestions().is_ok() && engine.damage().is_ok());
    let group = engine.add_skill("Falling Thunder").unwrap().unwrap();
    assert!(engine.skills(Some(group)).unwrap().groups[0].name == "Falling Thunder");
    assert!(engine.new_character(999, 0, 1).is_err());
    engine.load_demo().unwrap();

    // Имя билда: задаётся отдельно от кода и возвращается при загрузке с именем.
    engine.set_name("Искра, щит").unwrap();
    assert_eq!(engine.summary().unwrap().name, "Искра, щит");
    let code = engine.export_code().unwrap();
    engine.load_xml(&exile_lens_engine::decode_code(&code).unwrap(), "Другое имя").unwrap();
    assert_eq!(engine.summary().unwrap().name, "Другое имя");
    engine.load_demo().unwrap();

    // Заметки: записываются в билд, переживают код билда и отмену.
    assert_eq!(engine.summary().unwrap().notes, "");
    let before = engine.snapshot().unwrap();
    let note = "Сначала поднять сопротивление холоду.\nПотом искать кольцо на молнию: +30%.";
    engine.set_notes(note).unwrap();
    assert_eq!(engine.summary().unwrap().notes, note);
    let code = engine.export_code().unwrap();
    engine.load_demo().unwrap();
    assert_eq!(engine.summary().unwrap().notes, "");
    engine.load_code(&code).unwrap();
    assert_eq!(engine.summary().unwrap().notes, note, "заметки лежат в коде билда");
    let mut notes_history = exile_lens_engine::History::default();
    assert!(notes_history.record(&engine, before, "notes").unwrap());
    assert!(notes_history.undo(&engine).unwrap());
    assert_eq!(engine.summary().unwrap().notes, "");
    // Цветовые коды PoB в чужих заметках не показываются.
    engine.set_notes("^xFF0000Важно:^7 брать щит").unwrap();
    assert_eq!(engine.summary().unwrap().notes, "Важно: брать щит");
    engine.load_demo().unwrap();

    // Отмена: шаг назад возвращает билд целиком, шаг вперёд повторяет изменение.
    let mut history = exile_lens_engine::History::default();
    let start = engine.summary().unwrap();
    let nodes_at_start = engine.tree_state().unwrap().alloc.len();
    assert!(!history.undo(&engine).unwrap() && history.undo_kind().is_none());
    let before = engine.snapshot().unwrap();
    assert!(!history.record(&engine, before, "node").unwrap(), "без изменения шаг не записывается");
    let before = engine.snapshot().unwrap();
    assert!(engine.toggle_node(64046).unwrap());
    assert!(history.record(&engine, before, "node").unwrap());
    let with_node = engine.summary().unwrap();
    let nodes_with_node = engine.tree_state().unwrap().alloc.len();
    let before = engine.snapshot().unwrap();
    assert!(engine.equip_item("Ring 1", better_ring).unwrap());
    assert!(history.record(&engine, before, "item").unwrap());
    let with_both = engine.summary().unwrap();
    assert!(nodes_with_node > nodes_at_start && with_both != with_node);
    assert_eq!(history.undo_kind(), Some("item"));
    assert!(history.undo(&engine).unwrap());
    assert_eq!(engine.summary().unwrap(), with_node, "отмена вещи возвращает билд с узлом");
    assert_eq!(engine.tree_state().unwrap().alloc.len(), nodes_with_node);
    assert_eq!((history.undo_kind(), history.redo_kind()), (Some("node"), Some("item")));
    assert!(history.undo(&engine).unwrap());
    assert_eq!(engine.summary().unwrap(), start, "вторая отмена возвращает начало");
    assert_eq!(engine.tree_state().unwrap().alloc.len(), nodes_at_start);
    assert!(!history.undo(&engine).unwrap());
    assert!(history.redo(&engine).unwrap() && history.redo(&engine).unwrap() && !history.redo(&engine).unwrap());
    assert_eq!(engine.summary().unwrap(), with_both, "шаги вперёд возвращают оба изменения");
    assert!(history.undo(&engine).unwrap());
    let before = engine.snapshot().unwrap();
    assert!(engine.set_config("conditionEnemyShocked", &serde_json::Value::Bool(true)).is_ok());
    assert!(history.record(&engine, before, "config").unwrap());
    assert!(history.redo_kind().is_none(), "новое изменение стирает шаги вперёд");
    assert!(history.undo(&engine).unwrap());
    assert_eq!(engine.summary().unwrap(), with_node);
    engine.load_demo().unwrap();

    // Разбор урона: цепочка сходится на каждом шаге и заканчивается тем же уроном, что в сводке.
    let dmg = engine.damage().unwrap();
    assert_eq!((dmg.skill.as_str(), dmg.main_type.as_str()), ("Spark", "Lightning"));
    assert!(dmg.level >= 20, "уровень умения с бонусами вещей: {}", dmg.level);
    let steps = dmg.steps();
    for pair in steps.windows(2) {
        let expected = match (pair[1].factor, pair[1].add) {
            (Some(f), _) => pair[0].value * f,
            (_, Some(a)) => pair[0].value + a,
            _ => unreachable!(),
        };
        assert!((expected / pair[1].value - 1.0).abs() < 0.01, "{:?} -> {:?}", pair[0], pair[1]);
    }
    let dps = engine.summary().unwrap().stat("CombinedDPS");
    assert!((steps.last().unwrap().value / dps - 1.0).abs() < 1e-9);
    assert!(steps.iter().any(|s| s.kind == exile_lens_engine::StepKind::Increased), "увеличения выделены отдельным шагом: {steps:?}");
    let inc_sum: f64 = dmg.sources.inc.iter().map(|s| s.value).sum();
    assert!((inc_sum - dmg.inc).abs() < 1e-6, "источники увеличений дают в сумме {inc_sum}, а в расчёте {}", dmg.inc);
    assert!(dmg.sources.inc.iter().any(|s| s.kind == "item" && s.label == "Storm Song"));

    // Вещи: в примере надеты все десять слотов и самоцвет, вклад вещи и её строк сходится с расчётом.
    let slots = engine.slots().unwrap();
    // Десять основных слотов, самоцвет и две фласки надеты; второй набор оружия и обереги пусты.
    assert_eq!(slots.len(), 18);
    let extra = ["Weapon 1 Swap", "Weapon 2 Swap", "Charm 1", "Charm 2", "Charm 3"];
    assert!(slots.iter().filter(|s| extra.contains(&s.slot.as_str())).all(|s| s.item.is_none()));
    assert_eq!(slots.iter().find(|s| s.slot == "Flask 1").unwrap().item.as_ref().unwrap().base, "Colossal Life Flask");
    assert!(
        slots.iter().filter(|s| !extra.contains(&s.slot.as_str())).all(|s| s.item.is_some()),
        "пустые слоты: {:?}",
        slots.iter().filter(|s| s.item.is_none()).map(|s| &s.slot).collect::<Vec<_>>()
    );
    let wand = engine.item_detail("Weapon 1").unwrap();
    assert_eq!((wand.name.as_str(), wand.base.as_str(), wand.rarity.as_str()), ("Storm Song", "Siphoning Wand", "RARE"));
    assert_eq!(wand.lines.len(), 6);
    assert!(wand.lines.iter().all(|l| !l.unsupported), "движок понял все строки жезла: {:?}", wand.lines);
    let gain = |changes: &[exile_lens_engine::StatChange], key: &str| changes.iter().find(|c| c.key == key).map(|c| c.after / c.before);
    assert!(gain(&wand.changes, "CombinedDPS").unwrap() > 1.5, "жезл заметно поднимает урон");
    for l in &wand.lines {
        println!("{:55} {:?}", l.text, l.changes.iter().map(|c| format!("{} {:.1}->{:.1}", c.key, c.before, c.after)).collect::<Vec<_>>());
    }
    let spell = wand.lines.iter().find(|l| l.text.contains("increased Spell Damage")).unwrap();
    assert!(gain(&spell.changes, "CombinedDPS").unwrap() > 1.05);
    let robe = engine.item_detail("Body Armour").unwrap();
    assert!(robe.props.iter().any(|p| p.key == "EnergyShield" && p.value > 100.0), "{:?}", robe.props);
    // Примерка не меняет билд, а её обещание сбывается после надевания.
    let ring = "Rarity: RARE\nTest Band\nSapphire Ring\nImplicits: 1\n+25% to Cold Resistance\n60% increased Lightning Damage\n+150 to maximum Life";
    let now = engine.summary().unwrap();
    let trial = engine.try_item("Ring 1", ring).unwrap();
    assert_eq!(engine.summary().unwrap().stat("Life"), now.stat("Life"));
    assert!(trial.changes.iter().any(|c| c.key == "Life"));
    assert!(engine.try_item("Ring 1", "это не вещь").unwrap().unreadable);
    assert!(engine.try_item("Helmet", ring).unwrap().wrong_slot);
    assert!(!engine.equip_item("Helmet", ring).unwrap());
    assert!(engine.equip_item("Ring 1", ring).unwrap());
    let worn = engine.summary().unwrap();
    for c in &trial.changes {
        assert!(
            (worn.stat(&c.key) - c.after).abs() < 1e-6 * c.after.abs().max(1.0),
            "{}: обещано {}, стало {}",
            c.key,
            c.after,
            worn.stat(&c.key)
        );
    }
    engine.load_demo().unwrap();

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
