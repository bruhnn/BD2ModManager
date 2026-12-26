mod downloader;
mod files;

use std::path::PathBuf;

use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::{previewer::asset_download::{fetch_quiet, sources}, utils::path::get_preview_cache_dir};

use downloader::{DownloadResult, Downloader};
use files::{Index, OfflineAssets, OfflineFiles, INDEX_FILE};

const INDEX_LIMIT: usize = 32 * 1024 * 1024;

static DOWNLOADING: Mutex<()> = Mutex::const_new(());

fn cache_dir(app: &AppHandle) -> Result<PathBuf, String> {
    get_preview_cache_dir(app).ok_or_else(|| "Could not resolve the preview cache folder".into())
}

async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_offline_assets(app: AppHandle, refresh: bool, verify: bool) -> Result<OfflineAssets, String> {
    let cache = cache_dir(&app)?;
    let has_index = cache.join(INDEX_FILE).exists();
    let mut index_error = None;

    if !refresh && !has_index {
        return Ok(OfflineAssets::empty(&cache));
    }

    if refresh {
        let is_valid = |data: &[u8]| Index::parse(data).is_ok();

        match fetch_quiet(&sources(""), INDEX_FILE, INDEX_LIMIT, is_valid).await {
            Ok(data) => files::write_file(&cache.join(INDEX_FILE), &data)?,
            Err(error) if has_index => index_error = Some(error),
            Err(error) => return Err(format!("Could not download the offline index: {error}")),
        }
    }

    blocking(move || {
        let files = OfflineFiles::open(&cache)?;

        if verify {
            if let Ok(_guard) = DOWNLOADING.try_lock() {
                files.remove_damaged();
            }
        }

        Ok(OfflineAssets { index_error, ..files.status() })
    })
    .await
}

#[tauri::command]
pub async fn download_offline_assets(app: AppHandle, categories: Vec<String>) -> Result<DownloadResult, String> {
    let Ok(_guard) = DOWNLOADING.try_lock() else {
        return Err("Offline assets are already downloading".into());
    };

    downloader::set_cancelled(false);

    let cache = cache_dir(&app)?;
    let cache_path = cache.clone();
    let (files, groups) = blocking(move || {
        let files = OfflineFiles::open(&cache_path)?;
        let groups = files.to_download(&categories);
        Ok((files, groups))
    })
    .await?;

    let on_progress = |progress| {
        let _ = app.emit("offline-assets-progress", progress);
    };
    let result = Downloader::new(&files, &groups, sources(""), on_progress)?.run(groups).await;

    if !result.cancelled {
        blocking(move || OfflineFiles::open(&cache)?.remove_old()).await?;
    }

    Ok(result)
}

#[tauri::command]
pub fn cancel_offline_download() {
    downloader::set_cancelled(true);
}

#[tauri::command]
pub async fn delete_offline_assets(app: AppHandle, categories: Vec<String>) -> Result<(), String> {
    let Ok(_guard) = DOWNLOADING.try_lock() else {
        return Err("Offline assets are downloading".into());
    };

    let cache = cache_dir(&app)?;

    blocking(move || {
        OfflineFiles::open(&cache)?.remove_categories(&categories);
        Ok(())
    })
    .await
}
