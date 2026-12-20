use std::{collections::HashMap, path::PathBuf};

use crate::{
    errors::AppError, manager::RestoreModsResult, mods::{BD2Mod, delete::ModDeleteError, install::{ExistingModAction, InstallResult}, preview::{PreviewError, is_texture_mod, preview_image}, spine::{ConvertProgress, ConvertResult, OldSpineMod, convert_mods as convert_old_spine_mods_in_staging, default_backup_dir, extract_converter, find_old_spine_mods, is_valid_backup_dir}, sync::{SyncMethod, SyncResult}, types::BD2ModError}, previewer::{self, commands::open_previewer_window}, utils::path::{get_game_dir, get_game_folder_base, get_staging_dir, get_tools_dir},
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, ipc::Channel};

use crate::AppState;
use log::{error};

#[tauri::command]
pub async fn discover_mods(
    _app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    clear_new_tags: Option<bool>,
) -> Result<Vec<BD2Mod>, AppError> {
    let config = state.config.lock().unwrap().clone();
    let mod_manager = state.mod_manager.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager.lock().unwrap();

        mod_manager.discover_mods(
            &get_staging_dir(&config),
            &get_game_dir(&config),
            config.search_mods_recursively,
            get_game_folder_base(&config).as_deref(),
            clear_new_tags.unwrap_or(false),
        )
        .map_err(|error| {
            error!("Failed to discover staging mods: {}", error);
            AppError::Unknown(error.to_string())
        })
    })
    .await;

    result.map_err(|error| {
        error!("Discover mods task panicked: {:?}", error);
        state.mod_manager.clear_poison();
        AppError::Unknown(format!("{:?}", error))
    })?
}

#[tauri::command]
pub fn get_mods(state: tauri::State<AppState>) -> Vec<BD2Mod> {
    let mod_manager = state.mod_manager.lock().unwrap();
    mod_manager.get_mods()
}

#[tauri::command]
pub fn enable_mods(
    state: tauri::State<AppState>,
    mod_names: Vec<String>,
) -> Result<Vec<BD2Mod>, AppError> {
    // returns the updated mods
    let game_folder = get_game_folder_base(&state.config.lock().unwrap());
    let mut mod_manager = state.mod_manager.lock().unwrap();
    mod_manager.enable_mods(mod_names, game_folder.as_deref())
}

#[tauri::command]
pub fn disable_mods(
    state: tauri::State<AppState>,
    mod_names: Vec<String>,
) -> Result<Vec<BD2Mod>, AppError> {
    let game_folder = get_game_folder_base(&state.config.lock().unwrap());
    let mut mod_manager = state.mod_manager.lock().unwrap();
    mod_manager.disable_mods(mod_names, game_folder.as_deref())
}

#[tauri::command]
pub fn restore_enabled_mods_from_game(state: tauri::State<AppState>) -> Result<RestoreModsResult, AppError> {
    let config = state.config.lock().unwrap().clone();
    if config.use_game_folder_as_staging {
        return Err(AppError::SyncDisabledInGameFolder);
    }
    let Some(game_dir) = get_game_dir(&config) else {
        return Err(AppError::GameDirectoryNotSet);
    };

    let mut mod_manager = state.mod_manager.lock().unwrap();
    mod_manager
        .discover_mods(
            &get_staging_dir(&config),
            &Some(game_dir.clone()),
            config.search_mods_recursively,
            None,
            false,
        )
        .map_err(|error| {
            error!("Failed to discover staging mods: {}", error);
            AppError::Unknown(error.to_string())
        })?;
    mod_manager.restore_enabled_mods_from_game(&game_dir)
}

#[tauri::command]
pub async fn preview_mods(
    app_handle: AppHandle,
    state: tauri::State<'_, AppState>,
    mod_names: Vec<String>,
) -> Result<(), AppError> {
    let mods = {
        let mod_manager = state.mod_manager.lock().map_err(|error| PreviewError::PreviewFailed { reason: error.to_string() })?;

        mod_names.iter().map(|mod_name| {
            mod_manager.get_mod_by_name(mod_name).ok_or_else(|| PreviewError::ModNotFound {
                mod_name: mod_name.clone(),
            })
        }).collect::<Result<Vec<_>, _>>()?
    };

    let mut paths = Vec::new();
    for _mod in &mods {
        // check if the mod has errors, like it is a zip file that is not extracted, or a folder that is missing required files, but for example it is only missing modfile there is no problem
        if _mod.errors.iter().any(|e| {
            !matches!(
                e,
                BD2ModError::MissingModfile|BD2ModError::Unmanaged|BD2ModError::UnmanagedButInStaging|BD2ModError::SpineVersion41
            )
        }) {
            return Err(PreviewError::ModHasErrors {
                mod_name: _mod.name.clone(),
            })?;
        }

        if !_mod.path.exists() {
            return Err(PreviewError::ModNotFound {
                mod_name: _mod.name.clone(),
            })?;
        }

        if mods.len() == 1 && is_texture_mod(&_mod.path) {
            return Ok(preview_image(app_handle, &_mod.path)?);
        }

        paths.push(_mod.path.clone());
    }

    if paths.is_empty() {
        return Ok(());
    }

    let preview_queue = app_handle.state::<previewer::commands::PreviewQueue>();
    preview_queue.0.lock().map_err(|error| PreviewError::PreviewFailed { reason: error.to_string() })?.extend(paths);

    if app_handle.get_webview_window("BD2ModPreview").is_some() {
        open_previewer_window(app_handle.clone()).await.map_err(|error| AppError::Unknown(error.to_string()))?;
    } else {
        app_handle
            .emit_to("main", "preview:show", ())
            .map_err(|error| AppError::Unknown(error.to_string()))?;
    }

    app_handle
        .emit("preview:mods-queued", ())
        .map_err(|error| AppError::Unknown(error.to_string()))?;

    Ok(())
}

#[tauri::command]
pub async fn install_mod(
    state: tauri::State<'_, AppState>,
    path: String,
    action: Option<ExistingModAction>,
    backup: bool,
) -> Result<InstallResult, AppError> {
    let config = state.config.lock().unwrap().clone();
    let staging_dir = get_staging_dir(&config);
    let game_folder = get_game_folder_base(&config);
    let mod_manager = state.mod_manager.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager.lock().unwrap();
        mod_manager
            .install_mod(PathBuf::from(path), &staging_dir, game_folder.as_deref(), action, backup)
            .map_err(AppError::from)
    })
    .await;

    match result {
        Ok(result) => result,
        Err(error) => {
            error!("Install mod task panicked: {:?}", error);
            state.mod_manager.clear_poison();
            Err(AppError::Unknown(format!("{:?}", error)))
        }
    }
}

#[tauri::command]
pub fn restore_mod_backup(
    state: tauri::State<AppState>,
    mod_name: String,
    backup_path: String,
) -> Result<BD2Mod, AppError> {
    let config = state.config.lock().unwrap();
    let staging_dir = get_staging_dir(&config);
    let game_folder = get_game_folder_base(&config);
    let mut mod_manager = state.mod_manager.lock().unwrap();
    Ok(mod_manager.restore_mod_backup(&mod_name, &PathBuf::from(backup_path), &staging_dir, game_folder.as_deref())?)
}

// Sync and unsync uses global events
// sync-start
// sync-progress
// sync-end
#[tauri::command]
pub async fn sync_mods(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    remove_unmanaged_mods: Option<bool>
) -> Result<SyncResult, AppError> {
    let app_handle = app_handle.clone();
    let config_handle = state.config.clone();
    let mod_manager_handle = state.mod_manager.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        let config = config_handle.lock().unwrap().clone();
        // nothing to sync when mods are managed directly in the game folder
        if config.use_game_folder_as_staging {
            return Err(AppError::SyncDisabledInGameFolder);
        }
        let mut mod_manager = mod_manager_handle.lock().unwrap();

        let sync_method = match config.sync_method.as_str() {
            "copy" => SyncMethod::Copy,
            // "hardlink" => SyncMethod::Hardlink,
            "symlink" => SyncMethod::Symlink,
            other => return Err(AppError::SyncMethodInvalid {
                method: other.to_string(),
            }),
        };

        let game_dir = match &config.game_directory {
            Some(dir) => dir.clone(),
            None => return Err(AppError::GameDirectoryNotSet),
        };

        mod_manager
            .sync_mods(&app_handle, &PathBuf::from(game_dir), &get_staging_dir(&config), sync_method, remove_unmanaged_mods.unwrap_or(false))
            .map_err(AppError::from)
    })
    .await;

    match result {
        Ok(r) => r,
        Err(e) => {
            error!("Sync task panicked: {:?}", e);
            state.mod_manager.clear_poison();
            Err(AppError::Unknown(format!("{:?}", e)))
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldSpineModsInfo {
    mods: Vec<OldSpineMod>,
    default_backup_directory: String,
}

#[tauri::command]
pub async fn get_old_spine_mods(
    state: tauri::State<'_, AppState>,
) -> Result<OldSpineModsInfo, AppError> {
    let config = state.config.lock().unwrap().clone();
    let mod_manager = state.mod_manager.clone();
    let default_backup_directory = default_backup_dir(&get_staging_dir(&config)).to_string_lossy().to_string();

    let mods = tauri::async_runtime::spawn_blocking(move || {
        let mods = mod_manager.lock().unwrap().get_mods();
        find_old_spine_mods(&mods)
    })
    .await
    .map_err(|error| {
        error!("Old Spine mods task panicked: {:?}", error);
        state.mod_manager.clear_poison();
        AppError::Unknown(format!("{:?}", error))
    })?;

    Ok(OldSpineModsInfo { mods, default_backup_directory })
}

#[tauri::command]
pub async fn convert_old_spine_mods(
    app_handle: AppHandle,
    state: tauri::State<'_, AppState>,
    mod_names: Vec<String>,
    backup_directory: Option<String>,
    on_progress: Channel<ConvertProgress>,
) -> Result<ConvertResult, AppError> {
    let config = state.config.lock().unwrap().clone();
    let mod_manager = state.mod_manager.clone();
    let staging_dir = get_staging_dir(&config);
    let game_dir = get_game_dir(&config);
    let tools_dir = get_tools_dir(&app_handle)
        .ok_or_else(|| AppError::Unknown("The app data folder was not found".into()))?;

    let result = tauri::async_runtime::spawn_blocking(move || {
        let converter = extract_converter(&tools_dir).map_err(|error| {
            error!("Failed to extract the Spine converter to {}: {}", tools_dir.display(), error);
            AppError::Unknown(format!("Failed to extract the Spine converter: {}", error))
        })?;

        let backup_dir = backup_directory.map(PathBuf::from);
        if let (Some(backup_dir), Some(game_dir)) = (&backup_dir, &game_dir) {
            let valid = is_valid_backup_dir(backup_dir, &staging_dir, game_dir)
                .map_err(|error| AppError::Sync(error.into()))?;
            if !valid {
                return Err(AppError::BackupDirectoryInvalid {
                    path: backup_dir.to_string_lossy().to_string(),
                });
            }
        }

        // hold the lock so a sync can't copy the files while they are being replaced
        let mod_manager = mod_manager.lock().unwrap();
        Ok(convert_old_spine_mods_in_staging(&converter, &mod_manager.get_mods(), &mod_names, backup_dir.as_deref(), &|progress| {
            let _ = on_progress.send(progress);
        }))
    })
    .await;

    match result {
        Ok(r) => r,
        Err(e) => {
            error!("Convert old Spine mods task panicked: {:?}", e);
            state.mod_manager.clear_poison();
            Err(AppError::Unknown(format!("{:?}", e)))
        }
    }
}

#[tauri::command]
pub async fn unsync_mods(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    remove_unmanaged_mods: Option<bool>
) -> Result<SyncResult, AppError> {
    let app_handle_clone = app_handle.clone();
    let mod_manager_handle = state.mod_manager.clone();
    let config_handle = state.config.clone();

    let (game_dir, staging_dir) = {
        let config = config_handle.lock().unwrap();
        match &config.game_directory {
            Some(dir) => (dir.clone(), get_staging_dir(&config)),
            None => return Err(AppError::GameDirectoryNotSet),
        }
    };

    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager_handle.lock().unwrap();
        mod_manager
            .unsync_mods(&app_handle_clone, &PathBuf::from(game_dir), &staging_dir, remove_unmanaged_mods.unwrap_or(false))
            .map_err(AppError::from)
    })
    .await;

    match result {
        Ok(r) => r,
        Err(e) => {
            error!("Unsync task panicked: {:?}", e);
            state.mod_manager.clear_poison();
            Err(AppError::Unknown(format!("{:?}", e)))
        }
    }
}


// true if sync already copied mods to the game folder (listed in the sync manifest)
#[tauri::command]
pub fn has_synced_mods(state: tauri::State<'_, AppState>) -> Result<bool, AppError> {
    let config = state.config.lock().unwrap().clone();
    let Some(game_dir) = get_game_dir(&config) else {
        return Ok(false);
    };
    let manifest = crate::mods::sync::load_manifest(&game_dir.join(".bd2mm.json"))?;
    Ok(manifest.is_some_and(|m| !m.synced_mods.is_empty()))
}

#[tauri::command]
pub fn is_sync_needed(
    _app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, AppError> {
    let config = state.config.lock().unwrap().clone();
    if config.use_game_folder_as_staging {
        return Ok(false);
    }
    let mod_manager = state.mod_manager.lock().unwrap();
    let Some(game_dir) = config.game_directory.clone() else {
        return Ok(false);
    };
    let game_dir = PathBuf::from(game_dir);
    let staging_dir = get_staging_dir(&config);
    let sync_method = match config.sync_method.as_str() {
        "copy" => SyncMethod::Copy,
        "symlink" => SyncMethod::Symlink,
        other => return Err(AppError::SyncMethodInvalid {
            method: other.to_string(),
        }),
    };

    Ok(mod_manager.is_sync_needed(&game_dir, &staging_dir, sync_method))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteModsProgress {
    pub current: usize,
    pub total: usize,
    pub mod_name: String,
}

#[derive(Serialize)]
pub struct DeleteModsResult {
    pub mods: Vec<BD2Mod>,
    pub deleted: Vec<String>,
    pub failed: HashMap<String, ModDeleteError>,
}

#[tauri::command]
pub async fn delete_mods(
    state: tauri::State<'_, AppState>,
    mod_names: Vec<String>,
    on_progress: Channel<DeleteModsProgress>
) -> Result<DeleteModsResult, AppError> {
    let mod_manager_handle = state.mod_manager.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager_handle.lock().unwrap();

        let total = mod_names.len();
        let mut deleted = Vec::new();
        let mut failed = HashMap::new();

        for (index, mod_name) in mod_names.iter().enumerate() {
            let _ = on_progress.send(DeleteModsProgress {
                current: index + 1,
                total,
                mod_name: mod_name.clone(),
            });

            match mod_manager.delete_mod(mod_name.clone()) {
                Ok(()) => {
                    deleted.push(mod_name.clone());
                }
                Err(error) => {
                    failed.insert(mod_name.clone(), error);
                }
            }
        }

        let all_mods: Vec<BD2Mod> = mod_manager.get_mods();

        DeleteModsResult {
            mods: all_mods, deleted, failed
        }
    })
    .await;

    result.map_err(|e| {
        error!("Delete mods task panicked: {:?}", e);
        state.mod_manager.clear_poison();
        AppError::Unknown(format!("{:?}", e))
    })
}

#[tauri::command]
pub async fn rename_mod(
    state: tauri::State<'_, AppState>,
    mod_name: String,
    new_name: String,
) -> Result<BD2Mod, AppError> {
    // [TODO] improve renaming
    let mod_manager_handle = state.mod_manager.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager_handle.lock().unwrap();
        mod_manager.rename_mod(mod_name, new_name)
    })
    .await;

    result
        .map_err(|e| {
            error!("Rename mod task panicked: {:?}", e);
            state.mod_manager.clear_poison();
            AppError::Unknown(format!("{:?}", e))
        })?
        .map_err(AppError::from)
}







/// [INFO] Metadata commnds

#[tauri::command]
pub async fn set_mod_author(
    state: tauri::State<'_, AppState>,
    mod_names: Vec<String>,
    author: Option<String>,
) -> Result<Vec<BD2Mod>, AppError> {
    let mod_manager_handle = state.mod_manager.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut mod_manager = mod_manager_handle.lock().unwrap();
        mod_manager.set_mod_author(mod_names, author)
    })
    .await;

    result
        .map_err(|error| {
            error!("Set mod author task panicked: {:?}", error);
            state.mod_manager.clear_poison();
            AppError::Unknown(format!("{:?}", error))
        })?
        .map_err(AppError::Metadata)
}
