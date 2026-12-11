use std::path::{Path, PathBuf};

use log::info;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, ipc::Channel};
use tokio::io::AsyncWriteExt;

use crate::{
    errors::AppError,
    game::{game::{get_browndustx_version, get_game_version}, installer},
    supporter::status::SupporterState,
    utils::commands::get_machine_id,
};

const LATEST_URL: &str = "https://bd2mm.seladonia.cyou/v2/browndustx/latest";

static BROWNDUSTX_INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrownDustXBuild {
    pub version: String,
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

#[derive(Serialize)]
#[serde(tag = "event", content = "data", rename_all_fields = "camelCase")]
pub enum BrownDustXDownloadEvent {
    Started { total_size: Option<u64> },
    Progress { chunk_length: usize },
}

fn unknown(message: impl Into<String>) -> AppError {
    AppError::Unknown(message.into())
}

fn http_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| unknown(error.to_string()))
}

fn authorized_request(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    url: &str,
) -> Result<reqwest::RequestBuilder, AppError> {
    let machine_id = get_machine_id()?;
    let token = supporter_state.0.lock().unwrap().token.clone();

    let mut request = http_client()?
        .get(url)
        .header("X-Machine-ID", &machine_id)
        .header("X-Manager-Version", app_handle.package_info().version.to_string());

    if let Some(token) = &token {
        request = request.bearer_auth(token);
    }

    Ok(request)
}

pub async fn check_for_update(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    game_path: &PathBuf,
) -> Result<Option<BrownDustXBuild>, AppError> {
    let Some(game_version) = get_game_version(game_path) else {
        return Ok(None);
    };

    let response = authorized_request(app_handle, supporter_state, LATEST_URL)?
        .query(&[("game", &game_version)])
        .send()
        .await
        .map_err(|error| unknown(format!("BrownDustX check failed: {error}")))?;

    if response.status() == StatusCode::FORBIDDEN || response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }

    let build = response
        .error_for_status()
        .map_err(|error| unknown(format!("BrownDustX check failed: {error}")))?
        .json::<BrownDustXBuild>()
        .await
        .map_err(|error| unknown(format!("BrownDustX check failed: {error}")))?;

    let installed_version = get_browndustx_version(app_handle, game_path).and_then(|result| result.version);
    if installed_version.as_deref() == Some(build.version.as_str()) {
        return Ok(None);
    }

    Ok(Some(build))
}

async fn download_zip(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    build: &BrownDustXBuild,
    path: &Path,
    on_event: &Channel<BrownDustXDownloadEvent>,
) -> Result<(), AppError> {
    let mut response = authorized_request(app_handle, supporter_state, &build.url)?
        .send()
        .await
        .map_err(|error| unknown(format!("BrownDustX download failed: {error}")))?
        .error_for_status()
        .map_err(|error| unknown(format!("BrownDustX download failed: {error}")))?;

    let _ = on_event.send(BrownDustXDownloadEvent::Started { total_size: Some(build.size) });

    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|error| unknown(format!("could not create {}: {error}", path.display())))?;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| unknown(format!("BrownDustX download failed: {error}")))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|error| unknown(format!("could not write {}: {error}", path.display())))?;
        let _ = on_event.send(BrownDustXDownloadEvent::Progress { chunk_length: chunk.len() });
    }

    file.flush()
        .await
        .map_err(|error| unknown(format!("could not write {}: {error}", path.display())))?;
    drop(file);

    let bytes = tokio::fs::read(path)
        .await
        .map_err(|error| unknown(format!("could not read {}: {error}", path.display())))?;
    if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(&build.sha256) {
        return Err(unknown("the downloaded BrownDustX does not match its hash"));
    }

    Ok(())
}

pub async fn install_update(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    game_path: &PathBuf,
    on_event: Channel<BrownDustXDownloadEvent>,
) -> Result<Option<String>, AppError> {
    let _install = BROWNDUSTX_INSTALL.lock().await;

    let Some(build) = check_for_update(app_handle, supporter_state, game_path).await? else {
        return Ok(None);
    };

    let zip_path = std::env::temp_dir().join(format!("BrownDustX-{}.zip", build.version));
    let downloaded = download_zip(app_handle, supporter_state, &build, &zip_path, &on_event).await;
    if let Err(error) = downloaded {
        let _ = tokio::fs::remove_file(&zip_path).await;
        return Err(error);
    }

    if get_browndustx_version(app_handle, game_path).is_some_and(|result| result.version.is_some()) {
        installer::uninstall_browndustx_plugin(app_handle, game_path)
            .await
            .map_err(|error| unknown(format!("could not remove the old BrownDustX: {error}")))?;
    }

    let installed = installer::install_browndustx_plugin_from_archive(app_handle, game_path, zip_path.clone()).await;
    let _ = tokio::fs::remove_file(&zip_path).await;
    installed.map_err(|error| unknown(format!("could not install BrownDustX: {error}")))?;

    info!("BrownDustX {} installed", build.version);
    Ok(Some(build.version))
}
