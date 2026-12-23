//! Изменения итогов расчёта словами: «+37,9% урона в секунду».

use exile_lens_engine::StatChange;

use crate::i18n::Tr;

// Показатель PoB, ключ подписи, показывать ли в процентах от прежнего значения, единица.
const SHOWN: &[(&str, &str, bool, &str)] = &[
    ("CombinedDPS", "gain.dps", true, ""),
    ("Speed", "gain.rate", true, ""),
    ("CritChance", "gain.crit", false, "%"),
    ("Life", "gain.life", true, ""),
    ("EnergyShield", "gain.es", true, ""),
    ("Mana", "gain.mana", true, ""),
    ("Spirit", "gain.spirit", false, ""),
    ("Armour", "gain.armour", true, ""),
    ("Evasion", "gain.evasion", true, ""),
    ("FireResist", "gain.res_fire", false, "%"),
    ("ColdResist", "gain.res_cold", false, "%"),
    ("LightningResist", "gain.res_lightning", false, "%"),
    ("ChaosResist", "gain.res_chaos", false, "%"),
    ("Str", "gain.str", false, ""),
    ("Dex", "gain.dex", false, ""),
    ("Int", "gain.int", false, ""),
];

/// Строки изменений в порядке важности. Второе значение говорит, к лучшему ли изменение.
pub fn changes(list: &[StatChange], tr: &Tr) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for (key, label, percent, unit) in SHOWN {
        let Some(c) = list.iter().find(|c| c.key == *key) else { continue };
        let diff = c.after - c.before;
        let sign = if diff > 0.0 { "+" } else { "" };
        let label = tr.t(label);
        let text = if *percent && c.before.abs() > 1e-9 {
            format!("{sign}{}% {label}", tr.num(diff / c.before * 100.0, 1))
        } else {
            format!("{sign}{}{unit} {label}", tr.num(diff, if diff.fract().abs() < 1e-9 { 0 } else { 1 }))
        };
        out.push((text, diff > 0.0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn changes_read_as_text() {
        let c = |key: &str, before: f64, after: f64| StatChange { key: key.into(), before, after };
        let list = [c("CombinedDPS", 100.0, 137.9), c("Int", 15.0, 25.0), c("FireResist", -60.0, -75.0), c("TotalDPS", 1.0, 2.0)];
        let ru = changes(&list, &Tr::new(Lang::Ru));
        assert_eq!(ru[0], ("+37,9% урона в секунду".to_string(), true));
        assert_eq!(ru[1], ("−15% к сопротивлению огню".to_string(), false));
        assert_eq!(ru[2], ("+10 интеллекта".to_string(), true));
        assert_eq!(ru.len(), 3, "TotalDPS повторяет CombinedDPS и не показывается");
        let en = changes(&list, &Tr::new(Lang::En));
        assert_eq!(en[0].0, "+37.9% damage per second");
        assert_eq!(en[2].0, "+10 Intelligence");
    }
}
