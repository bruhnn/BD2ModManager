use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tauri::Manager;

use super::{
    find::{find_thumbnail, ThumbnailSource},
    only_from,
};
use crate::{
    mods::BD2ModType,
    previewer::loader::thumbnail_preview,
    AppState,
};

#[derive(Serialize)]
pub struct ThumbnailPlan {
    key: String,
    preview: String,
    // the game asset the mod replaces, from its .modfile, e.g. "char003701"
    asset: Option<String>,
    source: ThumbnailSource,
    cutscene: Option<Cutscene>,
    dating: Option<String>,
}

#[derive(Serialize)]
pub struct Cutscene {
    id: String,
    asset: String,
    parts: BTreeMap<String, ThumbnailSource>,
    // revision of the timeline the preview will use, None if it has none
    timeline: Option<u64>,
    // how many thumbnail frames that timeline has (0, 1 or 2)
    frames: usize,
}

// one entry of the preview's manager-thumbnail-scenes.json
#[derive(Deserialize)]
struct SceneInfo {
    revision: u64,
    #[serde(default)]
    frames: usize,
}

// the parts of a source that change how its thumbnail looks. Full paths are left
// out so moving the mods folder keeps the thumbnails
fn source_key(source: &ThumbnailSource) -> serde_json::Value {
    match source {
        ThumbnailSource::Image { revision, .. } => json!(["image", revision]),
        ThumbnailSource::Spine {
            pages,
            version,
            revision,
            ..
        } => json!(["spine", version, revision, pages.keys().collect::<Vec<_>>()]),
    }
}

// two mods with the same file names, sizes and dates must not share a thumbnail,
// so the key also has the name of the mod and of each cutscene part's mod
fn plan_key(
    preview_version: &str,
    mod_name: &str,
    source: &ThumbnailSource,
    cutscene: Option<&Cutscene>,
    part_mods: &BTreeMap<String, String>,
    dating: Option<&String>,
) -> String {
    let cutscene = cutscene.map(|cutscene| {
        let parts: BTreeMap<_, _> = cutscene
            .parts
            .iter()
            .map(|(asset, part)| (asset, json!([part_mods.get(asset), source_key(part)])))
            .collect();

        json!([cutscene.id, cutscene.asset, cutscene.timeline, parts])
    });

    let key = json!([preview_version, mod_name, source_key(source), cutscene, dating]);
    format!("{:x}", Sha256::digest(key.to_string()))
}

fn is_cutscene(mod_type: &Option<BD2ModType>) -> bool {
    matches!(mod_type, Some(BD2ModType::Cutscene { .. }))
}

// the timeline the preview downloaded and saved, if any
fn downloaded_timeline(app: &tauri::AppHandle, id: &str) -> Option<SceneInfo> {
    let path = app
        .path()
        .app_data_dir()
        .ok()?
        .join("cutscenes")
        .join(format!("{id}.json"));

    let text = fs::read_to_string(path).ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;

    let revision = data.get("revision")?.as_u64()?;
    let thumbnails = data.get("thumbnails");

    let mut frames = 0;
    if thumbnails.and_then(|value| value.get("version")).and_then(|value| value.as_u64()) == Some(1) {
        frames = thumbnails
            .and_then(|value| value.get("frames"))
            .and_then(|value| value.as_array())
            .map_or(0, |list| list.len());
    }

    Some(SceneInfo { revision, frames })
}

// same choice as the preview: the downloaded timeline is used only when it is newer
// than the one bundled with the preview
fn pick_timeline(bundled: Option<SceneInfo>, downloaded: Option<SceneInfo>) -> Option<SceneInfo> {
    match (bundled, downloaded) {
        (Some(bundled), Some(downloaded)) if downloaded.revision > bundled.revision => Some(downloaded),
        (Some(bundled), _) => Some(bundled),
        (None, downloaded) => downloaded,
    }
}

fn find_parts(companions: Vec<(String, PathBuf)>) -> Option<BTreeMap<String, ThumbnailSource>> {
    let mut parts = BTreeMap::new();

    for (name, path) in companions {
        if parts.contains_key(&name) {
            return None;
        }

        let part = find_thumbnail(&path, false)?;
        parts.insert(name, part);
    }

    Some(parts)
}

fn allow_files(
    app: &tauri::AppHandle,
    source: &ThumbnailSource,
    cutscene: Option<&Cutscene>,
) -> Result<(), String> {
    let scope = app.asset_protocol_scope();

    let parts = cutscene
        .into_iter()
        .flat_map(|cutscene| cutscene.parts.values());

    for thumbnail in std::iter::once(source).chain(parts) {
        for path in thumbnail.files() {
            scope.allow_file(path).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn get_mod_thumbnail(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    mod_name: String,
) -> Result<Option<ThumbnailPlan>, String> {
    only_from(&webview, "main")?;

    let (item, companions, part_mods) = {
        let manager = state.mod_manager.lock().map_err(|e| e.to_string())?;

        let Some(item) = manager.get_mod_by_name(&mod_name) else {
            return Ok(None);
        };

        let mut companions = Vec::new();
        let mut part_mods = BTreeMap::new();

        for other in manager.cached_mods.values() {
            let is_part = is_cutscene(&item.mod_type)
                && other.enabled
                && other.mod_type == item.mod_type
                && other.asset != item.asset;

            if !is_part {
                continue;
            }

            let Some(asset) = &other.asset else {
                continue;
            };

            companions.push((asset.clone(), other.path.clone()));
            part_mods.insert(asset.clone(), other.name.clone());
        }

        (item, companions, part_mods)
    };

    tauri::async_runtime::spawn_blocking(move || {
        // a picture in the mod folder is shown as it is, for every mod type
        let source = find_thumbnail(&item.path, true);

        let Some(source) = source else {
            return Ok(None);
        };

        let dating = match &item.mod_type {
            Some(BD2ModType::Dating { real_id, .. }) => Some(format!("illust_dating{real_id}")),
            _ => None,
        };

        let preview = thumbnail_preview();
        let mut cutscene = None;

        if let (ThumbnailSource::Spine { .. }, Some(BD2ModType::Cutscene { id }), Some(asset)) =
            (&source, item.mod_type, item.asset.clone())
        {
            let Some(parts) = find_parts(companions) else {
                return Ok(None);
            };

            let mut scenes: HashMap<String, SceneInfo> = serde_json::from_str(&preview.scenes).unwrap_or_default();
            let timeline = pick_timeline(scenes.remove(&id), downloaded_timeline(&app, &id));

            cutscene = Some(Cutscene {
                id,
                asset,
                parts,
                timeline: timeline.as_ref().map(|scene| scene.revision),
                frames: timeline.map_or(0, |scene| scene.frames),
            });
        }

        allow_files(&app, &source, cutscene.as_ref())?;

        let key = plan_key(
            &preview.version.to_string(),
            &item.name,
            &source,
            cutscene.as_ref(),
            &part_mods,
            dating.as_ref(),
        );

        Ok(Some(ThumbnailPlan {
            key,
            preview: preview.path,
            asset: item.asset,
            source,
            cutscene,
            dating,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}
