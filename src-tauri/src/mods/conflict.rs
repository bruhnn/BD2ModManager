use std::collections::HashMap;

use crate::mods::BD2Mod;

pub fn detect_conflicts(mods: &mut HashMap<String, BD2Mod>) {
    let mut conflict_map: HashMap<String, Vec<String>> = HashMap::new();

    for (name, bd2_mod) in mods.iter_mut() {
        bd2_mod.conflicts_with.clear();
        if bd2_mod.mod_type.is_none() {
            continue;
        }
        if let Some(ref asset) = bd2_mod.asset {
            conflict_map
                .entry(asset.clone())
                .or_default()
                .push(name.clone());
        }
    }

    for names in conflict_map.values() {
        if names.len() < 2 {
            continue;
        }
        for name in names {
            if let Some(m) = mods.get_mut(name) {
                for other in names {
                    if other != name && !m.conflicts_with.contains(other) {
                        m.conflicts_with.push(other.clone());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::BD2ModType;

    fn cutscene(name: &str, asset: &str) -> (String, BD2Mod) {
        (
            name.to_string(),
            BD2Mod {
                name: name.to_string(),
                mod_type: Some(BD2ModType::Cutscene { id: "003694".into() }),
                asset: Some(asset.into()),
                ..Default::default()
            },
        )
    }

    #[test]
    fn split_cutscene_parts_do_not_conflict() {
        let mut mods: HashMap<_, _> = [
            cutscene("Olivier/main", "cutscene_char003694"),
            cutscene("Olivier/main_1", "cutscene_char003694_1"),
        ]
        .into_iter()
        .collect();
        detect_conflicts(&mut mods);
        assert!(mods.values().all(|m| m.conflicts_with.is_empty()));
    }

    #[test]
    fn same_asset_conflicts() {
        let mut mods: HashMap<_, _> = [
            cutscene("A", "cutscene_char003694"),
            cutscene("B", "cutscene_char003694"),
            cutscene("C", "cutscene_char003694_1"),
        ]
        .into_iter()
        .collect();
        detect_conflicts(&mut mods);
        assert_eq!(mods["A"].conflicts_with, vec!["B".to_string()]);
        assert_eq!(mods["B"].conflicts_with, vec!["A".to_string()]);
        assert!(mods["C"].conflicts_with.is_empty());
    }
}
