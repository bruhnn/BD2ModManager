use std::{fs, path::PathBuf};

use sha2::{Digest, Sha256};

use crate::{previewer::asset_download::{fetch, sources}, utils::path::get_preview_cache_dir};

const LIMIT: usize = 64 * 1024 * 1024;

fn cache_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(get_preview_cache_dir(app).ok_or("Could not resolve the preview cache folder")?.join("game-backgrounds"))
}

async fn download(app: &tauri::AppHandle, hash: &str) -> Result<Vec<u8>, String> {
    let mut sources = sources("backgrounds/cutscene/");
    
    if let Ok(url) = std::env::var("BD2_BACKGROUNDS_URL") {
        sources.insert(0, ("Local".into(), url));
    }
    fetch(app, hash, &sources, &format!("{hash}.webp"), LIMIT, |data| {
        hex::encode(Sha256::digest(data)) == hash
    })
    .await
    .map(|(data, _)| data)
}

#[tauri::command]
pub async fn get_game_background(app: tauri::AppHandle, hash: String) -> Result<PathBuf, String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid background hash".into());
    }

    let dir = cache_dir(&app)?;
    let path = dir.join(format!("{hash}.webp"));

    if !path.exists() {
        let data = download(&app, &hash).await?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(&path, &data).map_err(|e| e.to_string())?;
    }

    Ok(path)
}

#[tauri::command]
pub fn has_game_backgrounds(app: tauri::AppHandle, hashes: Vec<String>) -> Result<bool, String> {
    if !hashes.iter().all(|hash| super::asset_download::is_asset_hash(hash)) {
        return Err("Invalid background hash".into());
    }

    let dir = cache_dir(&app)?;
    Ok(hashes.iter().all(|hash| dir.join(format!("{hash}.webp")).exists()))
}

#[tauri::command]
pub fn get_game_background_cache_size(app: tauri::AppHandle) -> Result<u64, String> {
    let Ok(entries) = fs::read_dir(cache_dir(&app)?) else { return Ok(0) };
    Ok(entries.flatten().filter_map(|entry| entry.metadata().ok()).map(|m| m.len()).sum())
}

#[tauri::command]
pub fn clear_game_background_cache(app: tauri::AppHandle) -> Result<(), String> {
    let _ = fs::remove_dir_all(cache_dir(&app)?);
    Ok(())
}
