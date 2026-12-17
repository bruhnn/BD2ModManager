use log::{debug, info, warn};
use semver::Version;
use serde::Serialize;
use tauri::{ipc::Channel, Manager};

use crate::updater::commands::{GameDataDownloadProgress, GameDataEvent};

#[derive(Debug, thiserror::Error)]
pub enum GameDataUpdateError {
    #[error("failed to check for game data updates: {0}")]
    CheckFailed(String),
    #[error("failed to download game data: {0}")]
    DownloadFailed(String),
    #[error("failed to save game data: {0}")]
    SaveFailed(String),
    #[error("invalid game data: {0}")]
    InvalidData(String),
}

impl Serialize for GameDataUpdateError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

const CHARACTERS_URL: &str = "https://raw.githubusercontent.com/bruhnn/BD2ModManager/refs/heads/main/src-tauri/data/characters.json";
const CHARACTER_IMAGES_BASE_URL: &str = "https://raw.githubusercontent.com/bruhnn/BD2ModManager/refs/heads/main/public/characters/";
const CHARACTER_IMAGE_FOLDERS: [(&str, &str); 3] = [
    ("standing", "webp"),
    ("heads", "png"),
    ("portraits", "webp"),
];

async fn fetch_latest_characters_data() -> Result<(String, serde_json::Value), GameDataUpdateError>
{
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| GameDataUpdateError::CheckFailed(e.to_string()))?;

    let json = client
        .get(CHARACTERS_URL)
        .send()
        .await
        .map_err(|e| GameDataUpdateError::CheckFailed(e.to_string()))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| GameDataUpdateError::InvalidData(e.to_string()))?;

    let version = json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("0.0.0")
        .to_string();

    Ok((version, json))
}

fn get_local_characters_version(app_handle: &tauri::AppHandle) -> Option<String> {
    let path = app_handle
        .path()
        .app_data_dir()
        .ok()?
        .join("characters.json");
    let data = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&data).ok()?;
    json.get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

async fn download_missing_assets(
    app_handle: &tauri::AppHandle,
    characters: &serde_json::Value,
    on_event: &Channel<GameDataEvent>
) -> Result<bool, GameDataUpdateError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| GameDataUpdateError::DownloadFailed(e.to_string()))?;

    let assets_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| GameDataUpdateError::SaveFailed(e.to_string()))?
        .join("assets");

    for (folder, _) in CHARACTER_IMAGE_FOLDERS {
        tokio::fs::create_dir_all(assets_dir.join(folder))
            .await
            .map_err(|e| GameDataUpdateError::SaveFailed(e.to_string()))?;
    }

    let bundled_assets: std::collections::HashSet<String> = app_handle
        .asset_resolver()
        .iter()
        .map(|(path, _)| path.to_string())
        .collect();

    let character_list = characters["characters"].as_array().ok_or_else(|| {
        GameDataUpdateError::InvalidData("characters must be an array".to_string())
    })?;

    let mut missing_images = Vec::new();

    for character in character_list {
        // Costumes with several ids keep their images under the first one.
        let id = match character["id"].as_array() {
            Some(ids) => ids.first().and_then(|id| id.as_str()),
            None => character["id"].as_str(),
        };
        let Some(id) = id else {
            continue;
        };

        for (folder, extension) in CHARACTER_IMAGE_FOLDERS {
            let file_name = format!("{id}.{extension}");
            let is_bundled = bundled_assets.contains(&format!("/characters/{folder}/{file_name}"));
            let is_downloaded = assets_dir.join(folder).join(&file_name).exists();

            if !is_bundled && !is_downloaded {
                missing_images.push((id.to_string(), folder, file_name));
            }
        }
    }

    let total = missing_images.len();

    if total == 0 {
        info!("No character assets found to download");
        return Ok(false);
    }

    info!("Found {total} missing character assets, downloading...");

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "char_assets".to_string(),
        percentage: 0,
        label: "downloading_assets".to_string(),
        download: Some(GameDataDownloadProgress {
            percentage: Some(0),
            current: Some(0),
            total: Some(total as u32),
        }),
    });

    let mut current = 0;
    let mut downloaded = false;

    for (character_id, folder, file_name) in missing_images.iter() {
        debug!("Downloading missing character image {folder}/{file_name}");

        let url = format!("{CHARACTER_IMAGES_BASE_URL}{folder}/{file_name}");
        let response = client.get(&url).send().await.map_err(|e| {
            GameDataUpdateError::DownloadFailed(format!("{folder} image for {character_id}: {e}"))
        })?;

        if response.status().is_success() {
            let bytes = response.bytes().await.map_err(|e| {
                GameDataUpdateError::DownloadFailed(format!(
                    "{folder} image for {character_id}: {e}"
                ))
            })?;

            tokio::fs::write(assets_dir.join(folder).join(file_name), &bytes)
                .await
                .map_err(|e| {
                    GameDataUpdateError::SaveFailed(format!(
                        "{folder} image for {character_id}: {e}"
                    ))
                })?;
            downloaded = true;
        } else {
            warn!("Character image not found for {character_id} at URL: {url}");
        }

        current += 1;
        let percentage = (current as f32 / total as f32 * 100.0) as u8;

        let _ = on_event.send(GameDataEvent::Updating {
            resource: "char_assets".to_string(),
            percentage,
            label: character_id.clone(),
            download: Some(GameDataDownloadProgress {
                percentage: Some(percentage),
                current: Some(current as u32),
                total: Some(total as u32),
            }),
        });
    }

    Ok(downloaded)
}

pub async fn update_characters(
    app_handle: tauri::AppHandle,
    on_event: Channel<GameDataEvent>,
) -> Result<bool, GameDataUpdateError> {
    let _ = on_event.send(GameDataEvent::Started);

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "characters".to_string(),
        percentage: 0,
        label: "request_github".to_string(),
        download: None,
    });

    let (latest_version_str, latest_characters) = fetch_latest_characters_data().await?;

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "characters".to_string(),
        percentage: 5,
        label: "got_characters".to_string(),
        download: None,
    });

    let latest_version = Version::parse(&latest_version_str)
        .map_err(|e| GameDataUpdateError::InvalidData(format!("invalid latest version: {e}")))?;

    info!("Latest characters version: {latest_version}");

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "characters".to_string(),
        percentage: 10,
        label: "checking_version".to_string(),
        download: None,
    });

    if let Some(local_str) = get_local_characters_version(&app_handle) {
        let local_version = Version::parse(&local_str)
            .map_err(|e| GameDataUpdateError::InvalidData(format!("invalid local version: {e}")))?;

        debug!("Local characters version: {local_version}");

        if local_version >= latest_version {
            info!("Characters data is up to date (version {local_version})");
            info!("Checking for missing character assets...");

            let _ = on_event.send(GameDataEvent::Updated {
                resource: "characters".to_string(),
                label: "already_uptodate".to_string()
            });

            let local_characters: serde_json::Value = std::fs::read_to_string(
                app_handle
                    .path()
                    .app_data_dir()
                    .map_err(|e| GameDataUpdateError::SaveFailed(e.to_string()))?
                    .join("characters.json"),
            )
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(latest_characters.clone());

            let _ = on_event.send(GameDataEvent::Updating {
                resource: "char_assets".to_string(),
                percentage: 0,
                label: "checking_assets".to_string(),
                download: None,
            });

            let updated = download_missing_assets(&app_handle, &local_characters, &on_event).await?;

            info!("All character assets are present");

            let _ = on_event.send(GameDataEvent::Updated {
                resource: "char_assets".to_string(),
                label: "assets_updated".to_string()
            });

            let _ = on_event.send(GameDataEvent::Finished);

            return Ok(updated);
        }

        info!("Updating characters: {local_version} -> {latest_version}");
    } else {
        warn!("No local characters data found, will use latest version {latest_version}");
    }

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "characters".to_string(),
        percentage: 15,
        label: "saving_characters".to_string(),
        download: None,
    });

    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| GameDataUpdateError::SaveFailed(e.to_string()))?;

    let characters_path = app_dir.join("characters.json");

    let characters_json = serde_json::to_string_pretty(&latest_characters)
        .map_err(|e| GameDataUpdateError::InvalidData(e.to_string()))?;

    std::fs::write(&characters_path, characters_json)
        .map_err(|e| GameDataUpdateError::SaveFailed(format!("characters.json: {e}")))?;

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "characters".to_string(),
        percentage: 100,
        label: "characters_updated".to_string(),
        download: None,
    });

    info!("Characters data updated to version {latest_version}, downloading missing assets...");

    let _ = on_event.send(GameDataEvent::Updating {
        resource: "char_assets".to_string(),
        percentage: 0,
        label: "checking_assets".to_string(),
        download: None,
    });

    download_missing_assets(&app_handle, &latest_characters, &on_event).await?;

    info!("All character assets are present");

    let _ = on_event.send(GameDataEvent::Updated {
        resource: "char_assets".to_string(),
        label: "assets_updated".to_string(),
    });

    let _ = on_event.send(GameDataEvent::Updated {
        resource: "characters".to_string(),
        label: "characters_updated".to_string(),
    });

    let _ = on_event.send(GameDataEvent::Finished);

    Ok(true)
}