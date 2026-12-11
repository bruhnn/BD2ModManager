use std::{
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
};

use serde::Serialize;
use serde_json::Map;
use tauri::Manager;
use zip::{result::ZipError, ZipArchive};

use crate::{
    game::locate::GAME_EXE,
    utils::{files::cleanup_empty_dirs, misc::get_dll_version},
};

use log::error;

pub static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static MANIFEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const BEPINEX_DLL: &str = "BepInEx/core/BepInEx.dll";
const BDX_DLL: &str = "BepInEx/plugins/BrownDustX/lynesth.bd2.browndustx.dll";
const CONFIGMANAGER_DLL: &str = "BepInEx/plugins/ConfigurationManager/ConfigurationManager.dll";

const BEPINEX_COMMON_FILES: [&str; 2] = [BEPINEX_DLL, "winhttp.dll"];

const BDX_COMMON_FILES: [&str; 2] = [BDX_DLL, "BepInEx/plugins/BrownDustX/K4os.Compression.LZ4.dll"];

const CONFIGMANAGER_COMMON_FILES: [&str; 1] = [CONFIGMANAGER_DLL];

const BACKUP_SUFFIX: &str = ".bd2mm-backup";
const OLD_SUFFIX: &str = ".bd2mm-old";

fn manifest_path(app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    app_handle
        .path()
        .app_data_dir()
        .map(|d| d.join("installer_manifest.json"))
        .map_err(|_| "Failed to get app data directory".to_string())
}

fn manifest_key(game_path: &Path) -> String {
    let key = game_path.to_string_lossy().to_string();
    if cfg!(windows) {
        key.to_lowercase()
    } else {
        key
    }
}

fn load_manifest(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
) -> Result<Map<String, serde_json::Value>, String> {
    let path = manifest_path(app_handle)?;

    if !path.exists() {
        return Ok(Map::new());
    }

    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read manifest: {}", e))?;

    let mut manifest: Map<String, serde_json::Value> = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse manifest: {}", e))?;
    let game = manifest.get_mut(&manifest_key(game_path)).and_then(|v| v.as_object_mut());
    if let Some(game) = game.filter(|game| game.contains_key("BepInEx")) {
        split_bundled_configmanager(game, game_path)?;
    } else if let Some(version) = manifest.get("BepInEx").and_then(|entry| entry["version"].as_str()) {
        if get_dll_version(&game_path.join(BEPINEX_DLL)).as_deref() == Some(version) {
            split_bundled_configmanager(&mut manifest, game_path)?;
        }
    }
    Ok(manifest)
}

fn save_manifest(
    app_handle: &tauri::AppHandle,
    manifest: &Map<String, serde_json::Value>,
) -> Result<(), String> {
    let path = manifest_path(app_handle)?;
    let temp_path = path.with_extension("json.tmp");

    fs::write(&temp_path, serde_json::to_string_pretty(manifest).unwrap())
        .map_err(|e| format!("Failed to write manifest: {}", e))?;

    fs::rename(&temp_path, &path).map_err(|e| format!("Failed to write manifest: {}", e))
}

fn read_entry(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
) -> Result<Map<String, serde_json::Value>, String> {
    let manifest = load_manifest(app_handle, game_path)?;

    let entry = manifest
        .get(&manifest_key(game_path))
        .and_then(|game| game.get(name))
        .or_else(|| manifest.get(name));

    Ok(entry
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default())
}

pub fn read_manifest(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
) -> Map<String, serde_json::Value> {
    match read_entry(app_handle, game_path, name) {
        Ok(entry) => entry,
        Err(error) => {
            error!("{}", error);
            Map::new()
        }
    }
}

fn manifest_list(entry: &Map<String, serde_json::Value>, key: &str) -> Vec<String> {
    entry
        .get(key)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|path| path.replace('\\', "/")))
                .collect()
        })
        .unwrap_or_default()
}

fn is_configmanager_file(file: &str) -> bool {
    let directory = CONFIGMANAGER_DLL.rsplit_once('/').unwrap().0;
    if cfg!(windows) {
        Path::new(&file.to_ascii_lowercase()).starts_with(directory.to_ascii_lowercase())
    } else {
        Path::new(file).starts_with(directory)
    }
}

fn split_bundled_configmanager(
    game: &mut Map<String, serde_json::Value>,
    game_path: &Path,
) -> Result<(), String> {
    let Some(loader) = game.get_mut("BepInEx").and_then(|entry| entry.as_object_mut()) else {
        return Ok(());
    };
    let files = manifest_list(loader, "files");
    if !contains_path(&files, CONFIGMANAGER_DLL) {
        return Ok(());
    }

    let (plugin_files, loader_files): (Vec<_>, Vec<_>) = files.into_iter().partition(|file| is_configmanager_file(file));
    let (plugin_backups, loader_backups): (Vec<_>, Vec<_>) = manifest_list(loader, "backups")
        .into_iter().partition(|file| is_configmanager_file(file));
    loader.insert("files".into(), serde_json::json!(loader_files));
    loader.insert("backups".into(), serde_json::json!(loader_backups));

    let plugin = game.entry("ConfigurationManager").or_insert_with(|| serde_json::json!({
        "version": get_dll_version(&game_path.join(CONFIGMANAGER_DLL)).unwrap_or_else(|| "unknown".into())
    }));
    let plugin = plugin.as_object_mut().ok_or("Invalid Configuration Manager manifest")?;
    for (key, extra) in [("files", plugin_files), ("backups", plugin_backups)] {
        let mut paths = manifest_list(plugin, key);
        for file in extra {
            if !contains_path(&paths, &file) {
                paths.push(file);
            }
        }
        plugin.insert(key.into(), serde_json::json!(paths));
    }
    Ok(())
}

fn write_manifest(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
    version: &str,
    files: Vec<String>,
    backups: Vec<String>,
) -> Result<(), String> {
    let _lock = MANIFEST_LOCK.lock().unwrap();
    let mut manifest = load_manifest(app_handle, game_path)?;

    manifest.remove(name);

    let game = manifest
        .entry(manifest_key(game_path))
        .or_insert_with(|| serde_json::json!({}));

    let Some(game) = game.as_object_mut() else {
        return Err("Invalid manifest".to_string());
    };

    game.insert(
        name.to_string(),
        serde_json::json!({ "version": version, "files": files, "backups": backups }),
    );

    if name == "BepInEx" {
        split_bundled_configmanager(game, game_path)?;
    }
    save_manifest(app_handle, &manifest)
}

fn clear_manifest(app_handle: &tauri::AppHandle, game_path: &Path, name: &str) -> Result<(), String> {
    let _lock = MANIFEST_LOCK.lock().unwrap();
    let mut manifest = load_manifest(app_handle, game_path)?;

    manifest.remove(name);

    if let Some(game) = manifest
        .get_mut(&manifest_key(game_path))
        .and_then(|game| game.as_object_mut())
    {
        game.remove(name);
    }

    save_manifest(app_handle, &manifest)
}

pub fn migrate_old_manifest(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    old_path: PathBuf,
    name: &str,
) -> Result<(), String> {
    if !old_path.exists() {
        return Ok(());
    }

    let manifest = load_manifest(app_handle, game_path)?;
    let has_entry = manifest
        .get(&manifest_key(game_path))
        .and_then(|game| game.get(name))
        .is_some();

    if has_entry {
        fs::remove_file(&old_path).ok();
        return Ok(());
    }

    let content =
        fs::read_to_string(&old_path).map_err(|e| format!("Failed to read old manifest: {}", e))?;
    let json: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse old manifest: {}", e))?;

    let files: Vec<String> = json
        .get("installed_files")
        .and_then(|v| v.as_array())
        .unwrap_or(&vec![])
        .iter()
        .filter_map(|v| v.as_str().map(|path| path.replace('\\', "/")))
        .collect();

    let version = json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    write_manifest(app_handle, game_path, name, version, files, vec![])?;
    fs::remove_file(&old_path).ok();

    Ok(())
}

pub fn is_bepinex_archive<R: Read + Seek>(archive: &mut ZipArchive<R>) -> bool {
    BEPINEX_COMMON_FILES
        .iter()
        .all(|f| archive.by_name(f).is_ok())
}

pub fn is_bdx_archive<R: Read + Seek>(archive: &mut ZipArchive<R>) -> bool {
    BDX_COMMON_FILES.iter().all(|f| archive.by_name(f).is_ok())
}

pub fn is_configmanager_archive<R: Read + Seek>(archive: &mut ZipArchive<R>) -> bool {
    CONFIGMANAGER_COMMON_FILES
        .iter()
        .all(|f| archive.by_name(f).is_ok())
}

#[cfg(windows)]
pub fn is_game_running(game_path: &Path) -> bool {
    let exe = game_path.join(GAME_EXE);
    matches!(
        fs::OpenOptions::new().write(true).open(&exe),
        Err(e) if e.raw_os_error() == Some(32)
    )
}

#[cfg(target_os = "linux")]
pub fn is_game_running(game_path: &Path) -> bool {
    use std::{ffi::OsStr, os::unix::{ffi::OsStrExt, fs::MetadataExt}};

    let Ok(exe) = fs::metadata(game_path.join(GAME_EXE)) else {
        return false;
    };
    let inode = exe.ino().to_string();
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };

    processes.flatten().any(|process| {
        let process = process.path();
        let Ok(cmdline) = fs::read(process.join("cmdline")) else {
            return false;
        };
        let program = cmdline.split(|&byte| byte == 0).next().unwrap_or_default();
        let basename = program.rsplit(|&byte| matches!(byte, b'/' | b'\\')).next();
        if !basename.is_some_and(|name| name.eq_ignore_ascii_case(GAME_EXE.as_bytes())) {
            return false;
        }

        let Ok(maps) = fs::read(process.join("maps")) else {
            return false;
        };
        let root = process.join("root");
        maps.split(|&byte| byte == b'\n').any(|mapping| {
            // btrfs can report different device IDs in maps and stat()
            let mut fields = mapping.splitn(6, |&byte| byte == b' ').skip(4);
            if fields.next() != Some(inode.as_bytes()) {
                return false;
            }
            let Some(path) = fields.next().and_then(|path| path.trim_ascii_start().strip_prefix(b"/")) else {
                return false;
            };
            fs::metadata(root.join(OsStr::from_bytes(path)))
                .is_ok_and(|mapped| mapped.dev() == exe.dev() && mapped.ino() == exe.ino())
        })
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn is_game_running(_game_path: &Path) -> bool {
    false
}

fn extract_zip<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    dest_path: &Path,
) -> Result<Vec<String>, ZipError> {
    let mut extracted_files: Vec<String> = Vec::new();

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;

        let Some(path) = file.enclosed_name() else {
            continue;
        };

        let relative = path.to_string_lossy().replace('\\', "/");
        let path = Path::new(&relative);
        if !path.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
            return Err(ZipError::Io(std::io::Error::other("Invalid path in archive")));
        }
        let relative = path.components().collect::<PathBuf>().to_string_lossy().replace('\\', "/");
        let outpath = dest_path.join(&relative);
        extracted_files.push(relative);

        if file.is_dir() {
            fs::create_dir_all(&outpath).map_err(ZipError::Io)?;
        } else {
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent).map_err(ZipError::Io)?;
            }
            let mut outfile = fs::File::create(&outpath).map_err(ZipError::Io)?;
            std::io::copy(&mut file, &mut outfile).map_err(ZipError::Io)?;
        }
    }

    Ok(extracted_files)
}

fn with_suffix(game_path: &Path, file: &str, suffix: &str) -> PathBuf {
    game_path.join(format!("{file}{suffix}"))
}

fn is_inside(game_path: &Path, path: &Path) -> bool {
    let Ok(root) = game_path.canonicalize() else {
        return false;
    };

    let mut current = path;
    while !current.exists() {
        match current.parent() {
            Some(parent) => current = parent,
            None => return false,
        }
    }

    current
        .canonicalize()
        .is_ok_and(|current| current.starts_with(&root))
}

fn contains_path(list: &[String], file: &str) -> bool {
    list.iter().any(|item| if cfg!(windows) { item.eq_ignore_ascii_case(file) } else { item == file })
}

fn is_user_file(name: &str, file: &str) -> bool {
    let lower = file.trim_end_matches('/').to_ascii_lowercase();
    if let Some(relative) = lower.strip_prefix("bepinex/plugins/browndustx/") {
        let folder = relative.split('/').next().unwrap_or_default();
        if folder == "mods" || folder == crate::manager::DISABLED_FOLDER {
            return true;
        }
    }
    lower == "bepinex/config" || lower.starts_with("bepinex/config/")
        || ((name != "BepInEx" || is_configmanager_file(file)) && (lower.ends_with(".cfg") || lower.ends_with(".ini")))
}

fn install_files<R: Read + Seek>(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
    marker: &str,
    archive: &mut ZipArchive<R>,
) -> Result<(), String> {
    if is_game_running(game_path) {
        return Err("The game is running".to_string());
    }

    let entry = read_entry(app_handle, game_path, name)?;
    let old_files = manifest_list(&entry, "files");
    let mut backups = manifest_list(&entry, "backups");
    let installed_by_hand = game_path.join(marker).exists() && old_files.is_empty();

    let staging = tempfile::Builder::new()
        .prefix(".bd2mm_install_")
        .tempdir_in(game_path)
        .map_err(|e| format!("Failed to create a temporary folder: {}", e))?;
    let staging_path = staging.path();

    let files = extract_zip(archive, staging_path).map_err(|e| e.to_string())?;

    let mut installed: Vec<String> = Vec::new();
    let mut placed: Vec<String> = Vec::new();
    let mut moved: Vec<(String, &str)> = Vec::new();
    let mut restored = Vec::new();
    let mut created_dirs = Vec::new();

    let mut place_files = || -> Result<(), String> {
        for file in &old_files {
            let path = game_path.join(file);
            if contains_path(&files, file) || is_user_file(name, file) || !path.is_file() || !is_inside(game_path, &path) {
                continue;
            }

            let backup = with_suffix(game_path, file, OLD_SUFFIX);
            if backup.symlink_metadata().is_ok() {
                return Err(format!("Backup already exists for {}", file));
            }
            fs::rename(&path, backup)
                .map_err(|e| format!("Failed to move {}: {}", file, e))?;
            moved.push((file.clone(), OLD_SUFFIX));
        }

        for file in &files {
            let lower = file.to_ascii_lowercase();
            if lower.ends_with(OLD_SUFFIX) || lower.ends_with(BACKUP_SUFFIX) {
                return Err(format!("Archive contains a reserved backup name: {}", file));
            }
            let source = staging_path.join(file);
            let target = game_path.join(file);

            if !is_inside(game_path, &target) {
                return Err(format!("{} is outside the game folder", file));
            }

            if is_user_file(name, file) && target.exists() {
                continue;
            }
            let directory = if source.is_dir() { &target } else { target.parent().unwrap() };
            let missing_dirs: Vec<_> = directory.ancestors().take_while(|dir| !dir.exists()).collect();
            for dir in missing_dirs.into_iter().rev() {
                fs::create_dir(dir).map_err(|e| format!("Failed to create {}: {}", dir.display(), e))?;
                created_dirs.push(dir.to_owned());
            }
            if source.is_dir() {
                if !target.is_dir() {
                    return Err(format!("Expected a directory at {}", file));
                }
                installed.push(file.clone());
                continue;
            }

            if target.exists() {
                if !target.is_file() {
                    return Err(format!("Expected a file at {}", file));
                }
                let manual_dll = installed_by_hand && (file == marker ||
                    (name == "BrownDustX" && BDX_COMMON_FILES.contains(&file.as_str())));
                let is_ours = manual_dll || contains_path(&old_files, file);
                let suffix = if is_ours { OLD_SUFFIX } else { BACKUP_SUFFIX };

                let backup = with_suffix(game_path, file, suffix);
                if backup.symlink_metadata().is_ok() {
                    return Err(format!("Backup already exists for {}", file));
                }
                fs::rename(&target, backup)
                    .map_err(|e| format!("Failed to replace {}: {}", file, e))?;
                moved.push((file.clone(), suffix));

                if !is_ours {
                    backups.push(file.clone());
                }
            }

            fs::rename(&source, &target).map_err(|e| format!("Failed to copy {}: {}", file, e))?;
            placed.push(file.clone());
            installed.push(file.clone());
        }

        for file in &backups {
            if contains_path(&files, file) {
                continue;
            }
            let live = game_path.join(file);
            let backup = with_suffix(game_path, file, BACKUP_SUFFIX);
            if !is_inside(game_path, &live) || !is_inside(game_path, &backup) {
                return Err(format!("Backup for {} is outside the game folder", file));
            }
            if live.try_exists().map_err(|e| e.to_string())? {
                return Err(format!("Move {} aside to restore its backup", live.display()));
            }
            fs::rename(&backup, &live).map_err(|e| format!("Failed to restore {}: {}", file, e))?;
            restored.push(file.clone());
        }
        backups.retain(|file| !contains_path(&restored, file));

        let version = get_dll_version(&game_path.join(marker)).unwrap_or_else(|| "unknown".into());
        write_manifest(app_handle, game_path, name, &version, installed.clone(), backups.clone())
    };

    let result = place_files();
    drop(staging);

    if let Err(error) = result {
        for file in restored.iter().rev() {
            if let Err(e) = fs::rename(game_path.join(file), with_suffix(game_path, file, BACKUP_SUFFIX)) {
                error!("Failed to put the backup for {} back: {}", file, e);
            }
        }
        for file in placed.iter().rev() {
            if let Err(e) = fs::remove_file(game_path.join(file)) {
                error!("Failed to remove {} while undoing the install: {}", file, e);
            }
        }
        for dir in created_dirs.iter().rev() {
            if let Err(e) = fs::remove_dir(dir) {
                error!("Failed to remove {} while undoing the install: {}", dir.display(), e);
            }
        }
        for (file, suffix) in moved.iter().rev() {
            if let Err(e) = fs::rename(with_suffix(game_path, file, suffix), game_path.join(file)) {
                error!("Failed to put back {} while undoing the install: {}", file, e);
            }
        }
        return Err(error);
    }

    for (file, suffix) in &moved {
        if *suffix == OLD_SUFFIX {
            let _ = fs::remove_file(with_suffix(game_path, file, OLD_SUFFIX));
        }
    }
    let obsolete: Vec<_> = old_files.into_iter()
        .filter(|file| !contains_path(&files, file) && !is_user_file(name, file))
        .collect();
    cleanup_empty_dirs(game_path, &obsolete);

    Ok(())
}

fn remove_component(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
    files: &[String],
    backups: &[String],
) -> Result<(), String> {
    let removed = tempfile::tempdir_in(game_path).map_err(|e| e.to_string())?;
    let mut moves = Vec::new();
    let mut move_file = |from: PathBuf, to: PathBuf| -> Result<(), String> {
        fs::rename(&from, &to).map_err(|e| format!("Failed to move {}: {}", from.display(), e))?;
        moves.push((from, to));
        Ok(())
    };

    let result = (|| {
        for (index, file) in files.iter().enumerate() {
            let live = game_path.join(file);
            if is_user_file(name, file) || !is_inside(game_path, &live) || !live.is_file() {
                continue;
            }
            if contains_path(backups, file) && !with_suffix(game_path, file, BACKUP_SUFFIX).try_exists().map_err(|e| e.to_string())? {
                continue;
            }
            move_file(live, removed.path().join(index.to_string()))?;
        }
        for file in backups {
            let backup = with_suffix(game_path, file, BACKUP_SUFFIX);
            let live = game_path.join(file);
            if !is_inside(game_path, &backup) || !is_inside(game_path, &live) {
                return Err(format!("Backup for {} is outside the game folder", file));
            }
            if !backup.try_exists().map_err(|e| e.to_string())? {
                continue;
            }
            if live.try_exists().map_err(|e| e.to_string())? {
                return Err(format!("Move {} aside to restore its backup", live.display()));
            }
            move_file(backup, live)?;
        }
        clear_manifest(app_handle, game_path, name)
    })();

    if let Err(error) = result {
        let mut failures = Vec::new();
        for (from, to) in moves.iter().rev() {
            if let Err(e) = fs::rename(to, from) {
                failures.push(format!("{}: {}", from.display(), e));
            }
        }
        if !failures.is_empty() {
            return Err(format!("{}. Could not restore {}. Recovery folder: {}", error, failures.join(", "), removed.keep().display()));
        }
        return Err(error);
    }

    drop(removed);
    for file in files.iter().rev() {
        let path = game_path.join(file);
        if !is_user_file(name, file) && path.is_dir() && is_inside(game_path, &path) {
            let _ = fs::remove_dir(path);
        }
    }
    let owned: Vec<_> = files.iter().filter(|file| !is_user_file(name, file)).cloned().collect();
    cleanup_empty_dirs(game_path, &owned);
    Ok(())
}

fn check_bepinex_installed(game_path: &Path) -> bool {
    game_path.join(BEPINEX_DLL).exists()
}

fn check_bdx_plugin_installed(game_path: &Path) -> bool {
    game_path.join(BDX_DLL).exists()
}

fn check_configmanager_installed(game_path: &Path) -> bool {
    game_path.join(CONFIGMANAGER_DLL).exists()
}

async fn download_archive(url: &str) -> Result<Vec<u8>, String> {
    let response = reqwest::get(url).await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    Ok(response.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

#[derive(Serialize, thiserror::Error, Debug)]
pub enum InstallBepInExError {
    #[error("Game path is not set")]
    GamePathNotSet,
    #[error("The game is running")]
    GameRunning,
    #[error("BepInEx is already installed")]
    BepInExAlreadyInstalled,
    #[error("Invalid BepInEx archive: {0}")]
    InvalidBepInExArchive(String),
    #[error("Download failed: {0}")]
    DownloadFailed(String),
    #[error("Extraction failed: {0}")]
    ExtractionFailed(String),
    #[error("Archive not found: {0}")]
    ArchiveNotFound(String),
    #[error("Unknown error: {0}")]
    Unknown(String),
}

fn check_can_install_bepinex(game_path: &Path) -> Result<(), InstallBepInExError> {
    if !game_path.join(GAME_EXE).exists() {
        return Err(InstallBepInExError::GamePathNotSet);
    }
    if is_game_running(game_path) {
        return Err(InstallBepInExError::GameRunning);
    }
    if check_bepinex_installed(game_path) {
        return Err(InstallBepInExError::BepInExAlreadyInstalled);
    }
    Ok(())
}

async fn install_bepinex<R: Read + Seek + Send + 'static>(
    app_handle: &tauri::AppHandle,
    game_path: PathBuf,
    archive: Result<ZipArchive<R>, ZipError>,
) -> Result<(), InstallBepInExError> {
    let app_handle = app_handle.clone();

    tokio::task::spawn_blocking(move || {
        let mut archive = archive
            .map_err(|_| InstallBepInExError::InvalidBepInExArchive("Failed to open zip".into()))?;
        if !is_bepinex_archive(&mut archive) {
            return Err(InstallBepInExError::InvalidBepInExArchive(
                "Archive does not contain required BepInEx files".into(),
            ));
        }
        install_files(&app_handle, &game_path, "BepInEx", BEPINEX_DLL, &mut archive)
            .map_err(InstallBepInExError::ExtractionFailed)
    })
    .await
    .map_err(|e| InstallBepInExError::ExtractionFailed(e.to_string()))?
}

pub async fn install_bepinex_from_archive(
    app_handle: &tauri::AppHandle,
    game_path: PathBuf,
    path: PathBuf,
) -> Result<(), InstallBepInExError> {
    check_can_install_bepinex(&game_path)?;

    let file = fs::File::open(&path)
        .map_err(|_| InstallBepInExError::ArchiveNotFound(path.to_string_lossy().to_string()))?;

    install_bepinex(app_handle, game_path, ZipArchive::new(file)).await
}

pub async fn install_bepinex_from_url(
    app_handle: &tauri::AppHandle,
    game_path: PathBuf,
    url: String,
) -> Result<(), InstallBepInExError> {
    check_can_install_bepinex(&game_path)?;

    let bytes = download_archive(&url)
        .await
        .map_err(InstallBepInExError::DownloadFailed)?;

    install_bepinex(app_handle, game_path, ZipArchive::new(std::io::Cursor::new(bytes))).await
}

#[derive(Serialize, thiserror::Error, Debug)]
pub enum UninstallBepInExError {
    #[error("Game path is not set")]
    GamePathNotSet,
    #[error("The game is running")]
    GameRunning,
    #[error("BepInEx is not installed")]
    BepInExNotInstalled,
    #[error("Cannot uninstall BepInEx while plugins are still installed: {0:?}")]
    PluginsStillInstalled(Vec<String>),
    #[error("Manifest not found")]
    ManifestNotFound,
    #[error("Unknown error: {0}")]
    Unknown(String),
}

pub async fn uninstall_bepinex(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
) -> Result<(), UninstallBepInExError> {
    if !game_path.join(GAME_EXE).exists() {
        return Err(UninstallBepInExError::GamePathNotSet);
    }

    if is_game_running(game_path) {
        return Err(UninstallBepInExError::GameRunning);
    }

    if !check_bepinex_installed(game_path) {
        return Err(UninstallBepInExError::BepInExNotInstalled);
    }

    let mut installed_plugins = vec![];
    if check_bdx_plugin_installed(game_path) {
        installed_plugins.push("BrownDustX".to_string());
    }
    if check_configmanager_installed(game_path) {
        installed_plugins.push("ConfigurationManager".to_string());
    }
    if !installed_plugins.is_empty() {
        return Err(UninstallBepInExError::PluginsStillInstalled(
            installed_plugins,
        ));
    }

    migrate_old_manifest(
        app_handle,
        game_path,
        game_path.join("BepInEx/.bd2mm_bepinex_manifest.json"),
        "BepInEx",
    )
    .map_err(UninstallBepInExError::Unknown)?;

    let entry = read_entry(app_handle, game_path, "BepInEx").map_err(UninstallBepInExError::Unknown)?;
    let files = manifest_list(&entry, "files");

    if files.is_empty() {
        return Err(UninstallBepInExError::ManifestNotFound);
    }

    remove_component(app_handle, game_path, "BepInEx", &files, &manifest_list(&entry, "backups"))
        .map_err(UninstallBepInExError::Unknown)
}

#[derive(Serialize, thiserror::Error, Debug)]
pub enum InstallPluginError {
    #[error("Game path is not set")]
    GamePathNotSet,
    #[error("The game is running")]
    GameRunning,
    #[error("BepInEx is not installed")]
    BepInExNotInstalled,
    #[error("Download failed: {0}")]
    DownloadFailed(String),
    #[error("Extraction failed: {0}")]
    ExtractionFailed(String),
    #[error("Archive not found: {0}")]
    ArchiveNotFound(String),
    #[error("Invalid plugin archive: {0}")]
    InvalidPluginArchive(String),
    #[error("Unknown error: {0}")]
    Unknown(String),
}

fn check_can_install_plugin(game_path: &Path) -> Result<(), InstallPluginError> {
    if !game_path.join(GAME_EXE).exists() {
        return Err(InstallPluginError::GamePathNotSet);
    }
    if is_game_running(game_path) {
        return Err(InstallPluginError::GameRunning);
    }
    if !check_bepinex_installed(game_path) {
        return Err(InstallPluginError::BepInExNotInstalled);
    }
    Ok(())
}

async fn install_plugin<R: Read + Seek + Send + 'static>(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &'static str,
    marker: &'static str,
    is_plugin_archive: fn(&mut ZipArchive<R>) -> bool,
    archive: Result<ZipArchive<R>, ZipError>,
) -> Result<(), InstallPluginError> {
    let app_handle = app_handle.clone();
    let game_path = game_path.to_path_buf();

    tokio::task::spawn_blocking(move || {
        let mut archive = archive
            .map_err(|_| InstallPluginError::InvalidPluginArchive("Failed to open zip".into()))?;

        for entry in archive.file_names() {
            let entry = entry.map_err(|e| InstallPluginError::InvalidPluginArchive(e.to_string()))?;
            let entry = entry.replace('\\', "/").to_ascii_lowercase();
            let path = Path::new(entry.trim_start_matches("./"));
            if path == Path::new("winhttp.dll") || path.starts_with("bepinex/core") {
                return Err(InstallPluginError::InvalidPluginArchive(format!(
                    "Select a standalone {} ZIP instead of the BepInEx bundle",
                    name
                )));
            }
        }
        if !is_plugin_archive(&mut archive) {
            return Err(InstallPluginError::InvalidPluginArchive(format!(
                "Archive does not contain required {} files",
                name
            )));
        }

        install_files(&app_handle, &game_path, name, marker, &mut archive)
            .map_err(InstallPluginError::ExtractionFailed)
    })
    .await
    .map_err(|e| InstallPluginError::ExtractionFailed(e.to_string()))?
}

pub async fn install_browndustx_plugin_from_archive(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
    path: PathBuf,
) -> Result<(), InstallPluginError> {
    check_can_install_plugin(game_path)?;

    let file = fs::File::open(&path)
        .map_err(|_| InstallPluginError::ArchiveNotFound(path.to_string_lossy().to_string()))?;

    install_plugin(app_handle, game_path, "BrownDustX", BDX_DLL, is_bdx_archive, ZipArchive::new(file)).await
}

#[derive(Serialize, thiserror::Error, Debug)]
pub enum UninstallPluginError {
    #[error("Game path is not set")]
    GamePathNotSet,
    #[error("The game is running")]
    GameRunning,
    #[error("BrownDustX is not installed")]
    PluginNotInstalled,
    #[error("Manifest not found")]
    ManifestNotFound,
    #[error("Unknown error: {0}")]
    Unknown(String),
}

fn read_plugin_entry(
    app_handle: &tauri::AppHandle,
    game_path: &Path,
    name: &str,
    plugin_dll: &str,
    old_manifest: &str,
) -> Result<Map<String, serde_json::Value>, UninstallPluginError> {
    if !game_path.join(GAME_EXE).exists() {
        return Err(UninstallPluginError::GamePathNotSet);
    }

    if is_game_running(game_path) {
        return Err(UninstallPluginError::GameRunning);
    }

    if !game_path.join(plugin_dll).exists() {
        return Err(UninstallPluginError::PluginNotInstalled);
    }

    migrate_old_manifest(app_handle, game_path, game_path.join(old_manifest), name)
        .map_err(UninstallPluginError::Unknown)?;

    let entry = read_entry(app_handle, game_path, name).map_err(UninstallPluginError::Unknown)?;

    if manifest_list(&entry, "files").is_empty() {
        return Err(UninstallPluginError::ManifestNotFound);
    }

    Ok(entry)
}

pub async fn uninstall_browndustx_plugin(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
) -> Result<(), UninstallPluginError> {
    let entry = read_plugin_entry(
        app_handle,
        game_path,
        "BrownDustX",
        BDX_DLL,
        "BepInEx/plugins/BrownDustX/.bd2mm_bdx_manifest.json",
    )?;

    let files: Vec<String> = manifest_list(&entry, "files")
        .into_iter()
        .filter(|file| !matches!(file.trim_end_matches('/'), "BepInEx" | "BepInEx/plugins"))
        .collect();

    remove_component(app_handle, game_path, "BrownDustX", &files, &manifest_list(&entry, "backups"))
        .map_err(UninstallPluginError::Unknown)
}

pub async fn install_configmanager_plugin_from_archive(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
    path: PathBuf,
) -> Result<(), InstallPluginError> {
    check_can_install_plugin(game_path)?;

    let file = fs::File::open(&path)
        .map_err(|_| InstallPluginError::ArchiveNotFound(path.to_string_lossy().to_string()))?;

    install_plugin(
        app_handle,
        game_path,
        "ConfigurationManager",
        CONFIGMANAGER_DLL,
        is_configmanager_archive,
        ZipArchive::new(file),
    )
    .await
}

pub async fn install_configmanager_plugin_from_url(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
    url: String,
) -> Result<(), InstallPluginError> {
    check_can_install_plugin(game_path)?;

    let bytes = download_archive(&url)
        .await
        .map_err(InstallPluginError::DownloadFailed)?;

    install_plugin(
        app_handle,
        game_path,
        "ConfigurationManager",
        CONFIGMANAGER_DLL,
        is_configmanager_archive,
        ZipArchive::new(std::io::Cursor::new(bytes)),
    )
    .await
}

pub async fn uninstall_configmanager_plugin(
    app_handle: &tauri::AppHandle,
    game_path: &PathBuf,
) -> Result<(), UninstallPluginError> {
    let entry = read_plugin_entry(
        app_handle,
        game_path,
        "ConfigurationManager",
        CONFIGMANAGER_DLL,
        "BepInEx/plugins/ConfigurationManager/.bd2mm_configmanager_manifest.json",
    )?;

    let files: Vec<String> = manifest_list(&entry, "files")
        .into_iter()
        .filter(|file| {
            let file = file.trim_end_matches('/');
            file != "BepInEx" && file != "BepInEx/plugins"
        })
        .collect();

    remove_component(
        app_handle,
        game_path,
        "ConfigurationManager",
        &files,
        &manifest_list(&entry, "backups"),
    )
    .map_err(UninstallPluginError::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_files_and_backups_belong_to_the_plugin_after_an_independent_update() {
        let dir = tempfile::tempdir().unwrap();
        let resource = "BepInEx/plugins/ConfigurationManager/resource.txt";
        let mut game = serde_json::json!({
            "BepInEx": {
                "files": [BEPINEX_DLL, CONFIGMANAGER_DLL.replace('/', "\\"), resource],
                "backups": ["winhttp.dll", resource]
            },
            "ConfigurationManager": { "version": "2.0", "files": [CONFIGMANAGER_DLL] }
        });
        split_bundled_configmanager(game.as_object_mut().unwrap(), dir.path()).unwrap();

        assert_eq!(game["BepInEx"]["files"], serde_json::json!([BEPINEX_DLL]));
        assert_eq!(game["BepInEx"]["backups"], serde_json::json!(["winhttp.dll"]));
        assert_eq!(game["ConfigurationManager"], serde_json::json!({
            "version": "2.0", "files": [CONFIGMANAGER_DLL, resource], "backups": [resource]
        }));
    }
}
