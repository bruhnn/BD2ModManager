use std::{fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

use rapidhash::v3::rapidhash_v3;

use crate::mods::BD2ModType;

pub fn folder_added_at(path: &Path) -> i64 {
    let now = SystemTime::now();
    let created = fs::metadata(path).and_then(|m| m.created()).unwrap_or(now);
    created
        .min(now)
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn extract_character_id(filename: &str, prefix: &str) -> Option<String> {
    if filename.starts_with(prefix) && filename.ends_with(".modfile") {
        let without_prefix = &filename[prefix.len()..];
        let without_suffix = &without_prefix[..without_prefix.len() - 8]; // Remove ".modfile"

        // Handle cases like "123" or "123_456"
        if let Some(underscore_pos) = without_suffix.find('_') {
            without_suffix[..underscore_pos].to_string().into()
        } else {
            without_suffix.to_string().into()
        }
    } else {
        None
    }
}

pub fn get_mod_type(folder_path: &Path) -> Option<BD2ModType> {
    if let Ok(entries) = fs::read_dir(folder_path) {
        let patterns = [
            ("Cutscene", "cutscene_char"),
            ("Standing", "char"),
            ("Dating", "illust_dating"),
            ("Scene", "illust_special"),
            ("Scene", "specialillust"),
            ("Scene", "illust_talk"),
            ("Scene", "storypack2_2"),
            ("NPC", "npc"),
            ("Minigame", "RhythmHitAnim"),
        ];

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                    let filename_lower = filename.to_lowercase();
                    if filename_lower.ends_with(".modfile") {
                        for (mod_type_str, prefix) in &patterns {
                            if *mod_type_str == "Minigame" {
                                if filename_lower.starts_with(&prefix.to_lowercase()) {
                                    return Some(BD2ModType::Minigame { id: None });
                                }
                            } else if let Some(mod_id) =
                                extract_character_id(&filename_lower, prefix)
                            {
                                return match *mod_type_str {
                                    "Standing" => Some(BD2ModType::Standing { id: mod_id }),
                                    "Cutscene" => Some(BD2ModType::Cutscene { id: mod_id }),
                                    "Dating" => Some(BD2ModType::Dating {
                                        id: mod_id,
                                        real_id: filename_lower[prefix.len()..filename_lower.len() - 8].to_string(),
                                    }),
                                    "Scene" => Some(BD2ModType::Scene { id: mod_id }),
                                    "NPC" => Some(BD2ModType::NPC { id: mod_id }),
                                    _ => None,
                                };
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

pub fn get_mod_asset(folder_path: &Path) -> Option<String> {
    fs::read_dir(folder_path).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        let is_modfile = path.is_file()
            && path
                .extension()
                .map_or(false, |ext| ext.eq_ignore_ascii_case("modfile"));
        if !is_modfile {
            return None;
        }
        let stem = path.file_stem()?.to_string_lossy().to_lowercase();
        (stem != "intro").then_some(stem)
    })
}

pub fn game_folder_name(mod_name: &str) -> String {
    format!(
        "{}_{:016x}",
        mod_name.rsplit('/').next().unwrap(),
        rapidhash_v3(mod_name.as_bytes())
    )
}
