use std::path::Path;

use log::{debug, info, warn};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

use crate::config::launch::LinuxLaunchConfig;
use crate::utils::path::get_config_file_path;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub game_directory: Option<String>,
    pub staging_directory: Option<String>,
    pub use_game_folder_as_staging: bool,
    pub language: String,
    pub theme: String,
    pub sync_method: String,
    pub search_mods_recursively: bool,
    pub auto_sync_mods: bool,
    pub auto_sync_mods_delay: u64,
    pub check_for_app_updates: bool,
    pub auto_download_game_data: bool,
    pub auto_update_mod_preview: bool,
    pub skip_update_version: Option<String>,
    pub is_first_launch: bool,
    pub update_channel: String,
    pub recent_game_directories: Vec<String>,
    pub recent_staging_directories: Vec<String>,
    pub linux_launch: LinuxLaunchConfig,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct PartialAppConfig {
    pub game_directory: Option<String>,
    pub staging_directory: Option<String>,
    pub use_game_folder_as_staging: Option<bool>,
    pub language: Option<String>,
    pub theme: Option<String>,
    pub sync_method: Option<String>,
    pub search_mods_recursively: Option<bool>,
    pub check_for_app_updates: Option<bool>,
    pub auto_download_game_data: Option<bool>,
    pub auto_update_mod_preview: Option<bool>,
    pub skip_update_version: Option<String>,
    pub auto_sync_mods: Option<bool>,
    pub auto_sync_mods_delay: Option<u64>,
    pub is_first_launch: Option<bool>,
    pub update_channel: Option<String>,
    pub linux_launch: Option<LinuxLaunchConfig>,
}

impl AppConfig {
    pub fn merge_from(&mut self, partial: PartialAppConfig) {
        if let Some(game_directory) = partial.game_directory {
            push_recent(&mut self.recent_game_directories, &game_directory);
            self.game_directory = Some(game_directory);
        }
        if let Some(staging_directory) = partial.staging_directory {
            push_recent(&mut self.recent_staging_directories, &staging_directory);
            self.staging_directory = Some(staging_directory);
        }
        if let Some(use_game_folder_as_staging) = partial.use_game_folder_as_staging {
            self.use_game_folder_as_staging = use_game_folder_as_staging;
        }
        if let Some(language) = partial.language {
            self.language = language;
        }
        if let Some(theme) = partial.theme {
            self.theme = theme;
        }
        if let Some(sync_method) = partial.sync_method {
            self.sync_method = sync_method;
        }
        if let Some(search_mods_recursively) = partial.search_mods_recursively {
            self.search_mods_recursively = search_mods_recursively;
        }
        if let Some(check_for_app_updates) = partial.check_for_app_updates {
            self.check_for_app_updates = check_for_app_updates;
        }
        if let Some(auto_download_game_data) = partial.auto_download_game_data {
            self.auto_download_game_data = auto_download_game_data;
        }
        if let Some(auto_update_mod_preview) = partial.auto_update_mod_preview {
            self.auto_update_mod_preview = auto_update_mod_preview;
        }
        if let Some(update_channel) = partial.update_channel {
            self.update_channel = update_channel;
        }
        if let Some(skip_update_version) = partial.skip_update_version {
            self.skip_update_version = Some(skip_update_version);
        }
        if let Some(auto_sync_mods) = partial.auto_sync_mods {
            self.auto_sync_mods = auto_sync_mods;
        }
        if let Some(auto_sync_mods_delay) = partial.auto_sync_mods_delay {
            self.auto_sync_mods_delay = auto_sync_mods_delay;
        }
        if let Some(is_first_launch) = partial.is_first_launch {
            self.is_first_launch = is_first_launch;
        }
        if let Some(linux_launch) = partial.linux_launch {
            self.linux_launch = linux_launch;
        }
    }
}

const MAX_RECENT_DIRECTORIES: usize = 5;

// most recent first, without duplicates or folders that no longer exist
fn push_recent(recent: &mut Vec<String>, path: &str) {
    recent.retain(|p| !p.eq_ignore_ascii_case(path) && Path::new(p).is_dir());
    recent.insert(0, path.to_string());
    recent.truncate(MAX_RECENT_DIRECTORIES);
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            game_directory: None,
            staging_directory: None,
            use_game_folder_as_staging: false,
            language: "en_US".into(),
            theme: "dark".into(),
            sync_method: "copy".into(),
            search_mods_recursively: false,
            check_for_app_updates: true,
            auto_download_game_data: true,
            auto_update_mod_preview: true,
            skip_update_version: None,
            auto_sync_mods: false,
            auto_sync_mods_delay: 3000,
            is_first_launch: true,
            update_channel: "stable".into(),
            recent_game_directories: Vec::new(),
            recent_staging_directories: Vec::new(),
            linux_launch: LinuxLaunchConfig::default(),
        }
    }
}

impl Default for PartialAppConfig {
    fn default() -> Self {
        Self {
            game_directory: None,
            staging_directory: None,
            use_game_folder_as_staging: None,
            language: None,
            theme: None,
            sync_method: None,
            search_mods_recursively: None,
            check_for_app_updates: None,
            auto_download_game_data: None,
            auto_update_mod_preview: None,
            skip_update_version: None,
            auto_sync_mods: None,
            auto_sync_mods_delay: None,
            is_first_launch: None,
            update_channel: None,
            linux_launch: None,
        }
    }
}

#[derive(Clone)]
pub struct BD2Config {
    app: AppHandle,
    config: AppConfig,
}

impl BD2Config {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            config: AppConfig::default(),
        }
    }

    pub fn load_config(&mut self) {
        let config_path = get_config_file_path();

        info!("loading config from {:?}", config_path);

        match self.app.store(&config_path) {
            Ok(store) => match store.get("config") {
                Some(config_value) => {
                    debug!("raw config from {:?}: {}", config_path, config_value);
                    match serde_json::from_value::<AppConfig>(config_value) {
                        Ok(config) => {
                            debug!("loaded config: {:?}", config);
                            self.config = config;
                            return;
                        }
                        Err(e) => warn!("failed to parse config, using defaults: {}", e),
                    }
                }
                None => debug!("no config saved at {:?}, using defaults", config_path),
            },
            Err(e) => warn!("failed to open config store {:?}: {}", config_path, e),
        }

        self.config = AppConfig::default();
        debug!("using default config: {:?}", self.config);
    }

    pub fn get_config(&self) -> &AppConfig {
        &self.config
    }

    pub fn save_config(&self) -> Result<(), Box<dyn std::error::Error>> {
        let config_path = get_config_file_path();
        debug!("saving config to {:?}: {:?}", config_path, self.config);
        let store = self.app.store(config_path)?;

        store.set("config", serde_json::to_value(&self.config)?);
        store.save()?;

        Ok(())
    }

    pub fn update_config(
        &mut self,
        new_config: PartialAppConfig,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.config.merge_from(new_config);
        self.save_config()?;
        Ok(())
    }
}

use std::ops::{Deref, DerefMut};

impl Deref for BD2Config {
    type Target = AppConfig;
    fn deref(&self) -> &Self::Target {
        &self.config
    }
}

impl DerefMut for BD2Config {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.config
    }
}
