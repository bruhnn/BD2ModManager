use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use log::info;
use sha2::{Digest, Sha256};

use super::{only_from, renderer::RENDERER_LABEL};

const THUMBNAIL_FOLDER: &str = "mod-thumbnails";

const MAX_THUMBNAIL_SIZE: u32 = 512;
const MAX_KEY_LENGTH: usize = 64 * 1024;
const MAX_PNG_LENGTH: usize = 8 * 1024 * 1024;

// thumbnails no installed mod uses are kept this long, so switching a setting
// back or reinstalling a mod soon after doesn't render them again
const UNUSED_THUMBNAIL_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

// lookups, saves and the cleanup take turns so the cleanup never deletes a file
// that is being saved or handed to a card
static CACHE_LOCK: Mutex<()> = Mutex::new(());

fn check_png(bytes: &[u8]) -> Result<(), String> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("Invalid PNG: {e}"))?;

    let info = reader.info();
    let wrong_size = info.width == 0
        || info.height == 0
        || info.width > MAX_THUMBNAIL_SIZE
        || info.height > MAX_THUMBNAIL_SIZE;
    if wrong_size {
        return Err("Thumbnail has the wrong size".into());
    }

    let size = reader
        .output_buffer_size()
        .ok_or("Thumbnail is too large")?;
    let mut pixels = vec![0; size];

    reader
        .next_frame(&mut pixels)
        .map_err(|e| format!("Invalid PNG: {e}"))?;
    reader.finish().map_err(|e| format!("Invalid PNG: {e}"))?;

    Ok(())
}

fn save_png(dir: &Path, path: &Path, png: String) -> Result<(), String> {
    if png.len() > MAX_PNG_LENGTH {
        return Err("Thumbnail is too large".into());
    }

    let bytes = STANDARD.decode(png).map_err(|e| e.to_string())?;
    check_png(&bytes)?;

    fs::create_dir_all(dir).map_err(|e| e.to_string())?;

    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;

    Ok(())
}

fn thumbnail_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let cache =
        crate::utils::path::get_preview_cache_dir(app).ok_or("Missing preview cache folder")?;
    Ok(cache.join(THUMBNAIL_FOLDER))
}

fn thumbnail_file_name(key: &str) -> String {
    format!("{:x}.png", Sha256::digest(key.as_bytes()))
}

#[tauri::command]
pub async fn find_or_save_thumbnail(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    key: String,
    png: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let caller = if png.is_some() {
        RENDERER_LABEL
    } else {
        "main"
    };
    only_from(&webview, caller)?;

    if key.len() > MAX_KEY_LENGTH {
        return Err("Thumbnail key is too long".into());
    }

    let dir = thumbnail_folder(&app)?;

    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CACHE_LOCK.lock().map_err(|e| e.to_string())?;

        let path = dir.join(thumbnail_file_name(&key));

        if path.is_file() {
            return Ok(Some(path));
        }

        let Some(png) = png else {
            return Ok(None);
        };

        save_png(&dir, &path, png)?;

        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn is_thumbnail_file(name: &str) -> bool {
    let Some(hash) = name.strip_suffix(".png") else {
        return false;
    };

    hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_old(path: &Path) -> bool {
    let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) else {
        return false;
    };

    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age > UNUSED_THUMBNAIL_AGE)
}

// Deletes thumbnails that no installed mod uses anymore. `keys` must be every
// key of the installed mods, so only call this after a complete pass over all mods.
// Old leftovers of interrupted saves are deleted too
#[tauri::command]
pub async fn delete_unused_thumbnails(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    keys: Vec<String>,
) -> Result<usize, String> {
    only_from(&webview, "main")?;

    let dir = thumbnail_folder(&app)?;

    tauri::async_runtime::spawn_blocking(move || {
        let _lock = CACHE_LOCK.lock().map_err(|e| e.to_string())?;

        let used: HashSet<String> = keys.iter().map(|key| thumbnail_file_name(key)).collect();
        let mut deleted = 0;

        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();

            let unused = is_thumbnail_file(&name) && !used.contains(&name);
            let unfinished = name.starts_with(".tmp");

            if !(unused || unfinished) || !path.is_file() || !is_old(&path) {
                continue;
            }

            // a file that is open (Windows) can't be deleted, the next cleanup tries again
            if fs::remove_file(&path).is_ok() {
                deleted += 1;
            }
        }

        if deleted > 0 {
            info!("Deleted {deleted} unused mod thumbnail(s)");
        }

        Ok(deleted)
    })
    .await
    .map_err(|e| e.to_string())?
}
