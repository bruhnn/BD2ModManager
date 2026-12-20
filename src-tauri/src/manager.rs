use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};
use log::{info, error, warn, debug};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::{errors::AppError, utils::files::copy_dir_all, mods::{self, BD2Mod, delete::ModDeleteError, install::{self, ExistingModAction, InstallResult, ModInstallError}, metadata::{MetadataError, ModMetadataStore}, rename::ModRenameError, sync::{ModSyncError, SyncManifest, SyncMethod, SyncResult, SyncedMod}, types::BD2ModError}, profiles::{ProfileManager, types::{Profile, ProfileError}}};

// sibling of BrownDustX/mods where disabled mods go when the game folder is the staging
pub const DISABLED_FOLDER: &str = "mods_disabled";

#[derive(Serialize)]
pub struct RestoreModsResult {
    pub enabled: usize,
    pub skipped: usize,
}

// moves the mod folder between BrownDustX/mods and BrownDustX/mods_disabled
fn move_mod_between_folders(bd2mod: &mut BD2Mod, base: &Path, enabled: bool) -> std::io::Result<()> {
    let target_root = base.join(if enabled { "mods" } else { DISABLED_FOLDER });
    let target = target_root.join(&bd2mod.name);

    if target == bd2mod.path {
        return Ok(());
    }
    if target.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "a mod with this name already exists in the destination folder",
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&bd2mod.path, &target)?;
    bd2mod.path = target;
    Ok(())
}

pub struct BD2ModManager {
    pub profile_manager: ProfileManager,
    pub cached_mods: HashMap<String, BD2Mod>,
    pub metadata_store: ModMetadataStore,
    discovery_failed: bool,
    new_mods: HashSet<String>,
}

impl BD2ModManager {
    pub fn new(profile_manager: ProfileManager, metadata_store: ModMetadataStore) -> Self {
        Self {
            profile_manager,
            cached_mods: HashMap::new(),
            metadata_store,
            discovery_failed: true,
            new_mods: HashSet::new(),
        }
    }

    pub fn discover_mods(
        &mut self,
        staging_dir: &PathBuf,
        game_dir: &Option<PathBuf>,
        recursive: bool,
        game_folder: Option<&Path>,
        clear_new_tags: bool,
    ) -> std::io::Result<Vec<BD2Mod>> {
        info!(
            "Searching for mods on staging directory ({:?})",
            staging_dir
        );

        // keep the cached list if staging cannot be read
        self.discovery_failed = true;
        let mut mods_found = mods::discover::discover_staging_mods(staging_dir, recursive)?;

        if let Some(base) = game_folder {
            // game folder as staging: enabled mods are in mods/, disabled ones in mods_disabled/
            // mods/BD2MM only has copies left by sync, so skip it
            mods_found.retain(|m| !m.name.to_lowercase().starts_with("bd2mm/"));
            for m in mods_found.iter_mut() {
                m.enabled = true;
            }

            let disabled_dir = base.join(DISABLED_FOLDER);
            if disabled_dir.is_dir() {
                match mods::discover::discover_staging_mods(&disabled_dir, recursive) {
                    Ok(disabled_mods) => {
                        for mut m in disabled_mods {
                            if mods_found.iter().any(|f| f.name == m.name) {
                                warn!("Mod '{}' exists in mods and {}, ignoring the disabled one", m.name, DISABLED_FOLDER);
                                continue;
                            }
                            m.enabled = false;
                            mods_found.push(m);
                        }
                    }
                    Err(e) => warn!("Failed to read {:?}: {}", disabled_dir, e),
                }
            }
        }

        let unmanaged_mods = if game_folder.is_some() {
            vec![]
        } else if let Some(game_dir) = game_dir {
            mods::discover::discover_unmanaged_mods(game_dir, &mut mods_found)
        } else {
            vec![]
        };


        let staging_names: Vec<String> = mods_found.iter().map(|m| m.name.clone()).collect();

        self.cached_mods.clear();

        for _mod in mods_found {
            self.cached_mods.insert(_mod.name.clone(), _mod);
        }

        for _mod in unmanaged_mods {
            self.cached_mods.insert(_mod.name.clone(), _mod);
        }

        // detect if mods edits the same files (mod type + mod id)
        mods::conflict::detect_conflicts(&mut self.cached_mods);

        if clear_new_tags {
            self.new_mods.clear();
        }
        self.track_added_mods(&staging_names);

        // apply stored metadata (author, etc.)
        self.metadata_store.apply_to_mods(&mut self.cached_mods);
        self.apply_new_flags();

        // set mods enabled states with the active profile (with the game folder as staging, the folder is the state)
        if game_folder.is_none() {
            self.sync_mods_with_profiles();
        }

        self.discovery_failed = false;
        Ok(self.get_mods())
    }

    fn track_added_mods(&mut self, staging_names: &[String]) {
        let unseen: Vec<String> = staging_names
            .iter()
            .filter(|name| self.metadata_store.get_added_at(name).is_none())
            .cloned()
            .collect();

        if unseen.is_empty() {
            return;
        }

        let added: Vec<(String, i64)> = unseen
            .iter()
            .filter_map(|name| {
                let bd2mod = self.cached_mods.get(name)?;
                Some((name.clone(), mods::utils::folder_added_at(&bd2mod.path)))
            })
            .collect();

        if let Err(e) = self.metadata_store.set_added_at(&added) {
            warn!("Failed to save the added date of new mods: {:?}", e);
        }

        // first run or a new staging folder: every mod is unseen, so none of them is marked as new
        if unseen.len() < staging_names.len() {
            info!("Found {} new mod(s)", unseen.len());
            self.new_mods.extend(unseen);
        }
    }

    fn apply_new_flags(&mut self) {
        for bd2mod in self.cached_mods.values_mut() {
            bd2mod.is_new = self.new_mods.contains(&bd2mod.name);
        }
    }

    fn sync_mods_with_profiles(&mut self) {
        if let Some(active_profile) = self.profile_manager.get_active_profile() {
            info!("Active profile ({:?}), updating mod states", active_profile);
            //
            for bd2mod in self.cached_mods.values_mut() {
                bd2mod.enabled = active_profile.get_mod_state(&bd2mod.name);
            }
        } else {
            warn!("No active profile found. Disabing all mods by default.");
            for bd2mod in self.cached_mods.values_mut() {
                bd2mod.enabled = false;
            }
        }
    }

    fn change_mods_state(
        &mut self,
        mod_names: Vec<String>,
        enabled: bool,
        game_folder: Option<&Path>,
    ) -> Result<Vec<BD2Mod>, AppError> {
        let mut mods_changed: Vec<BD2Mod> = vec![];
        let mut failed: Vec<String> = vec![];

        for mod_name in mod_names.iter() {
            let Some(bd2mod) = self.cached_mods.get_mut(mod_name) else {
                warn!("Mod not found: {}", mod_name);
                continue;
            };

            if let Some(base) = game_folder {
                if let Err(e) = move_mod_between_folders(bd2mod, base, enabled) {
                    error!("Failed to move mod {}: {}", bd2mod.name, e);
                    failed.push(bd2mod.name.clone());
                    continue;
                }
            }

            bd2mod.enabled = enabled;

            debug!(
                "{} mod: {}",
                if enabled { "Enabled" } else { "Disabled" },
                bd2mod.name
            );

            mods_changed.push(bd2mod.clone());
        }

        // with the game folder as staging the folder is the state, profiles are not used
        if game_folder.is_none() {
            if let Some(active_profile) = self.profile_manager.get_active_profile() {
                for mod_name in mod_names.iter() {
                    active_profile.set_mod_state(mod_name, enabled);
                }
            }

            if let Err(e) = self.profile_manager.save_active_profile() {
                warn!(
                    "Failed to save profiles after changing mod state: {:?}",
                    e
                );
            }
        }

        if failed.is_empty() {
            Ok(mods_changed)
        } else {
            Err(AppError::ModsMoveFailed { mods: failed.join(", ") })
        }
    }

    // mods Methods
    pub fn get_mods(&self) -> Vec<BD2Mod> {
        let mut mods: Vec<BD2Mod> = self.cached_mods.values().cloned().collect();
        mods.sort_by(|a, b| a.name.cmp(&b.name));
        mods
    }

    pub fn get_mod_by_name(&self, mod_name: &str) -> Option<BD2Mod> {
        self.cached_mods.get(mod_name).cloned()
    }

    pub fn get_mod_by_path(&self, mod_path: &Path) -> Option<&BD2Mod> {
        self.cached_mods.values().find(|_mod| _mod.path == mod_path)
    }

    pub fn enable_mods(&mut self, mod_names: Vec<String>, game_folder: Option<&Path>) -> Result<Vec<BD2Mod>, AppError> {
        self.change_mods_state(mod_names, true, game_folder)
    }

    pub fn disable_mods(&mut self, mod_names: Vec<String>, game_folder: Option<&Path>) -> Result<Vec<BD2Mod>, AppError> {
        self.change_mods_state(mod_names, false, game_folder)
    }

    pub fn restore_enabled_mods_from_game(&mut self, game_dir: &Path) -> Result<RestoreModsResult, AppError> {
        let game_mods_path = game_dir.join("BepInEx/plugins/BrownDustX/mods/BD2MM");
        let manifest_path = game_dir.join(".bd2mm.json");
        let manifest = mods::sync::load_manifest(&manifest_path)?;

        let mut in_game: Vec<String> = Vec::new();
        let mut found_by_folder: Vec<String> = Vec::new();
        let mut skipped = 0;

        if let Some(manifest) = &manifest {
            for entry in &manifest.synced_mods {
                if !game_mods_path.join(&entry.game_folder).exists() {
                    continue;
                }
                let mod_name = entry.mod_name.replace('\\', "/");
                let staging_name = if self.cached_mods.contains_key(&mod_name) {
                    Some(mod_name)
                } else {
                    self.cached_mods.keys().find(|name| name.eq_ignore_ascii_case(&mod_name)).cloned()
                };

                match staging_name {
                    Some(name) if !in_game.contains(&name) => in_game.push(name),
                    Some(_) => {}
                    None => skipped += 1,
                }
            }
        }

        for bd2mod in self.cached_mods.values() {
            let is_unmanaged_copy = bd2mod.errors.contains(&BD2ModError::UnmanagedButInStaging);
            if is_unmanaged_copy
                && !in_game.contains(&bd2mod.name)
                && game_mods_path.join(mods::utils::game_folder_name(&bd2mod.name)).exists()
            {
                in_game.push(bd2mod.name.clone());
                found_by_folder.push(bd2mod.name.clone());
            }
        }

        let mut to_enable: Vec<String> = Vec::new();
        let mut to_manage: Vec<String> = Vec::new();
        for mod_name in in_game {
            let bd2mod = &self.cached_mods[&mod_name];
            let has_errors = bd2mod.errors.iter().any(|error| {
                !matches!(error, BD2ModError::UnmanagedButInStaging | BD2ModError::SpineVersion41)
            });

            if has_errors {
                skipped += 1;
                continue;
            }
            if found_by_folder.contains(&mod_name) {
                to_manage.push(mod_name.clone());
            }
            if !bd2mod.enabled {
                to_enable.push(mod_name);
            }
        }

        if !to_enable.is_empty() {
            let Some(active_profile) = self.profile_manager.get_active_profile() else {
                return Err(ProfileError::NoActiveProfile.into());
            };

            let mut profile = active_profile.clone();
            for mod_name in &to_enable {
                profile.set_mod_state(mod_name, true);
            }
            self.profile_manager.save_profile(&profile)?;

            if let Some(active_profile) = self.profile_manager.get_active_profile() {
                *active_profile = profile;
            }
            for mod_name in &to_enable {
                if let Some(bd2mod) = self.cached_mods.get_mut(mod_name) {
                    bd2mod.enabled = true;
                }
            }
        }

        if !to_manage.is_empty() {
            let mut manifest = manifest.unwrap_or(SyncManifest {
                method: SyncMethod::Symlink,
                synced_mods: Vec::new(),
                synced_at: chrono::Utc::now(),
            });
            for mod_name in &to_manage {
                let game_folder = mods::utils::game_folder_name(mod_name);
                let method = if game_mods_path.join(&game_folder).is_symlink() {
                    SyncMethod::Symlink
                } else {
                    SyncMethod::Copy
                };
                let name_key = mod_name.to_lowercase();
                let folder_key = game_folder.to_lowercase();
                if manifest.synced_mods.iter().any(|entry| entry.game_folder.replace('\\', "/").to_lowercase() == folder_key) {
                    continue;
                }
                manifest.synced_mods.retain(|entry| entry.mod_name.replace('\\', "/").to_lowercase() != name_key);
                manifest.synced_mods.push(SyncedMod {
                    mod_name: mod_name.clone(),
                    game_folder,
                    method,
                });
            }
            if let Err(error) = mods::sync::save_manifest(&manifest_path, manifest) {
                warn!("Failed to add the restored mods to the sync manifest: {}", error);
            }
        }

        info!("Restored {} enabled mod(s) from the game folder, skipped {}, now managing {}", to_enable.len(), skipped, to_manage.len());

        Ok(RestoreModsResult {
            enabled: to_enable.len(),
            skipped,
        })
    }

    // profile
    pub fn load_profiles(&mut self) -> Result<(), ProfileError> {
        self.profile_manager.load_profiles()
    }

    pub fn get_profiles(&self) -> Vec<Profile> {
        self.profile_manager.get_profiles()
    }

    pub fn get_active_profile(&mut self) -> Option<&mut Profile> {
        self.profile_manager.get_active_profile()
    }

    pub fn create_profile(
        &mut self,
        name: String,
        description: Option<String>,
        template_id: Option<String>,
    ) -> Result<(), ProfileError> {
        self.profile_manager
            .create_profile(name, description, None, None, template_id)
    }

    pub fn switch_profile(
        &mut self,
        app_handle: &AppHandle,
        profile_id: String,
    ) -> Result<(), ProfileError> {
        info!("Switching profile to {:?}", profile_id);

        self.profile_manager.set_active_profile(profile_id)?;

        self.sync_mods_with_profiles();

        if let Err(e) = self.update_mods_on_frontend(app_handle) {
            error!("Failed to update frontend after switching profile: {:?}", e);
        }

        Ok(())
    }

    pub fn edit_profile(
        &mut self,
        profile_id: String,
        name: String,
        description: Option<String>,
    ) -> Result<(), ProfileError> {
        self.profile_manager
            .edit_profile(profile_id, name, description)
    }

    pub fn delete_profile(
        &mut self,
        app_handle: &AppHandle,
        profile_id: String,
    ) -> Result<(), ProfileError> {
        self.profile_manager.delete_profile(profile_id)?;
        self.sync_mods_with_profiles();

        if let Err(e) = self.update_mods_on_frontend(app_handle) {
            warn!("Failed to update frontend after deleting profile: {:?}", e);
        }

        Ok(())
    }

    // manager
    /// path of the installed mod with this name (top-level folder), also looks in mods_disabled with the game folder as staging
    fn find_installed_mod_path(&self, mod_name: &str, staging_dir: &Path, game_folder: Option<&Path>) -> Option<PathBuf> {
        if let Some(bd2mod) = self.cached_mods.get(mod_name) {
            if !bd2mod.errors.contains(&BD2ModError::Unmanaged) {
                return Some(bd2mod.path.clone());
            }
        }

        let in_staging = staging_dir.join(mod_name);
        if in_staging.exists() {
            return Some(in_staging);
        }

        if let Some(base) = game_folder {
            let in_disabled = base.join(DISABLED_FOLDER).join(mod_name);
            if in_disabled.exists() {
                return Some(in_disabled);
            }
        }

        None
    }

    /// reads the mod folder again and updates the cached mod
    fn load_installed_mod(&mut self, mod_path: &Path, staging_dir: &Path, game_folder: Option<&Path>) -> Result<BD2Mod, ModInstallError> {
        let (is_mod, error) = mods::discover::analyze_mod_path(mod_path)?;
        if !is_mod {
            return Err(ModInstallError::NotAMod {
                path: mod_path.to_string_lossy().to_string(),
            });
        }

        // staging, or mods_disabled when the game folder is the staging
        let base_dir = mod_path.parent().unwrap_or(staging_dir);
        let mut new_mod = mods::discover::create_mod(base_dir, mod_path, error);
        // with the game folder as staging the folder is the state: BrownDustX/mods is enabled
        new_mod.enabled = game_folder.is_some() && base_dir == staging_dir;

        // a mod without an added date was never seen, overwrite and merge keep the original date
        if self.metadata_store.get_added_at(&new_mod.name).is_none() {
            let added_at = mods::utils::folder_added_at(mod_path);
            if let Err(e) = self.metadata_store.set_added_at(&[(new_mod.name.clone(), added_at)]) {
                warn!("Failed to save the added date of mod {}: {:?}", new_mod.name, e);
            }
            self.new_mods.insert(new_mod.name.clone());
        }
        self.metadata_store.apply_to_mod(&mut new_mod);
        new_mod.is_new = self.new_mods.contains(&new_mod.name);

        let mod_name = new_mod.name.clone();
        self.cached_mods.insert(mod_name.clone(), new_mod);
        mods::conflict::detect_conflicts(&mut self.cached_mods);

        // in that mode the folder is the state, the profile would overwrite every mod
        if game_folder.is_none() {
            self.sync_mods_with_profiles();
        }

        Ok(self.cached_mods[&mod_name].clone())
    }

    /// `action` is None for a normal import, it fails with ModAlreadyExists (with both versions compared) if the name is taken
    pub fn install_mod(
        &mut self,
        path: PathBuf,
        staging_dir: &PathBuf,
        game_folder: Option<&Path>,
        action: Option<ExistingModAction>,
        backup: bool,
    ) -> Result<InstallResult, ModInstallError> {
        let mod_name = install::mod_name_from_path(&path)?;
        let installed_path = self.find_installed_mod_path(&mod_name, staging_dir, game_folder);

        // extract first, so nothing installed is touched if the new mod is broken
        let temp_folder = staging_dir.join(format!(".tmp_import_{}", mod_name));
        if temp_folder.exists() {
            std::fs::remove_dir_all(&temp_folder)?;
        }
        install::extract_mod(&path, &temp_folder)?;

        let placed = self.place_imported_mod(&path, &mod_name, &temp_folder, installed_path, action, backup, staging_dir, game_folder);

        if temp_folder.exists() {
            if let Err(error) = std::fs::remove_dir_all(&temp_folder) {
                warn!("Failed to remove {:?}: {:?}", temp_folder, error);
            }
        }

        let (mod_path, applied_action, backup_path) = placed?;
        let bd2_mod = self.load_installed_mod(&mod_path, staging_dir, game_folder)?;

        Ok(InstallResult {
            bd2_mod,
            applied_action,
            backup_path: backup_path.map(|path| path.to_string_lossy().to_string()),
        })
    }

    /// moves the extracted mod to its final folder, returns that folder, what was done with the installed mod and its backup
    fn place_imported_mod(
        &self,
        source: &Path,
        mod_name: &str,
        temp_folder: &Path,
        installed_path: Option<PathBuf>,
        action: Option<ExistingModAction>,
        backup: bool,
        staging_dir: &Path,
        game_folder: Option<&Path>,
    ) -> Result<(PathBuf, Option<ExistingModAction>, Option<PathBuf>), ModInstallError> {
        let Some(installed_path) = installed_path else {
            let target = staging_dir.join(mod_name);
            std::fs::rename(temp_folder, &target)?;
            return Ok((target, None, None));
        };

        let Some(action) = action else {
            let comparison = install::compare_mods(&installed_path, temp_folder, source);
            return Err(ModInstallError::ModAlreadyExists {
                mod_name: mod_name.to_string(),
                comparison: Box::new(comparison),
            });
        };

        if action == ExistingModAction::KeepBoth {
            let mut number = 2;
            let mut new_name = format!("{} ({})", mod_name, number);
            while self.find_installed_mod_path(&new_name, staging_dir, game_folder).is_some() {
                number += 1;
                new_name = format!("{} ({})", mod_name, number);
            }

            info!("Installing '{}' as '{}'", mod_name, new_name);
            let target = staging_dir.join(&new_name);
            std::fs::rename(temp_folder, &target)?;
            return Ok((target, Some(action), None));
        }

        let mut backup_path = None;
        if backup {
            let backup_dir = mods::spine::default_backup_dir(staging_dir);
            backup_path = Some(install::backup_mod(&installed_path, &backup_dir, mod_name)?);
        }

        if action == ExistingModAction::Overwrite {
            info!("Overwriting mod '{}'", mod_name);
            install::replace_mod_folder(&installed_path, temp_folder)?;
        } else {
            info!("Merging new files into mod '{}'", mod_name);
            install::merge_mod_folder(&installed_path, temp_folder)?;
        }

        Ok((installed_path, Some(action), backup_path))
    }

    /// puts back the version saved by an overwrite or merge
    pub fn restore_mod_backup(
        &mut self,
        mod_name: &str,
        backup_path: &Path,
        staging_dir: &PathBuf,
        game_folder: Option<&Path>,
    ) -> Result<BD2Mod, ModInstallError> {
        if !backup_path.is_dir() {
            return Err(ModInstallError::PathNotFound {
                path: backup_path.to_string_lossy().to_string(),
                mod_name: Some(mod_name.to_string()),
            });
        }

        let mod_path = match self.find_installed_mod_path(mod_name, staging_dir, game_folder) {
            Some(path) => path,
            None => staging_dir.join(mod_name),
        };

        let temp_folder = mod_path.with_file_name(format!(".tmp_restore_{}", mod_name));
        if temp_folder.exists() {
            std::fs::remove_dir_all(&temp_folder)?;
        }
        if let Err(error) = copy_dir_all(backup_path, &temp_folder) {
            let _ = std::fs::remove_dir_all(&temp_folder);
            return Err(error);
        }

        let result = if mod_path.exists() {
            install::replace_mod_folder(&mod_path, &temp_folder)
        } else {
            std::fs::rename(&temp_folder, &mod_path)
        };
        if let Err(error) = result {
            let _ = std::fs::remove_dir_all(&temp_folder);
            return Err(error.into());
        }

        info!("Restored mod '{}' from {:?}", mod_name, backup_path);
        self.load_installed_mod(&mod_path, staging_dir, game_folder)
    }

    pub fn sync_mods(
        &mut self,
        app_handle: &AppHandle,
        game_directory: &PathBuf,
        staging_directory: &PathBuf,
        method: SyncMethod,
        remove_unmanaged_mods: bool,
    ) -> Result<SyncResult, ModSyncError> {
        if self.discovery_failed {
            return Err(std::io::Error::other("Staging discovery failed. Refresh mods before syncing.").into());
        }

        let mods: Vec<&BD2Mod> = self
        .cached_mods
        .values()
        // remove unmanaged mods from the list
        .filter(|mod_entry| !mod_entry.errors.contains(&BD2ModError::Unmanaged))
        .collect();

        mods::sync::sync_mods(app_handle, game_directory, staging_directory, mods, method, remove_unmanaged_mods)
    }

    pub fn unsync_mods(
        &mut self,
        app_handle: &AppHandle,
        game_directory: &PathBuf,
        staging_directory: &PathBuf,
        remove_unmanaged_mods: bool
    ) -> Result<SyncResult, ModSyncError> {
        // let mods: Vec<&BD2Mod> = self.cached_mods.values().collect();
        // [TODO] unsync all mods, or only the ones that are currently synced (in manifest)? 
        mods::sync::unsync_mods(app_handle, game_directory, staging_directory, remove_unmanaged_mods)
    }

    pub fn is_sync_needed(&self, game_directory: &PathBuf, staging_directory: &PathBuf, method: SyncMethod) -> bool {
        let mods: Vec<&BD2Mod> = self.cached_mods.values().collect();

        mods::sync::is_sync_needed(game_directory, staging_directory, method, mods)
    }

    pub fn delete_mod(&mut self, mod_name: String) -> Result<(), ModDeleteError> {
        let mod_ = self.get_mod_by_name(&mod_name).ok_or_else(|| ModDeleteError::ModNotFound {
            mod_name
        })?;

        mods::delete::delete_mod(&mod_)?;

        self.cached_mods.remove(&mod_.name);
        self.new_mods.remove(&mod_.name);

        self.profile_manager.remove_mod_from_profiles(&mod_.name);

        if let Err(e) = self.metadata_store.remove_mod(&mod_.name) {
            warn!("Failed to remove metadata for deleted mod {}: {:?}", mod_.name, e);
        }
        Ok(())
    }

    pub fn rename_mod(
        &mut self,
        mod_name: String,
        new_name: String,
    ) -> Result<BD2Mod, ModRenameError> {
        let mod_: BD2Mod = self.get_mod_by_name(&mod_name).ok_or_else(|| ModRenameError::ModNotFound {
            mod_name: mod_name.clone()
        })?;

        let updated_mod = mods::rename::rename_mod(mod_, new_name.clone())?;

        self.cached_mods.remove(&mod_name);

        if self.new_mods.remove(&mod_name) {
            self.new_mods.insert(updated_mod.name.clone());
        }

        self.cached_mods.insert(updated_mod.name.clone(), updated_mod.clone());

        self.profile_manager.rename_mod_in_profiles(&mod_name, &updated_mod.name);

        if let Err(error) = self.metadata_store.rename_mod(&mod_name, &updated_mod.name) {
            warn!("Failed to rename metadata for mod {}: {:?}", updated_mod.name, error);
        }

        Ok(updated_mod)
    }

    // metadata
    pub fn set_mod_author(
        &mut self,
        mod_names: Vec<String>,
        author: Option<String>,
    ) -> Result<Vec<BD2Mod>, MetadataError> {
        // if it fails to set the author in the metadata store, we return an error and do not update the cached mods
        self.metadata_store.set_authors(&mod_names, author.clone())?;

        let mut mods_updated: Vec<BD2Mod> = Vec::new();
        for mod_name in &mod_names {
            if let Some(mod_info) = self.cached_mods.get_mut(mod_name) {
                mod_info.author = author.clone();
                mods_updated.push(mod_info.clone());
            }
        }

        Ok(mods_updated)
    }

    pub fn refresh_mods_authors(&mut self, app_handle: &AppHandle) -> Result<(), String> {
        for mod_info in self.cached_mods.values_mut() {
            let author = self.metadata_store.get_author(&mod_info.name);
            mod_info.author = author;
        }
        let all_mods: Vec<&BD2Mod> = self.cached_mods.values().collect();
        app_handle.emit("mods-changed", all_mods).unwrap();
        Ok(())
    }

    pub fn update_mods_on_frontend(&self, app_handle: &AppHandle) -> Result<(), String> {
        let all_mods: Vec<&BD2Mod> = self.cached_mods.values().collect();
        app_handle
            .emit("mods-changed", all_mods)
            .map_err(|e| format!("Failed to emit mods-changed event: {:?}", e))
        // instead of sending all the mods, we send a event "asking" to the frontend to refrest the mod list
    }
}
