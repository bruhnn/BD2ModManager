use log::{error, info, warn};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    path::{Path, PathBuf},
};
use zip::ZipArchive;

use crate::{
    mods::{BD2Mod, spine::read_spine_version},
    utils::files::{copy_dir_all, ensure_dir_exists, get_directory_size, get_file_size, is_link},
};

/// What to do when an imported mod has the same name as an installed one
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ExistingModAction {
    /// replace the installed files, the mod keeps its name, so enabled state, profiles and author stay
    Overwrite,
    /// copy the new files over the installed ones, files only the installed mod has are kept
    Merge,
    /// install the new one next to it as "name (2)"
    KeepBoth,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    #[serde(rename = "mod")]
    pub bd2_mod: BD2Mod,
    /// None when no installed mod had the same name
    pub applied_action: Option<ExistingModAction>,
    /// where the installed version was copied before an overwrite or merge
    pub backup_path: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionInfo {
    pub file_count: usize,
    pub size: u64,
    /// newest file (or the archive) modification time, in milliseconds since 1970
    pub modified: Option<u64>,
    pub spine_version: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModComparison {
    pub installed: ModVersionInfo,
    pub incoming: ModVersionInfo,
}

// [TODO] merge NotAMod and MissingModFile
#[derive(thiserror::Error, Debug)]
pub enum ModInstallError {
    #[error("path '{path}' not found ")]
    PathNotFound {
        path: String,
        mod_name: Option<String>,
    },
    #[error("could not determine a mod name from path '{path}'")]
    InvalidName { path: String },
    #[error("a mod named '{mod_name}' already exists")]
    ModAlreadyExists {
        mod_name: String,
        comparison: Box<ModComparison>,
    },
    #[error("Mod contains a symbolic link or junction: '{path}'")]
    ModContainsSymlink { path: String },
    #[error("the provided path '{path}' does not appear to be a valid mod")]
    NotAMod { path: String },
    #[error("unsupported archive format")]
    UnsupportedFormat,
    #[error("archive is corrupted or unreadable")]
    InvalidArchive,
    #[error("no .modfile found - this doesn't appear to be a valid mod")]
    MissingModFile,
    #[error("multiple mods found in the archive")]
    MultipleModsFound,
    #[error("mod is above 500mb")]
    ModTooBig,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error), // PermissionDenied, DiskFull, etc.
}

impl serde::Serialize for ModInstallError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        use serde_json::json;

        let (type_, details): (String, Option<serde_json::Value>) = match self {
            // returns Io::PermissionDenied
            ModInstallError::Io(error) => ("Io".to_string(), Some(json!({ "kind": format!("{:?}", error.kind()) }))),
            ModInstallError::PathNotFound { path, mod_name } => ("PathNotFound".to_string(),Some(json!({ "path": path, "mod_name": mod_name }))),
            ModInstallError::InvalidName { path } => ("InvalidName".to_string(), Some(json!({ "path": path }))),
            ModInstallError::ModContainsSymlink { path } => ("ModContainsSymlink".to_string(), Some(json!({ "path": path }))),
            ModInstallError::ModAlreadyExists { mod_name, comparison } => ("ModAlreadyExists".to_string(), Some(json!({ "mod_name": mod_name, "comparison": comparison }))),
            ModInstallError::UnsupportedFormat => ("UnsupportedFormat".to_string(), None),
            ModInstallError::InvalidArchive => ("InvalidArchive".to_string(), None),
            ModInstallError::MissingModFile => ("MissingModFile".to_string(), None),
            ModInstallError::MultipleModsFound => ("MultipleModsFound".to_string(), None),
            ModInstallError::ModTooBig => ("ModTooBig".to_string(), None),
            ModInstallError::NotAMod { path } => ("NotAMod".to_string(), Some(json!({ "path": path })))
        };

        let mut s = serializer.serialize_struct("ModInstallError", 3)?;
        s.serialize_field("type", &type_)?;
        s.serialize_field("details", &details)?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

fn find_mod_root(archive: &mut ZipArchive<File>) -> Result<String, ModInstallError> {
    let mut mod_roots = Vec::new();

    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|e| {
            error!("Failed to read zip entry: {:?}", e);
            ModInstallError::InvalidArchive
        })?;

        if file
            .name()
            .map_err(|e| {
                error!("Failed to read ZIP entry name: {:?}", e);
                ModInstallError::InvalidArchive
            })?
            .ends_with(".modfile")
        {
            if let Some(path) = file.enclosed_name() {
                if let Some(parent) = path.parent() {
                    mod_roots.push(parent.to_string_lossy().to_string());
                } else {
                    mod_roots.push(String::new());
                }
            }
        }
    }

    if mod_roots.len() == 1 {
        Ok(mod_roots[0].clone())
    } else if mod_roots.len() > 1 {
        Err(ModInstallError::MultipleModsFound)
    } else {
        Err(ModInstallError::MissingModFile)
    }
}

/// Find the mod root inside an extracted temp directory by locating the .modfile
fn find_mod_root_in_dir(dir: &PathBuf) -> Result<PathBuf, ModInstallError> {
    let mut mod_roots = Vec::new();

    for entry in walkdir::WalkDir::new(dir) {
        let entry = entry.map_err(|e| {
            error!("Failed to walk extracted directory: {:?}", e);
            ModInstallError::InvalidArchive
        })?;
        let metadata = std::fs::symlink_metadata(entry.path())?;

        // FILE_ATTRIBUTE_REPARSE_POINT
        if is_link(&metadata) {
            return Err(ModInstallError::ModContainsSymlink {
                path: entry.path().to_string_lossy().to_string(),
            });
        }

        if entry
            .path()
            .extension()
            .map_or(false, |ext| ext == "modfile")
        {
            if let Some(parent) = entry.path().parent() {
                mod_roots.push(parent.to_path_buf());
            }
        }
    }

    if mod_roots.len() == 1 {
        Ok(mod_roots[0].clone())
    } else if mod_roots.len() > 1 {
        Err(ModInstallError::MultipleModsFound)
    } else {
        Err(ModInstallError::MissingModFile)
    }
}

fn install_zip_mod(path: &PathBuf, final_mod_folder: &PathBuf) -> Result<(), ModInstallError> {
    info!("Installing mod from ZIP: {:?}", path);

    if get_file_size(path)?  > 500 * 1024 * 1024 { // if mod is above 500mb
        error!("Mod is above 500MB.");
        return Err(ModInstallError::ModTooBig);
    }

    let file = File::open(path).map_err(|_| ModInstallError::PathNotFound {
        path: path.to_string_lossy().to_string(),
        mod_name: None,
    })?;

    let mut archive = ZipArchive::new(file).map_err(|e| {
        error!("Failed to open zip archive: {:?}", e);
        ModInstallError::InvalidArchive
    })?;
    let mod_root = find_mod_root(&mut archive)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| {
            error!("Failed to read zip entry: {:?}", e);
            ModInstallError::InvalidArchive
        })?;

        if let Some(file_path) = file.enclosed_name() {
            if !mod_root.is_empty() && !file_path.starts_with(&mod_root) {
                continue;
            }

            let output_path = if mod_root.is_empty() {
                final_mod_folder.join(file_path)
            } else if let Ok(relative) = file_path.strip_prefix(&mod_root) {
                final_mod_folder.join(relative.strip_prefix("/").unwrap_or(relative))
            } else {
                continue;
            };

            if file.is_dir() {
                ensure_dir_exists(&output_path)?;
            } else {
                if let Some(parent) = output_path.parent() {
                    ensure_dir_exists(&parent.to_path_buf())?;
                }
                let mut output_file = File::create(&output_path)?;
                std::io::copy(&mut file, &mut output_file)?;
            }
        }
    }

    Ok(())
}

fn install_folder_mod(path: &PathBuf, final_mod_folder: &PathBuf) -> Result<(), ModInstallError> {
    // [FIXME] it currently doesn't check for .modfile in the folder, but it should
    // What to do:
    // A/B/mod.modfile -> move A/B to staging_dir
    // A/B/mod.modfile -> move A to staging_dir
    info!("Installing mod from folder: {:?}", path);

    if !path.exists() || !path.is_dir() {
        return Err(ModInstallError::PathNotFound {
            path: path.to_string_lossy().to_string(),
            mod_name: None,
        });
    }

    // check for multiple mods in the folder by looking for .modfile files
    find_mod_root_in_dir(path)?;

    if get_directory_size(path)?  > 500 * 1024 * 1024 { // if mod is above 500mb
        error!("Mod is above 500MB.");
        return Err(ModInstallError::ModTooBig);
    }

    std::fs::create_dir_all(final_mod_folder)?;

    for entry in walkdir::WalkDir::new(path) {
        let entry = entry.map_err(|e| {
            error!("Failed to walk source directory: {:?}", e);
            ModInstallError::Io(e.into())
        })?;
        let relative_path = entry.path().strip_prefix(path).unwrap();
        let output_path = final_mod_folder.join(relative_path);

        if entry.file_type().is_dir() {
            ensure_dir_exists(&output_path)?;
        } else {
            if let Some(parent) = output_path.parent() {
                ensure_dir_exists(&parent.to_path_buf())?;
            }
            std::fs::copy(entry.path(), &output_path)?;
        }
    }

    Ok(())
}

fn install_7z_mod(path: &PathBuf, final_mod_folder: &PathBuf) -> Result<(), ModInstallError> {
    info!("Installing mod from 7z: {:?}", path);

    // the archive is extracted next to the final folder, then only the mod root is copied
    let temp_dir = PathBuf::from(format!("{}_extract", final_mod_folder.to_string_lossy()));
    std::fs::create_dir_all(&temp_dir)?;

    sevenz_rust2::decompress_file(path, &temp_dir).map_err(|e| {
        error!("7z extraction failed: {:?}", e);
        let _ = std::fs::remove_dir_all(&temp_dir);
        ModInstallError::InvalidArchive
    })?;

    let mod_root = match find_mod_root_in_dir(&temp_dir) {
        Ok(root) => root,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(e);
        }
    };

    if let Err(e) = std::fs::create_dir_all(final_mod_folder) {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(ModInstallError::Io(e));
    }

    for entry in walkdir::WalkDir::new(&mod_root) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                error!("Failed to walk extracted directory: {:?}", error);
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Err(ModInstallError::Io(error.into()));
            }
        };

        // NOTE: strip the discovered mod_root, not the original archive path -
        // entry.path() lives under temp_dir/mod_root, never under the archive file itself.
        let relative_path = entry.path().strip_prefix(&mod_root).unwrap();

        let output_path = final_mod_folder.join(relative_path);

        let result = (|| -> Result<(), std::io::Error> {
            if entry.file_type().is_dir() {
                ensure_dir_exists(&output_path)?;
            } else {
                if let Some(parent) = output_path.parent() {
                    ensure_dir_exists(&parent.to_path_buf())?;
                }
                std::fs::copy(entry.path(), &output_path)?;
            }
            Ok(())
        })();

        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(ModInstallError::Io(e));
        }
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
    Ok(())
}

fn install_rar_mod(path: &PathBuf, final_mod_folder: &PathBuf) -> Result<(), ModInstallError> {
    info!("Installing mod from RAR: {:?}", path);

    // the archive is extracted next to the final folder, then only the mod root is copied
    let temp_dir = PathBuf::from(format!("{}_extract", final_mod_folder.to_string_lossy()));
    std::fs::create_dir_all(&temp_dir)?;

    let extract_result = (|| -> Result<(), ModInstallError> {
        let mut archive = unrar::Archive::new(path)
            .open_for_processing()
            .map_err(|e| {
                error!("Failed to open RAR: {:?}", e);
                ModInstallError::InvalidArchive
            })?;

        loop {
            match archive.read_header() {
                Ok(Some(header)) => {
                    archive = header.extract_with_base(&temp_dir).map_err(|e| {
                        error!("Failed to extract RAR entry: {:?}", e);
                        ModInstallError::InvalidArchive
                    })?;
                }
                Ok(None) => break,
                Err(e) => {
                    error!("Failed to read RAR header: {:?}", e);
                    return Err(ModInstallError::InvalidArchive);
                }
            }
        }

        Ok(())
    })();

    if let Err(e) = extract_result {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    let mod_root = match find_mod_root_in_dir(&temp_dir) {
        Ok(root) => root,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(e);
        }
    };

    if let Err(e) = std::fs::create_dir_all(final_mod_folder) {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(ModInstallError::Io(e));
    }

    for entry in walkdir::WalkDir::new(&mod_root) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                error!("Failed to walk extracted directory: {:?}", error);
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Err(ModInstallError::Io(error.into()));
            }
        };

        // NOTE: strip the discovered mod_root, not the original archive path -
        // entry.path() lives under temp_dir/mod_root, never under the archive file itself.
        let relative_path = entry.path().strip_prefix(&mod_root).unwrap();

        let output_path = final_mod_folder.join(relative_path);

        let result = (|| -> Result<(), std::io::Error> {
            if entry.file_type().is_dir() {
                ensure_dir_exists(&output_path)?;
            } else {
                if let Some(parent) = output_path.parent() {
                    ensure_dir_exists(&parent.to_path_buf())?;
                }
                std::fs::copy(entry.path(), &output_path)?;
            }
            Ok(())
        })();

        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(ModInstallError::Io(e));
        }
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
    Ok(())
}


pub fn mod_name_from_path(path: &Path) -> Result<String, ModInstallError> {
    // folders keep their full name, archives lose the extension
    let name = if path.is_dir() {
        path.file_name()
    } else {
        path.file_stem()
    };

    match name {
        Some(name) => Ok(name.to_string_lossy().to_string()),
        None => Err(ModInstallError::InvalidName {
            path: path.to_string_lossy().to_string(),
        }),
    }
}

/// Extracts or copies the mod at `path` into `destination`, which must not exist yet.
pub fn extract_mod(path: &PathBuf, destination: &PathBuf) -> Result<(), ModInstallError> {
    // [TODO] add more error variants
    // PermissionDenied, DiskFull, etc.
    if !path.exists() {
        return Err(ModInstallError::PathNotFound {
            path: path.to_string_lossy().to_string(),
            mod_name: None,
        });
    }

    let result = if path.is_dir() {
        install_folder_mod(path, destination)
    } else {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "rar" => install_rar_mod(path, destination),
            "zip" => install_zip_mod(path, destination),
            "7z" => install_7z_mod(path, destination),
            _ => Err(ModInstallError::UnsupportedFormat),
        }
    };

    if result.is_err() && destination.exists() {
        let _ = std::fs::remove_dir_all(destination);
    }
    result
}

/// relative paths of every file in the folder, with '/' separators, sorted
fn list_mod_files(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(folder).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            let relative = entry.path().strip_prefix(folder).unwrap();
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    files.sort();
    files
}

fn modified_millis(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let millis = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    Some(millis as u64)
}

fn version_info(folder: &Path, files: &[String], modified: Option<u64>) -> ModVersionInfo {
    let mut size = 0;
    let mut spine_version = None;

    for file in files {
        let path = folder.join(file);
        size += std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

        if spine_version.is_none() {
            let lower = file.to_lowercase();
            if lower.ends_with(".skel") || lower.ends_with(".json") {
                spine_version = read_spine_version(&path).map(|version| version.to_string());
            }
        }
    }

    ModVersionInfo {
        file_count: files.len(),
        size,
        modified,
        spine_version,
    }
}

fn newest_file_millis(folder: &Path, files: &[String]) -> Option<u64> {
    files.iter().filter_map(|file| modified_millis(&folder.join(file))).max()
}

pub fn compare_mods(installed: &Path, incoming: &Path, source: &Path) -> ModComparison {
    let installed_files = list_mod_files(installed);
    let incoming_files = list_mod_files(incoming);

    let incoming_modified = if source.is_dir() {
        newest_file_millis(source, &list_mod_files(source))
    } else {
        modified_millis(source)
    };

    ModComparison {
        installed: version_info(installed, &installed_files, newest_file_millis(installed, &installed_files)),
        incoming: version_info(incoming, &incoming_files, incoming_modified),
    }
}

/// Returns `path`, or "<path> (2)", "<path> (3)"... if it is taken
fn unused_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }

    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut number = 2;
    loop {
        let candidate = path.with_file_name(format!("{} ({})", name, number));
        if !candidate.exists() {
            return candidate;
        }
        number += 1;
    }
}

/// Copies the installed mod to <backup_directory>/import-<date>/<mod name> and returns that path.
/// An older backup is never overwritten, a second one in the same second gets " (2)".
pub fn backup_mod(mod_path: &Path, backup_directory: &Path, mod_name: &str) -> Result<PathBuf, ModInstallError> {
    let backup_path = unused_path(
        backup_directory
            .join(format!("import-{}", chrono::Local::now().format("%Y%m%d_%H%M%S")))
            .join(mod_name),
    );

    info!("Backing up {:?} to {:?}", mod_path, backup_path);
    if let Err(error) = copy_dir_all(mod_path, &backup_path) {
        let _ = std::fs::remove_dir_all(&backup_path);
        return Err(error);
    }
    Ok(backup_path)
}

pub fn replace_mod_folder(mod_path: &Path, new_folder: &Path) -> std::io::Result<()> {
    let folder_name = mod_path.file_name().unwrap_or_default().to_string_lossy();

    let old_folder = unused_path(mod_path.with_file_name(format!(".tmp_replaced_{}", folder_name)));

    std::fs::rename(mod_path, &old_folder)?;

    if let Err(error) = std::fs::rename(new_folder, mod_path) {
        error!("Failed to move the new mod folder in place: {:?}", error);
        if let Err(restore_error) = std::fs::rename(&old_folder, mod_path) {
            error!("Failed to put the old mod folder back, it is still at {:?}: {:?}", old_folder, restore_error);
        }
        return Err(error);
    }

    if let Err(error) = std::fs::remove_dir_all(&old_folder) {
        warn!("Failed to remove the replaced mod folder {:?}: {:?}", old_folder, error);
    }
    Ok(())
}


pub fn merge_mod_folder(mod_path: &Path, new_folder: &Path) -> Result<(), ModInstallError> {
    let folder_name = mod_path.file_name().unwrap_or_default().to_string_lossy();
    let merged_folder = unused_path(mod_path.with_file_name(format!(".tmp_merge_{}", folder_name)));

    // the mod folder can be a link, copy the folder it points to
    let installed_folder = std::fs::canonicalize(mod_path)?;
    if let Err(error) = copy_dir_all(&installed_folder, &merged_folder) {
        let _ = std::fs::remove_dir_all(&merged_folder);
        return Err(error);
    }

    if let Err(error) = copy_dir_all(new_folder, &merged_folder) {
        let _ = std::fs::remove_dir_all(&merged_folder);
        return Err(error);
    }

    if let Err(error) = replace_mod_folder(mod_path, &merged_folder) {
        let _ = std::fs::remove_dir_all(&merged_folder);
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(folder: &Path, file: &str, content: &str) {
        let path = folder.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn compare_merge_and_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let installed = tmp.path().join("staging/MyMod");
        let source = tmp.path().join("downloads/MyMod");

        write(&installed, "char.modfile", "");
        write(&installed, "char.atlas", "old atlas");
        write(&installed, "char.png", "same");
        write(&installed, "extra/old.png", "only old");

        write(&source, "char.modfile", "");
        write(&source, "char.atlas", "new atlas");
        write(&source, "char.png", "same");
        write(&source, "extra/new.png", "only new");

        let incoming = tmp.path().join("staging/.tmp_import_MyMod");
        extract_mod(&source, &incoming).unwrap();

        let comparison = compare_mods(&installed, &incoming, &source);
        assert_eq!(comparison.installed.file_count, 4);
        assert_eq!(comparison.incoming.file_count, 4);

        let backup = backup_mod(&installed, &tmp.path().join("backups"), "MyMod").unwrap();
        assert_eq!(fs::read_to_string(backup.join("char.atlas")).unwrap(), "old atlas");

        // merge keeps the file only the installed version has
        let merged = tmp.path().join("merged");
        copy_dir_all(&installed, &merged).unwrap();
        merge_mod_folder(&merged, &incoming).unwrap();
        assert_eq!(fs::read_to_string(merged.join("char.atlas")).unwrap(), "new atlas");
        assert!(merged.join("extra/old.png").exists());
        assert!(merged.join("extra/new.png").exists());

        // overwrite removes it
        replace_mod_folder(&installed, &incoming).unwrap();
        assert_eq!(fs::read_to_string(installed.join("char.atlas")).unwrap(), "new atlas");
        assert!(!installed.join("extra/old.png").exists());
        assert!(!incoming.exists());
        assert!(!tmp.path().join("staging/.tmp_replaced_MyMod").exists());
    }
}
