use log::warn;
use percent_encoding::percent_decode_str;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{http, Manager};

mod state;

pub mod config;
pub mod errors;
pub mod game;
pub mod manager;
pub mod migrate;
pub mod mods;
pub mod profiles;
pub mod updater;
pub mod themes;
pub mod utils;
pub mod supporter;
pub mod previewer;
pub mod thumbnails;

pub use state::AppState;

use crate::config::{BD2Config, PartialAppConfig};
use crate::manager::BD2ModManager;
use crate::mods::metadata::ModMetadataStore;
use crate::profiles::ProfileManager;
#[cfg(not(dev))]
use crate::state::BundledAssets;
use crate::updater::commands::PendingUpdate;
use crate::utils::data;
use crate::utils::files::ensure_dir_exists;
use crate::utils::logs::rotate_logs;
use crate::utils::misc::get_game_asset;
use crate::utils::path::{get_config_file_path, get_default_profiles_dir, get_default_staging_dir};


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context: tauri::Context = tauri::generate_context!();
    previewer::loader::set_preview_assets(&mut context);

    let bundle_id = context.config().identifier.clone();
    if let Some(data_dir) = dirs::data_local_dir() {
        let logs_dir = data_dir.join(&bundle_id).join("logs");
        rotate_logs(&logs_dir);
        crate::utils::crash::install(logs_dir);
    }

    let verbose_logs = std::env::var_os("BD2MM_VERBOSE_LOGS").is_some();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = window.show() {
                    warn!("Failed to show the main window: {error}");
                }
                if window.is_minimized().unwrap_or(false) {
                    if let Err(error) = window.unminimize() {
                        warn!("Failed to restore the main window: {error}");
                    }
                }
                if let Err(error) = window.set_focus() {
                    warn!("Failed to focus the main window: {error}");
                }
            }
        }))
        .register_uri_scheme_protocol("bd2assets", |ctx, request| {
            // standing/065001,065002
            // standing/065001
            // heads/065002
            let uri_path = percent_decode_str(request.uri().path())
                .decode_utf8_lossy()
                .trim_start_matches('/')
                .to_string();

            // println!("{:?}", uri_path);

            let parts: Vec<&str> = uri_path.splitn(2, '/').collect();

            let category = parts.get(0).copied().unwrap_or("standing");
            let ids_raw = parts.get(1).copied().unwrap_or("");
            let ids: Vec<&str> = ids_raw.split(',').collect();

            if let Some((bytes, mime)) = get_game_asset(ctx.app_handle(), &ids, category) {
                http::Response::builder()
                    .header("Content-Type", mime)
                    .header("Access-Control-Allow-Origin", "http://tauri.localhost")
                    .header("Cache-Control", "public, max-age=604800") // 7 days cache
                    .body(bytes)
                    .unwrap()
            } else {
                // 404
                http::Response::builder()
                .status(404)
                 .body(format!("missing character asset: {:?}", ids).into_bytes())
                .unwrap()
            }
        })
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_denylist(&[thumbnails::renderer::RENDERER_LABEL])
                .build(),
        )
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .targets([
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                        file_name: Some("logs".to_string()),
                    }),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Webview).format(
                        |out, message, record| {
                            out.finish(format_args!("[{}] {}", record.target(), message))
                        },
                    ),
                ])
                .filter(move |metadata| {
                    let target = metadata.target();
                    let noisy = matches!(
                        target,
                        "reqwest::connect" | "bd2modmanager_lib::mods::discover" | "bd2modmanager_lib::utils::misc" | "bd2modmanager_lib::updater::game_data"
                    ) || target.starts_with("tauri_plugin_updater");
                    !(cfg!(debug_assertions)
                        && !verbose_logs
                        && noisy
                        && metadata.level() >= log::Level::Debug)
                })
                .max_file_size(10_000_000) // 10mb
                .level(log::LevelFilter::Debug)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            log::info!("Starting app...");

            if let Some(main) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                main.on_window_event(move |event| {
                    if let tauri::WindowEvent::Destroyed = event {
                        thumbnails::renderer::close_thumbnail_renderer(&handle);
                    }
                });
            }

            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                window.with_webview(|webview| {
                    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
                    use windows_core::Interface;

                    let result = (|| -> windows_core::Result<()> {
                        unsafe {
                            let settings = webview.controller().CoreWebView2()?.Settings()?;
                            settings.cast::<ICoreWebView2Settings3>()?
                                .SetAreBrowserAcceleratorKeysEnabled(false)?;
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        log::warn!("Failed to disable browser shortcuts: {error}");
                    }
                })?;
            }

            let app_handle = app.app_handle();

            let mut config = BD2Config::new(app_handle.clone());
            config.load_config();

            let profiles_dir: PathBuf = get_default_profiles_dir(app_handle, false);
            // let temp_dir = get_temp_dir();

            let staging_dir = match &config.staging_directory {
                Some(path) => PathBuf::from(path),
                None => {
                    let staging_dir = get_default_staging_dir();

                    config
                        .update_config(PartialAppConfig {
                            staging_directory: Some(staging_dir.to_string_lossy().to_string()),
                            ..Default::default()
                        })
                        .unwrap_or_else(|e| {
                            panic!(
                                "Failed to save config to {}: {e}",
                                get_config_file_path().display()
                            )
                        });

                    staging_dir
                }
            };

            // ensure_dir_exists(&temp_dir).expect("Failed to create temp directory");
            ensure_dir_exists(&profiles_dir).unwrap_or_else(|e| {
                panic!("Failed to create profiles folder {}: {e}", profiles_dir.display())
            });
            if let Err(e) = ensure_dir_exists(&staging_dir) {
                warn!("Failed to create mods folder {}: {e}", staging_dir.display());
            }

            let profile_manager: ProfileManager = ProfileManager::new(profiles_dir);

            let metadata_path = app_handle
                .path()
                .app_data_dir()
                .expect("Failed to resolve AppData dir")
                .join("mod_metadata.json");
            let metadata_store = ModMetadataStore::new(metadata_path);

            let mut mod_manager: BD2ModManager =
                BD2ModManager::new(profile_manager, metadata_store);

            mod_manager
                .load_profiles()
                .expect("failed to load profiles");

            let app_state: AppState = AppState {
                mod_manager: Arc::new(Mutex::new(mod_manager)),
                config: Arc::new(Mutex::new(config)),
            };

            #[cfg(not(dev))]
            {
                let bundled_assets: std::collections::HashSet<String> = app
                    .asset_resolver()
                    .iter()
                    .map(|(path, _)| path.to_string())
                    .collect();

                app.manage(BundledAssets(bundled_assets));
            }

            app.manage(app_state);
            app.manage(PendingUpdate(std::sync::Mutex::new(None)));
            app.manage(previewer::commands::PreviewQueue::default());
            app.manage(supporter::status::SupporterState(std::sync::Mutex::new(
                supporter::status::load_supporter_status(&app_handle)
            )));

            previewer::loader::choose_preview(&app_handle);

            // move data to appdata
            data::move_data_to_appdata(&app_handle).expect("Failed to move data to appdata");

            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<supporter::status::SupporterState>();
                if let Err(err) = supporter::commands::refresh_supporter_status(&handle, &state).await {
                    warn!("supporter check failed: {err}");
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // mods
            mods::commands::discover_mods,
            mods::commands::get_mods,
            mods::commands::enable_mods,
            mods::commands::disable_mods,
            mods::commands::restore_enabled_mods_from_game,
            mods::commands::delete_mods,
            mods::commands::rename_mod,
            mods::commands::set_mod_author,
            mods::commands::install_mod,
            mods::commands::restore_mod_backup,
            mods::commands::sync_mods,
            mods::commands::unsync_mods,
            mods::commands::is_sync_needed,
            mods::commands::has_synced_mods,
            mods::commands::get_old_spine_mods,
            mods::commands::convert_old_spine_mods,
            mods::commands::preview_mods,
            thumbnails::plan::get_mod_thumbnail,
            thumbnails::cache::find_or_save_thumbnail,
            thumbnails::cache::delete_unused_thumbnails,
            thumbnails::renderer::start_thumbnail_renderer,
            thumbnails::renderer::stop_thumbnail_renderer,
            // profiles
            profiles::commands::get_profiles,
            profiles::commands::switch_profile,
            profiles::commands::edit_profile,
            profiles::commands::create_profile,
            profiles::commands::delete_profile,
            profiles::commands::clean_missing_mods,
            // config
            config::commands::get_settings,
            config::commands::set_settings,
            // game
            game::commands::locate_game,
            game::commands::validate_game_path,
            game::commands::validate_staging_path,
            game::commands::launch_game,
            game::commands::list_runners,
            game::commands::preview_launch_command,
            game::commands::read_bepinex_log,
            game::commands::run_diagnostics,
            game::commands::fix_winhttp_override,
            game::commands::is_game_running,
            game::commands::get_game_version,
            game::commands::get_game_service,
            game::commands::get_browndustx_version,
            game::commands::get_bepinex_version,
            game::commands::get_configmanager_version,
            game::commands::install_bepinex,
            game::commands::install_browndustx,
            game::commands::install_configmanager,
            game::commands::uninstall_bepinex,
            game::commands::uninstall_browndustx,
            game::commands::uninstall_configmanager,
            game::commands::determine_archive_type,
            game::commands::get_characters,
            // updater
            updater::commands::get_mod_preview_version,
            updater::commands::check_for_app_update,
            #[cfg(not(feature = "portable"))]
            updater::commands::download_app_update,
            #[cfg(not(feature = "portable"))]
            updater::commands::install_app_update,
            updater::commands::check_for_mod_preview_update,
            updater::commands::download_mod_preview,
            updater::commands::check_for_browndustx_update,
            updater::commands::install_browndustx_update,
            updater::commands::update_game_data,
            // migration
            migrate::commands::get_legacy_profiles,
            migrate::commands::import_legacy_profiles,
            migrate::commands::import_legacy_mod_authors,
            // themes
            themes::commands::get_user_themes,
            themes::commands::create_user_theme,
            themes::commands::update_user_theme,
            themes::commands::delete_user_theme,
            // utils
            utils::commands::is_folder,
            utils::commands::path_exists,
            utils::commands::is_portable,
            utils::commands::get_user_locale,
            utils::commands::open_external,
            utils::commands::get_logs_directory,
            utils::commands::get_machine_id,

            supporter::commands::get_supporter_status,
            supporter::commands::check_supporter_status,
            supporter::commands::redeem_supporter_code,

            // previewer v2
            previewer::commands::get_preview_path,
            previewer::commands::open_previewer_window,
            previewer::commands::dock_preview_window,
            previewer::commands::get_preview_mods,
            previewer::commands::get_spine_assets,
            previewer::commands::get_mod_backgrounds,
            previewer::commands::get_preview_mod_state,
            previewer::commands::set_preview_mod_enabled,
            previewer::asset_download::missing_assets,
            previewer::game_backgrounds::get_game_background,
            previewer::game_backgrounds::has_game_backgrounds,
            previewer::game_backgrounds::get_game_background_cache_size,
            previewer::game_backgrounds::clear_game_background_cache,
            previewer::preview_audio::get_dating_audio,
            previewer::preview_audio::get_cutscene_audio,
            previewer::offline_assets::get_offline_assets,
            previewer::offline_assets::download_offline_assets,
            previewer::offline_assets::cancel_offline_download,
            previewer::offline_assets::delete_offline_assets,
            ])
        .run(context)
        .unwrap_or_else(|e| panic!("error while running tauri application: {e}"));
}
