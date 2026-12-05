use std::fs;
use tauri::Manager;

const CHARACTERS: &str = include_str!("../../data/characters.json");

pub fn move_data_to_appdata(app_handle: &tauri::AppHandle) -> Result<(), String> {
    let app_data = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    fs::create_dir_all(&app_data).map_err(|e| e.to_string())?;

    let chars_path = app_data.join("characters.json");

    if !chars_path.exists() {
        log::info!("Characters data: none saved, copying the bundled one");
        fs::write(&chars_path, CHARACTERS).map_err(|e| e.to_string())?;
    } else {
        let bundled_version = semver::Version::parse(
            serde_json::from_str::<serde_json::Value>(CHARACTERS)
                .map_err(|e| e.to_string())?["version"]
                .as_str()
                .ok_or("Missing 'version' in bundled characters.json")?,
        )
        .map_err(|e| e.to_string())?;

        let existing_version = semver::Version::parse(
            serde_json::from_str::<serde_json::Value>(
                &fs::read_to_string(&chars_path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?["version"]
                .as_str()
                .ok_or("Missing 'version' in existing characters.json")?,
        )
        .map_err(|e| e.to_string())?;

        let update = bundled_version > existing_version;
        log::info!(
            "Characters data: bundled {bundled_version}, saved {existing_version}{}",
            if update { ", updating from bundled" } else { "" },
        );

        if update {
            fs::write(&chars_path, CHARACTERS).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}