use std::{borrow::Cow, fs, io::Read, path::{Component, Path, PathBuf}, sync::{Mutex, OnceLock}};

use log::warn;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{utils::assets::{AssetKey, AssetsIter, CspHash}, AppHandle, Assets, Runtime};
use walkdir::WalkDir;

use crate::{previewer::manifest::verify_manifest, utils::path::get_previews_dir};

const BUNDLED_PREVIEW_JSON: &str = include_str!("../../../public/preview/version.json");
const BUNDLED_THUMBNAIL_SCENES: &str = include_str!("../../../public/preview/manager-thumbnail-scenes.json");

static ACTIVE_PREVIEW_VERSION: Mutex<Option<Version>> = Mutex::new(None);

static ALL_PREVIEWS_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_preview_version(version: Version) {
    let mut active_version = ACTIVE_PREVIEW_VERSION.lock().unwrap();
    *active_version = Some(version);
}

struct PreviewAssets<R: Runtime> {
    inner: Box<dyn Assets<R>>,
}

struct NoAssets;

impl<R: Runtime> Assets<R> for NoAssets {
    fn get(&self, _key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        None
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }

    fn csp_hashes(&self, _html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

pub fn set_preview_assets<R: Runtime>(context: &mut tauri::Context<R>) {
    let inner = context.set_assets(Box::new(NoAssets));
    context.set_assets(Box::new(PreviewAssets { inner }));
}

impl<R: Runtime> Assets<R> for PreviewAssets<R> {
    fn setup(&self, app: &tauri::App<R>) {
        self.inner.setup(app);
    }

    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        let (Some(root), Some(path)) = (ALL_PREVIEWS_DIR.get(), key.as_ref().strip_prefix("/previews/")) else {
            return self.inner.get(key);
        };
        let relative = Path::new(path);
        if relative.components().any(|part| !matches!(part, Component::Normal(_))) {
            return None;
        }
        fs::read(root.join(relative)).ok().map(Cow::Owned)
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.inner.iter()
    }

    fn csp_hashes(&self, html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        self.inner.csp_hashes(html_path)
    }
}


// it is the version.json not the current preview version
#[derive(Deserialize)]
struct PreviewVersion { version: String }

pub fn find_latest_preview(app_handle: &AppHandle) -> Option<(Version, PathBuf)> {
    let previews_root = get_previews_dir(app_handle)?;

    let mut versions: Vec<(Version, PathBuf)> = fs::read_dir(&previews_root).ok()?
        .flatten()
        .filter_map(|entry| {
            let version = Version::parse(entry.file_name().to_str()?).ok()?;
            Some((version, entry.path()))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));

    let bundled = get_bundled_preview_version();
    let manager = &app_handle.package_info().version;

    versions.into_iter()
        .filter(|(version, _)| *version > bundled)
        .find(|(version, dir)| {
            let valid = is_valid_preview(dir, manager);
            if !valid {
                warn!("Skipping downloaded Preview {version} because it is not valid");
            }
            valid
        })
}

pub fn remove_other_previews(app_handle: &AppHandle, keep: Option<&Path>) {
    let Some(previews_root) = get_previews_dir(app_handle) else { return };
    let Ok(entries) = fs::read_dir(&previews_root) else { return };

    for entry in entries.flatten() {
        let path = entry.path();
        if Some(path.as_path()) == keep {
            continue;
        }

        let result = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        match result {
            Ok(()) => log::info!("Removed old preview {:?}", entry.file_name()),
            Err(error) => warn!("Could not remove old preview {:?}: {error}", entry.file_name()),
        }
    }
}

fn is_valid_preview(dir: &Path, manager: &Version) -> bool {
    if !dir.join("index.html").is_file() {
        return false;
    }

    cfg!(debug_assertions) || verify_signed_preview(dir, manager)
}

fn verify_signed_preview(dir: &Path, manager: &Version) -> bool {
    let Ok(manifest) = fs::read_to_string(dir.join("manifest.json")) else { return false };
    let Ok(signature) = fs::read_to_string(dir.join("manifest.json.sig")) else { return false };
    let manifest = match verify_manifest(&manifest, &signature) {
        Ok(manifest) => manifest,
        Err(error) => {
            warn!("preview {:?} failed verification: {error}", dir.file_name());
            return false;
        }
    };

    if dir.file_name().and_then(|name| name.to_str()) != Some(manifest.version.as_str()) {
        return false;
    }
    if Version::parse(&manifest.min_manager_version).map_or(true, |min| min > *manager) {
        warn!("Preview {} needs BD2ModManager {}, this is {manager}", manifest.version, manifest.min_manager_version);
        return false;
    }

    let mut seen = 0;
    for entry in WalkDir::new(dir).follow_links(false) {
        let Ok(entry) = entry else { return false };
        if entry.file_type().is_dir() {
            continue;
        }
        if !entry.file_type().is_file() {
            return false;
        }

        let Ok(relative) = entry.path().strip_prefix(dir) else { return false };
        let Some(relative) = relative.components().map(|part| part.as_os_str().to_str()).collect::<Option<Vec<_>>>() else { return false };
        let relative = relative.join("/");
        if relative == "manifest.json" || relative == "manifest.json.sig" {
            continue;
        }

        let Some(expected_hash) = manifest.files.get(&relative) else { return false };
        let Ok(mut file) = fs::File::open(entry.path()) else { return false };
        let mut hasher = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let Ok(bytes_read) = file.read(&mut buffer) else { return false };
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }
        if !hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected_hash) {
            return false;
        }
        seen += 1;
    }

    seen == manifest.files.len()
}

pub fn get_bundled_preview_version() -> Version {
    let data: PreviewVersion = serde_json::from_str(BUNDLED_PREVIEW_JSON)
        .expect("public/preview/version.json is not valid JSON");
    Version::parse(&data.version)
        .expect("public/preview/version.json has an invalid version")
}

pub fn get_current_preview_version() -> Version {
    ACTIVE_PREVIEW_VERSION.lock().unwrap().clone().unwrap_or_else(get_bundled_preview_version)
}

pub fn choose_preview(app_handle: &AppHandle) {
    if let Some(dir) = get_previews_dir(app_handle) {
        let _ = ALL_PREVIEWS_DIR.set(dir);
    }

    let found = find_latest_preview(app_handle);
    remove_other_previews(app_handle, found.as_ref().map(|(_, dir)| dir.as_path()));

    let bundled = get_bundled_preview_version();
    match &found {
        Some((version, _)) if tauri::is_dev() => log::info!("Using bundled Preview {bundled}, dev builds ignore the downloaded Preview {version}"),
        Some((version, _)) => log::info!("Using downloaded Preview {version}, bundled is {bundled}"),
        None => log::info!("Using bundled Preview {bundled}"),
    }

    if let Some((version, _)) = found {
        set_preview_version(version);
    }
}

fn active_download() -> Option<Version> {
    if tauri::is_dev() { return None; }
    ACTIVE_PREVIEW_VERSION.lock().unwrap().clone()
}

fn preview_path(download: Option<&Version>) -> String {
    match download {
        Some(version) => format!("previews/{version}/index.html"),
        None => "preview/index.html".into(),
    }
}

pub fn get_preview_path() -> String {
    preview_path(active_download().as_ref())
}

// first preview version that keeps the thumbnail frames inside its cutscene files
const THUMBNAIL_PREVIEW_VERSION: Version = Version::new(1, 3, 0);

pub struct ThumbnailPreview {
    pub path: String,
    pub version: Version,
    // text of its manager-thumbnail-scenes.json: revision and thumbnail frame count of each cutscene
    pub scenes: String,
}

// the preview that renders thumbnails.
// downloaded previews older than 1.3.0 don't have the thumbnail frames, so use the bundled one
pub fn thumbnail_preview() -> ThumbnailPreview {
    if let Some(version) = active_download().filter(|version| *version >= THUMBNAIL_PREVIEW_VERSION) {
        let scenes = ALL_PREVIEWS_DIR
            .get()
            .and_then(|dir| fs::read_to_string(dir.join(version.to_string()).join("manager-thumbnail-scenes.json")).ok());

        if let Some(scenes) = scenes {
            return ThumbnailPreview { path: preview_path(Some(&version)), version, scenes };
        }
    }

    ThumbnailPreview {
        path: preview_path(None),
        version: get_bundled_preview_version(),
        scenes: BUNDLED_THUMBNAIL_SCENES.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_preview_version_is_valid() {
        super::get_bundled_preview_version();
    }
}
