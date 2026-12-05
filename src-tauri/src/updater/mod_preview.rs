use std::{fs, io::Read, path::Path};

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, ipc::Channel};
use tokio::io::AsyncWriteExt;

use crate::{errors::AppError, previewer::{loader::{get_current_preview_version, set_preview_version}, manifest::{PreviewManifest, verify_manifest}}, supporter::status::SupporterState, utils::{commands::get_machine_id, path::get_previews_dir}};

const RELEASES_URL: &str = "https://shy-waterfall-2797.bruhnn.workers.dev/v2/preview";
// const DOWNLOAD_URL : &str = "https://shy-waterfall-2797.bruhnn.workers.dev/v2/preview/1.7.0/preview.zip";

// lock to avoid downloading it again when a download is happenning
static MOD_PREVIEW_DOWNLOAD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize, Serialize, Clone)]
pub struct PreviewMetadata {
    pub version: String,
    pub url: String,
    pub channel: String,
    pub manifest: String,
    pub signature: String
}

impl PreviewMetadata {
    /// The manifest, after checking its signature. Nothing in it can be trusted before this
    pub fn verified_manifest(&self) -> Result<PreviewManifest, AppError> {
        let manifest = verify_manifest(&self.manifest, &self.signature).map_err(AppError::Unknown)?;
        if manifest.version != self.version {
            return Err(AppError::Unknown(format!(
                "preview manifest is for {} but the server offered {}", manifest.version, self.version
            )));
        }
        Ok(manifest)
    }
}

// only to front
#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PreviewMetadataInfo {
    pub current_version: String,
    pub version_available: String,
    pub channel: String,
}

#[derive(Serialize)]
#[serde(tag = "event", content = "data", rename_all_fields = "camelCase")]
pub enum ModPreviewDownloadEvent {
    Started {
        total_size: Option<u64>,
        version_available: String,
    },
    Progress { chunk_length: usize },
    Finished,
}

async fn get_preview_latest_version(app_handle: &AppHandle, supporter_state: &SupporterState) -> Result<PreviewMetadata, AppError> {
    let machine_id = get_machine_id()?;
    let token: Option<_> = supporter_state.0.lock().unwrap().token.clone();

    let client=  reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build().map_err(|err| AppError::Unknown(err.to_string()))?; // add from

    let mut request = client
        .get(format!("{RELEASES_URL}/latest"))
        .header("X-Machine-ID", &machine_id)
        .header("X-Manager-Version", app_handle.package_info().version.to_string());// .map_err(|err| AppError::Unknown(err.to_string()))?;

    if let Some(token) = &token {
        request = request.bearer_auth(token);
    }

    let response = request.send().await.map_err(|err| AppError::Unknown(err.to_string()))?;

    if !response.status().is_success()  {
        return Err(AppError::Unknown("failed to check for mod preview updates".to_string()));
    }

    let latest_version = response.json::<PreviewMetadata>().await.map_err(|err| AppError::Unknown(err.to_string()))?;

    Ok(latest_version)
}

pub async fn check_for_update(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
) -> Result<Option<(PreviewMetadata, PreviewMetadataInfo)>, AppError> {
    let current_preview_version = get_current_preview_version();

    let latest_preview = get_preview_latest_version(app_handle, supporter_state).await?;

    // The minimum manager version is only trustworthy once the signature is checked
    let manifest = latest_preview.verified_manifest()?;
    let min_manager_version = Version::parse(&manifest.min_manager_version).map_err(|error| unknown(error.to_string()))?;
    let manager_version = &app_handle.package_info().version;

    let newer = Version::parse(&manifest.version).is_ok_and(|latest| latest > current_preview_version);
    let compatible = min_manager_version <= *manager_version;
    let update_available = newer && compatible;

    log::info!(
        "[check_for_update] Preview: installed {current_preview_version}, latest {} ({}){}",
        manifest.version,
        latest_preview.channel,
        match (newer, compatible) {
            (true, true) => ", update available".to_string(),
            (true, false) => format!(", needs BD2ModManager {min_manager_version} or newer, skipping"),
            _ => String::new(),
        },
    );

    Ok(update_available.then(|| {
        let info = PreviewMetadataInfo {
            current_version: current_preview_version.to_string(),
            version_available: latest_preview.version.clone(),
            channel: latest_preview.channel.clone(),
        };
        (latest_preview, info)
    }))
}

fn unknown(message: impl Into<String>) -> AppError {
    AppError::Unknown(message.into())
}

async fn zip_matches(path: &Path, expected_sha256: &str) -> Result<bool, AppError> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected_sha256)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(unknown(format!("could not read {}: {error}", path.display()))),
    }
}

async fn download_zip(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    preview: &PreviewMetadata,
    path: &Path,
    expected_sha256: &str,
    on_event: &Channel<ModPreviewDownloadEvent>,
) -> Result<(), AppError> {
    let machine_id = get_machine_id()?;
    let token = supporter_state.0.lock().unwrap().token.clone();

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| unknown(error.to_string()))?;

    let mut request = client
        .get(&preview.url)
        .header("X-Machine-ID", &machine_id)
        .header("X-Manager-Version", app_handle.package_info().version.to_string());
    if let Some(token) = &token {
        request = request.bearer_auth(token);
    }

    let mut response = request
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|error| unknown(format!("preview download failed: {error}")))?;

    let _ = on_event.send(ModPreviewDownloadEvent::Started {
        total_size: response.content_length(),
        version_available: preview.version.clone(),
    });

    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|error| unknown(format!("could not create {}: {error}", path.display())))?;
    let mut hash = Sha256::new();

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| unknown(format!("preview download failed: {error}")))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|error| unknown(format!("could not write {}: {error}", path.display())))?;
        hash.update(&chunk);
        let _ = on_event.send(ModPreviewDownloadEvent::Progress { chunk_length: chunk.len() });
    }

    file.flush()
        .await
        .map_err(|error| unknown(format!("could not write {}: {error}", path.display())))?;
    drop(file);

    if !hex::encode(hash.finalize()).eq_ignore_ascii_case(expected_sha256) {
        let _ = tokio::fs::remove_file(path).await;
        return Err(unknown("the downloaded preview does not match its signed hash"));
    }

    Ok(())
}

fn extract_preview(
    zip_path: &Path,
    staging: &Path,
    manifest: &PreviewManifest,
    manifest_text: &str,
    signature_text: &str,
) -> Result<(), AppError> {
    if staging.exists() {
        fs::remove_dir_all(staging).map_err(|error| unknown(format!("could not clear {}: {error}", staging.display())))?;
    }
    fs::create_dir_all(staging).map_err(|error| unknown(format!("could not create {}: {error}", staging.display())))?;

    let zip = fs::File::open(zip_path).map_err(|error| unknown(format!("could not open {}: {error}", zip_path.display())))?;
    let mut archive = zip::ZipArchive::new(zip).map_err(|error| unknown(format!("invalid preview zip: {error}")))?;

    let mut extracted = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| unknown(format!("invalid preview zip: {error}")))?;
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(unknown("the preview zip contains a symbolic link"));
        }

        let Some(relative) = entry.enclosed_name() else {
            return Err(unknown("the preview zip contains an unsafe path"));
        };
        let name = relative
            .components()
            .map(|part| part.as_os_str().to_str())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| unknown("the preview zip contains a path that is not valid text"))?
            .join("/");
        let Some(expected_hash) = manifest.files.get(&name) else {
            return Err(unknown(format!("the preview zip contains a file not in the manifest: {name}")));
        };

        let output = staging.join(&relative);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|error| unknown(format!("could not create {}: {error}", parent.display())))?;
        }

        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| unknown(format!("could not read {name} from the preview zip: {error}")))?;
        if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected_hash) {
            return Err(unknown(format!("{name} does not match its signed hash")));
        }
        fs::write(&output, &bytes).map_err(|error| unknown(format!("could not write {}: {error}", output.display())))?;
        extracted += 1;
    }

    if extracted != manifest.files.len() {
        return Err(unknown(format!(
            "the preview zip has {extracted} files but the manifest lists {}", manifest.files.len()
        )));
    }

    fs::write(staging.join("manifest.json"), manifest_text).map_err(|error| unknown(format!("could not save the manifest: {error}")))?;
    fs::write(staging.join("manifest.json.sig"), signature_text).map_err(|error| unknown(format!("could not save the signature: {error}")))?;

    Ok(())
}

pub async fn download_update(
    app_handle: &AppHandle,
    supporter_state: &SupporterState,
    on_event: Channel<ModPreviewDownloadEvent>,
    preview_metadata: PreviewMetadata,
) -> Result<(), AppError> {
    let _download = MOD_PREVIEW_DOWNLOAD.lock().await;

    let manifest = preview_metadata.verified_manifest()?;

    let previews_root = get_previews_dir(app_handle).ok_or_else(|| unknown("could not resolve the preview folder"))?;
    tokio::fs::create_dir_all(&previews_root)
        .await
        .map_err(|error| unknown(format!("could not create {}: {error}", previews_root.display())))?;

    let preview_path = previews_root.join(&manifest.version);
    let staging = previews_root.join(format!("{}.extracting", manifest.version));
    let download_path = previews_root.join(format!("preview-{}.zip.download", manifest.version));

    if !zip_matches(&download_path, &manifest.zip_sha256).await? {
        download_zip(app_handle, supporter_state, &preview_metadata, &download_path, &manifest.zip_sha256, &on_event).await?;
    }
    let _ = on_event.send(ModPreviewDownloadEvent::Finished);

    let extract_result = {
        let (zip_path, staging, manifest) = (download_path.clone(), staging.clone(), manifest.clone());
        let (manifest_text, signature_text) = (preview_metadata.manifest.clone(), preview_metadata.signature.clone());
        tauri::async_runtime::spawn_blocking(move || {
            extract_preview(&zip_path, &staging, &manifest, &manifest_text, &signature_text)
        })
        .await
        .map_err(|error| unknown(format!("preview extraction stopped: {error}")))?
    };
    if let Err(error) = extract_result {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(error);
    }

    if preview_path.exists() {
        tokio::fs::remove_dir_all(&preview_path)
            .await
            .map_err(|error| unknown(format!("could not replace {}: {error}", preview_path.display())))?;
    }
    tokio::fs::rename(&staging, &preview_path)
        .await
        .map_err(|error| unknown(format!("could not install the preview: {error}")))?;
    let _ = tokio::fs::remove_file(&download_path).await;

    if let Ok(version) = Version::parse(&manifest.version) {
        set_preview_version(version);
    }

    log::info!("Preview {} installed, it is used next time mod preview opens", manifest.version);

    Ok(())
}

