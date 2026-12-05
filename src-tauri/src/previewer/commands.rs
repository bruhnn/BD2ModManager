use std::{collections::HashMap, fs, io::ErrorKind, path::{Path, PathBuf}};

use base64::{engine::general_purpose::STANDARD, Engine};

use serde::{ser::SerializeStruct, Serialize, Serializer};
use serde_json::{json, Value};
use tauri::{Emitter, Manager, WebviewWindowBuilder};

use crate::{AppState, mods::types::BD2ModError, previewer::types::SpineAssetsData};


#[derive(Default)]
pub struct PreviewQueue(pub std::sync::Mutex<Vec<PathBuf>>);

#[derive(thiserror::Error, Debug)]
pub enum PreviewerError {
    #[error("Could not open the Preview window: {0}")]
    WindowOpenFailed(String),
    #[error("Could not focus the Preview window: {0}")]
    WindowFocusFailed(String),

    #[error("The Preview queue is unavailable")]
    QueueUnavailable,

    #[error("Folder '{0}' was not found")]
    DirectoryNotFound(String),
    #[error("Could not read folder '{path}': {reason}")]
    DirectoryInvalidError { path: PathBuf, reason: String },
    #[error("No skeleton file (.skel or .json) was found")]
    MissingSkeletonOrJson,
    #[error("No atlas file (.atlas) was found")]
    MissingAtlas,
    #[error("File name '{0}' is not valid")]
    InvalidFileName(String),
    #[error("Failed to read file '{path}': {reason}")]
    IOError { path: PathBuf, reason: String },
    #[error("Unexpected error: {0}")]
    UnknownError(String),
}

impl PreviewerError {
    fn kind(&self) -> &'static str {
        match self {
            Self::WindowOpenFailed(_) => "WindowOpenFailed",
            Self::WindowFocusFailed(_) => "WindowFocusFailed",
            Self::QueueUnavailable => "QueueUnavailable",
            Self::DirectoryNotFound(_) => "DirectoryNotFound",
            Self::DirectoryInvalidError { .. } => "DirectoryInvalidError",
            Self::MissingSkeletonOrJson => "MissingSkeletonOrJson",
            Self::MissingAtlas => "MissingAtlas",
            Self::InvalidFileName(_) => "InvalidFileName",
            Self::IOError { .. } => "IOError",
            Self::UnknownError(_) => "UnknownError",
        }
    }
}

impl Serialize for PreviewerError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("PreviewerError", 2)?;
        s.serialize_field("type", self.kind())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

#[tauri::command]
pub fn get_preview_path() -> String {
    crate::previewer::loader::get_preview_path()
}

#[tauri::command]
pub async fn open_previewer_window(app: tauri::AppHandle) -> Result<(), PreviewerError> {
    if let Some(webview) = app.get_webview_window("BD2ModPreview") {
        return webview.set_focus().map_err(|error| PreviewerError::WindowFocusFailed(error.to_string()));
    }

    let url = tauri::WebviewUrl::App(crate::previewer::loader::get_preview_path().into());

    log::debug!("Opening Previewer window with URL: {:?}", url);

    WebviewWindowBuilder::new(&app, "BD2ModPreview", url).build()
    .map_err(|error| PreviewerError::WindowOpenFailed(error.to_string()))?;


    Ok(())
}

#[tauri::command]
pub async fn dock_preview_window(app_handle: tauri::AppHandle, paths: Vec<PathBuf>) -> Result<(), PreviewerError> {
    app_handle
        .state::<PreviewQueue>()
        .0
        .lock()
        .map_err(|_| PreviewerError::QueueUnavailable)?
        .extend(paths);

    if let Some(window) = app_handle.get_webview_window("BD2ModPreview") {
        window
            .close()
            .map_err(|error| PreviewerError::UnknownError(format!("Failed to close the Preview window: {error}")))?;
    }

    app_handle
        .emit_to("main", "preview:show", ())
        .map_err(|error| PreviewerError::UnknownError(error.to_string()))?;

    app_handle
        .emit("preview:mods-queued", ())
        .map_err(|error| PreviewerError::UnknownError(error.to_string()))
}

#[tauri::command]
pub async fn get_preview_mods(app_handle: tauri::AppHandle) -> Result<Vec<PathBuf>, PreviewerError> {
    let state = app_handle.state::<PreviewQueue>();
    let mut queue = state.0.lock().map_err(|_| PreviewerError::QueueUnavailable)?;
    let paths = std::mem::take(&mut *queue);
    log::info!("Sending {} mods to previewer", paths.len());
    Ok(paths)
}

pub fn set_mod_enabled(app: &tauri::AppHandle, name: &str, enabled: bool) -> Result<Value, String> {
    let state = app.state::<AppState>();
    // set when the game folder is the staging folder: toggling moves the mod between mods/ and mods_disabled/
    let game_folder = crate::utils::path::get_game_folder_base(&state.config.lock().unwrap());
    let mut manager = state
        .mod_manager
        .try_lock()
        .map_err(|_| "ModManager is busy")?;
    let entry = manager.get_mod_by_name(name).ok_or("Mod was not found")?;
    if entry.errors.iter().any(|error| *error != BD2ModError::SpineVersion41) {
        return Err("This mod has errors and cannot be changed".into());
    }
    let result = if enabled {
        manager.enable_mods(vec![name.to_string()], game_folder.as_deref())
    } else {
        manager.disable_mods(vec![name.to_string()], game_folder.as_deref())
    };
    let changed = result.map_err(|e| e.to_string())?;
    let mods = manager.get_mods();
    drop(manager);
    app.emit_to("main", "preview-mods-changed", changed)
        .map_err(|e| e.to_string())?;
    Ok(json!({ "mods": mods }))
}

#[tauri::command]
pub fn get_preview_mod_state(app_handle: tauri::AppHandle) -> Result<Value, String> {
    let state = app_handle.state::<AppState>();
    let mods = state.mod_manager.lock().map_err(|e| e.to_string())?.get_mods();
    Ok(json!({ "mods": mods }))
}

#[tauri::command]
pub async fn set_preview_mod_enabled(app_handle: tauri::AppHandle, mod_name: String, enabled: bool) -> Result<Value, String> {
    set_mod_enabled(&app_handle, &mod_name, enabled)
}

#[tauri::command]
pub async fn get_mod_backgrounds(folder_path: PathBuf) -> Result<Vec<(String, String)>, PreviewerError> {
    let textures = folder_path.join("textures");
    let entries = match fs::read_dir(&textures) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(PreviewerError::DirectoryInvalidError { path: textures, reason: error.to_string() }),
    };

    let mut images = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            images.push(file_to_data_uri(&path)?);
        }
    }
    images.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(images)
}

#[tauri::command]
pub async fn get_spine_assets(app_handle: tauri::AppHandle, folder_path: PathBuf) -> Result<SpineAssetsData, PreviewerError> {
    let path = folder_path.clone();
    
    let assets = tauri::async_runtime::spawn_blocking(move || read_spine_assets(&path))
    .await
    .map_err(|error| PreviewerError::UnknownError(error.to_string()))??;

    app_handle.asset_protocol_scope().allow_directory(&folder_path, false).map_err(|err| PreviewerError::UnknownError(err.to_string()))?;

    Ok(assets)
}

pub fn read_spine_assets(mod_dir: &Path) -> Result<SpineAssetsData, PreviewerError> {
    let directory_error = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => PreviewerError::DirectoryNotFound(mod_dir.display().to_string()),
        _ => PreviewerError::DirectoryInvalidError {
            path: mod_dir.to_path_buf(),
            reason: error.to_string(),
        },
    };

    let mut raw_paths = HashMap::new();
    let mut skeleton_filename = None;
    let mut atlas_filename = None;

    for entry in fs::read_dir(mod_dir).map_err(directory_error)? {
        let path = entry.map_err(directory_error)?.path();
        if !path.is_file() {
            continue;
        }

        let extension = path.extension().and_then(|extension| extension.to_str());
        if !matches!(extension, Some("json" | "skel" | "atlas" | "png")) {
            continue;
        }

        // let (file_name, data_uri) = file_to_data_uri(&path)?;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| PreviewerError::InvalidFileName(path.display().to_string()))?
            .to_string();

        let full_path = path.to_str().ok_or_else(|| PreviewerError::InvalidFileName(path.display().to_string()))?.to_string();

        match extension {
            Some("json" | "skel") => skeleton_filename = Some(file_name.clone()),
            Some("atlas") => atlas_filename = Some(file_name.clone()),
            _ => {}
        }
        raw_paths.insert(file_name, full_path);
    }

    Ok(SpineAssetsData {
        skeleton_filename: skeleton_filename.ok_or(PreviewerError::MissingSkeletonOrJson)?,
        atlas_filename: atlas_filename.ok_or(PreviewerError::MissingAtlas)?,
        raw_paths,
    })
}

pub fn file_to_data_uri(file_path: &Path) -> Result<(String, String), PreviewerError> {
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| PreviewerError::InvalidFileName(file_path.display().to_string()))?
        .to_string();

    let bytes = fs::read(file_path).map_err(|error| PreviewerError::IOError {
        path: file_path.to_path_buf(),
        reason: error.to_string(),
    })?;

    let extension = file_path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mime_type = match extension.as_str() {
        "json" => "application/json",
        "atlas" => "text/plain",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    };

    let data_uri = format!("data:{};base64,{}", mime_type, STANDARD.encode(&bytes));
    Ok((file_name, data_uri))
}
