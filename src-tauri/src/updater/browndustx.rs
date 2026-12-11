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
    utils::{commands::get_machine_id, misc::compare_versions},
};

const LATEST_URL: &str = "https://bd2mm.seladonia.cyou/v2/browndustx/latest";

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
    if let Some(installed_version) = installed_version {
        if compare_versions(&build.version, &installed_version) != std::cmp::Ordering::Greater {
            return Ok(None);
        }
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
    version: &str,
    on_event: Channel<BrownDustXDownloadEvent>,
) -> Result<Option<String>, AppError> {
    let _install = installer::INSTALL_LOCK.lock().await;

    if installer::is_game_running(game_path) {
        return Err(unknown("close the game before installing BrownDustX"));
    }

    let Some(build) = check_for_update(app_handle, supporter_state, game_path).await? else {
        return Ok(None);
    };

    if build.version != version {
        return Err(unknown(format!("BrownDustX v{} is available now, check for updates again", build.version)));
    }

    let download_dir = tempfile::Builder::new()
        .prefix("bd2mm-browndustx-")
        .tempdir()
        .map_err(|error| unknown(format!("could not create a temporary folder: {error}")))?;
    let zip_path = download_dir.path().join("BrownDustX.zip");

    let mut result = download_zip(app_handle, supporter_state, &build, &zip_path, &on_event).await;
    if result.is_ok() {
        result = installer::install_browndustx_plugin_from_archive(app_handle, game_path, zip_path.clone())
            .await
            .map_err(|error| unknown(format!("could not install BrownDustX: {error}")));
    }

    drop(download_dir);
    result?;

    info!("BrownDustX {} installed", build.version);
    Ok(Some(build.version))
}
