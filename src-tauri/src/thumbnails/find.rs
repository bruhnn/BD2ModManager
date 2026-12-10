use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{mods::spine::read_spine_version, utils::files::has_extension};

const PREVIEW_NAMES: &[&str] = &["preview", "screenshot", "screen", "mod", "thumbnail"];
const IMAGE_TYPES: &[&str] = &["png", "webp", "jpg", "jpeg"];

const MAX_ATLAS_SIZE: u64 = 4 * 1024 * 1024;
const MAX_REVISION_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ThumbnailSource {
    Image {
        path: PathBuf,
        revision: String,
    },
    Spine {
        skeleton: PathBuf,
        atlas: PathBuf,
        pages: BTreeMap<String, PathBuf>,
        version: String,
        revision: String,
    },
}

impl ThumbnailSource {
    pub fn files(&self) -> Vec<&PathBuf> {
        match self {
            ThumbnailSource::Image { path, .. } => vec![path],
            ThumbnailSource::Spine {
                skeleton,
                atlas,
                pages,
                ..
            } => [skeleton, atlas]
                .into_iter()
                .chain(pages.values())
                .collect(),
        }
    }
}

fn preview_rank(path: &Path) -> Option<(usize, usize)> {
    let stem = path.file_stem()?.to_str()?;
    let extension = path.extension()?.to_str()?;

    let name_rank = PREVIEW_NAMES
        .iter()
        .position(|name| stem.eq_ignore_ascii_case(name))?;

    let type_rank = IMAGE_TYPES
        .iter()
        .position(|image_type| extension.eq_ignore_ascii_case(image_type))?;

    Some((name_rank, type_rank))
}

pub fn is_preview_name(path: &Path) -> bool {
    preview_rank(path).is_some()
}

pub fn atlas_pages(path: &Path) -> Vec<String> {
    let too_large = fs::metadata(path).map_or(true, |metadata| metadata.len() > MAX_ATLAS_SIZE);
    if too_large {
        return Vec::new();
    }

    let text = fs::read_to_string(path).unwrap_or_default();
    let mut pages = Vec::new();
    let mut block_start = true;

    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if block_start && !line.is_empty() {
            pages.push(line.to_owned());
        }

        block_start = line.is_empty();
    }

    pages
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|file_type| file_type.is_file()))
        .map(|entry| entry.path())
        .collect();

    files.sort();
    files
}

// uses file names, not full paths, so moving the mods folder keeps the thumbnails
fn files_fingerprint(paths: &[&PathBuf]) -> Option<String> {
    let mut hash = Sha256::new();
    let mut bytes = 0;

    for path in paths {
        let metadata = fs::metadata(path).ok()?;

        bytes += metadata.len();
        if bytes > MAX_REVISION_BYTES {
            return None;
        }

        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;

        hash.update(path.file_name()?.as_encoded_bytes());
        hash.update([0]);
        hash.update(metadata.len().to_le_bytes());
        hash.update(modified.as_nanos().to_le_bytes());
    }

    Some(format!("{:x}", hash.finalize()))
}

fn is_atlas_page(path: &Path, atlases: &[(&PathBuf, Vec<String>)]) -> bool {
    let Some(file_name) = path.file_name() else {
        return false;
    };

    atlases
        .iter()
        .flat_map(|(_, pages)| pages)
        .any(|page| file_name.eq_ignore_ascii_case(page.as_str()))
}

fn preview_image<'a>(
    entries: &'a [PathBuf],
    atlases: &[(&PathBuf, Vec<String>)],
) -> Option<&'a PathBuf> {
    let (_, path) = entries
        .iter()
        .filter_map(|path| Some((preview_rank(path)?, path)))
        .filter(|(_, path)| !is_atlas_page(path, atlases))
        .min()?;

    Some(path)
}

fn texture_image(dir: &Path) -> Option<ThumbnailSource> {
    let textures = dir.join("textures");

    let is_link = fs::symlink_metadata(&textures)
        .ok()?
        .file_type()
        .is_symlink();
    if is_link {
        return None;
    }

    let path = files_in(&textures)
        .into_iter()
        .find(|path| has_extension(path, IMAGE_TYPES))?;

    Some(ThumbnailSource::Image {
        revision: files_fingerprint(&[&path])?,
        path,
    })
}

fn page_files(names: Vec<String>, entries: &[PathBuf]) -> Option<BTreeMap<String, PathBuf>> {
    names
        .into_iter()
        .map(|name| {
            let path = entries.iter().find(|path| {
                path.file_name().and_then(|file_name| file_name.to_str()) == Some(&name)
                    && has_extension(path, IMAGE_TYPES)
            })?;

            Some((name, path.clone()))
        })
        .collect()
}

pub fn find_thumbnail(dir: &Path, allow_image: bool) -> Option<ThumbnailSource> {
    let entries = files_in(dir);

    let atlases: Vec<_> = entries
        .iter()
        .filter(|path| has_extension(path, &["atlas"]))
        .map(|atlas| (atlas, atlas_pages(atlas)))
        .collect();

    // a picture that can't be fingerprinted (too large) falls back to rendering
    if allow_image {
        let picture = preview_image(&entries, &atlases)
            .and_then(|path| Some((path, files_fingerprint(&[path])?)));

        if let Some((path, revision)) = picture {
            return Some(ThumbnailSource::Image {
                revision,
                path: path.clone(),
            });
        }
    }

    let skeletons: Vec<_> = entries
        .iter()
        .filter(|path| has_extension(path, &["skel", "json"]))
        .filter_map(|path| Some((path, read_spine_version(path)?)))
        .collect();

    if allow_image && atlases.is_empty() && skeletons.is_empty() {
        return texture_image(dir);
    }

    for (atlas, names) in atlases {
        let same_name = skeletons
            .iter()
            .find(|(skeleton, _)| skeleton.file_stem() == atlas.file_stem());

        let only_skeleton = if skeletons.len() == 1 {
            skeletons.first()
        } else {
            None
        };

        let Some(&(skeleton, version)) = same_name.or(only_skeleton) else {
            continue;
        };

        let supported = version.major == 4 && matches!(version.minor, 1 | 2);
        if !supported || names.is_empty() {
            continue;
        }

        let Some(pages) = page_files(names, &entries) else {
            continue;
        };

        let files: Vec<_> = [skeleton, atlas]
            .into_iter()
            .chain(pages.values())
            .collect();

        return Some(ThumbnailSource::Spine {
            revision: files_fingerprint(&files)?,
            version: version.to_string(),
            skeleton: skeleton.clone(),
            atlas: atlas.clone(),
            pages,
        });
    }

    None
}
