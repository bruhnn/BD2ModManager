use std::path::Path;
use sha2::{Sha256, Digest};
use sys_locale::get_locale;
use tauri::Manager;
use log::{error};

use crate::errors::AppError;

#[tauri::command]
pub fn path_exists(path: String) -> bool {
    Path::new(&path).exists()
}

#[tauri::command]
pub fn is_folder(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
pub fn is_portable() -> bool {
    #[cfg(feature = "portable")]
    {
        true
    }
    #[cfg(not(feature = "portable"))]
    {
        false
    }
}

#[tauri::command]
pub fn open_external(app: tauri::AppHandle, target: String) -> Result<(), AppError> {
    crate::utils::process::open_external(&app, &target).map_err(|reason| {
        log::error!("Failed to open {:?}: {}", target, reason);
        crate::errors::AppError::Unknown(reason)
    })
}

#[tauri::command]
pub fn get_user_locale() -> String {
    get_locale().unwrap_or_else(|| String::from("en-US"))
}

#[tauri::command]
pub fn get_logs_directory(app: tauri::AppHandle) -> Result<String, String> {
    app.path()
        .app_log_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| error.to_string())
}


#[cfg(windows)]
fn read_machine_guid() -> Result<String, AppError> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    let key = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Cryptography")
        .map_err(|err| {
            error!("Failed to open registry key: {}", err);
            AppError::MachineIdNotFound
        })?;

    let machine_guid: String = key
        .get_value("MachineGuid")
        .map_err(|err| {
            error!("Failed to get MachineGuid value: {}", err);
            AppError::MachineIdNotFound
        })?;

    Ok(machine_guid)
}

#[cfg(not(windows))]
fn read_machine_guid() -> Result<String, AppError> {
    ["/etc/machine-id", "/var/lib/dbus/machine-id"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| {
            use crate::errors::AppError;

            error!("Failed to read machine id");
            AppError::MachineIdNotFound
        })
}

#[tauri::command]
pub fn get_machine_id() -> Result<String, AppError> {
    let machine_guid = read_machine_guid()?;

    let mut hasher = Sha256::new();

    hasher.update(b"BD2ModPreview");
    hasher.update(machine_guid.trim().to_lowercase().as_bytes());

    let hash = hasher.finalize();

    Ok(hex::encode(hash))
}