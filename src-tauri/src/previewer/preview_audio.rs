use std::{fs, path::PathBuf, sync::Mutex};

use sha2::{Digest, Sha256};

use crate::{previewer::asset_download::{fetch, sources}, utils::path::get_preview_cache_dir};

static CACHE_LOCK: Mutex<()> = Mutex::new(());
const LIMIT: usize = 20 * 1024 * 1024;

#[derive(serde::Serialize)]
pub struct AudioDownload {
    path: PathBuf,
    failures: Vec<String>,
}

#[tauri::command]
pub async fn get_dating_audio(app: tauri::AppHandle, hash: String) -> Result<AudioDownload, String> {
    get_audio(app, hash, "dating-audio", "audio/dating/").await
}

#[tauri::command]
pub async fn get_cutscene_audio(app: tauri::AppHandle, hash: String) -> Result<AudioDownload, String> {
    get_audio(app, hash, "cutscene-audio", "audio/cutscene/").await
}

async fn get_audio(app: tauri::AppHandle, hash: String, cache: &str, source: &str) -> Result<AudioDownload, String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err("Invalid audio hash".into());
    }

    let directory = get_preview_cache_dir(&app).ok_or("Could not resolve the preview cache folder")?.join(cache);
    let path = directory.join(format!("{hash}.ogg"));
    let verified = |data: &[u8]| hex::encode(Sha256::digest(data)) == hash;

    {
        let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
        if let Ok(data) = fs::read(&path) {
            if verified(&data) {
                return Ok(AudioDownload { path, failures: Vec::new() });
            }
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }

    let (data, failures) = fetch(
        &app,
        &hash,
        &sources(source),
        &format!("{hash}.ogg"),
        LIMIT,
        |data| data.starts_with(b"OggS") && verified(data),
    )
    .await?;

    let _guard = CACHE_LOCK.lock().map_err(|e| e.to_string())?;
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;

    let temporary = path.with_extension("download");
    fs::write(&temporary, &data).map_err(|e| e.to_string())?;
    fs::rename(&temporary, &path).map_err(|e| e.to_string())?;

    Ok(AudioDownload { path, failures })
}
