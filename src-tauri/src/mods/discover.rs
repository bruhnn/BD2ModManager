use log::{debug, info, warn};
use rayon::prelude::*;
use walkdir::WalkDir;
use std::{
    collections::HashMap, ffi::OsStr, fs::{self, read_dir}, io, path::Path, sync::Arc, time::Instant,
};

use crate::{
    mods::{BD2Mod, sync::load_manifest, types::BD2ModError, utils::{game_folder_name, get_mod_asset, get_mod_type}}, utils::{files::has_extension, is_archive},
};


const MAX_DEPTH: usize = 15;

static MOD_EXTENSIONS: &[&str] = &["png", "modfile", "atlas", "skel", "json"];

#[derive(Debug, Default)]
struct ModAnalysis {
    has_modfile: bool,
    modfile_count: usize,
    has_images: bool,
    preview_pngs: Vec<std::ffi::OsString>,
    atlases: Vec<std::path::PathBuf>,
    has_skel: bool,
    has_textures_folder: bool,
}

fn links_to_drive_root(path: &Path) -> bool {
    let is_link = fs::symlink_metadata(path)
        .map(|metadata| crate::utils::files::is_link(&metadata))
        .unwrap_or(false);
    is_link
        && path
            .canonicalize()
            .map(|target| target.parent().is_none())
            .unwrap_or(false)
}

fn is_textures_folder(path: &Path) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .map(|name| name.to_ascii_lowercase() == "textures")
        .unwrap_or(false)
}

impl ModAnalysis {
    fn analyze_entry(&mut self, entry: &fs::DirEntry) -> io::Result<()> {
        let path = entry.path();
        let metadata = fs::metadata(&path)?;

        if metadata.is_file() {
            if let Some(ext) = path.extension().and_then(OsStr::to_str) {
                match ext.to_ascii_lowercase().as_str() {
                    "modfile" => {
                        self.has_modfile = true;
                        let is_intro = path
                            .file_stem()
                            .map_or(false, |stem| stem.eq_ignore_ascii_case("intro"));
                        if !is_intro {
                            self.modfile_count += 1;
                        }
                    }
                    "png" if crate::thumbnails::find::is_preview_name(&path) => self.preview_pngs.push(entry.file_name()),
                    "png" => self.has_images = true,
                    "skel" | "json" => self.has_skel = true,
                    "atlas" => self.atlases.push(path),
                    _ => {}
                }
            }
        } else if metadata.is_dir() {
            if is_textures_folder(&path) {
                self.has_textures_folder = true;
            }
        }
        Ok(())
    }

    fn determine_mod_status(&self) -> (bool, Option<BD2ModError>) {
        let is_mod = self.has_modfile
            || self.has_skel
            || !self.atlases.is_empty()
            || self.has_textures_folder;

        if !is_mod {
            debug!("No mod related files found in the directory.");
            return (false, None);
        }

        if !self.has_modfile {
            return (true, Some(BD2ModError::MissingModfile));
        }

        if self.modfile_count > 1 {
            return (true, Some(BD2ModError::MultipleModfiles));
        }

        if self.has_skel && self.atlases.is_empty() {
            return (true, Some(BD2ModError::MissingAtlasFile));
        }

        if !self.has_images && !self.has_textures_folder {
            let has_named_page = !self.preview_pngs.is_empty() && self.atlases.iter()
                .flat_map(|atlas| crate::thumbnails::find::atlas_pages(atlas))
                .any(|page| self.preview_pngs.iter().any(|p| p.eq_ignore_ascii_case(page.as_str())));
            if !has_named_page { return (true, Some(BD2ModError::MissingTextures)); }
        }

        (true, None)
    }
}

pub fn analyze_mod_path(path: &Path) -> io::Result<(bool, Option<BD2ModError>)> {
    if fs::metadata(path)?.is_file() {
        return Ok(if is_archive(path) {
            (true, Some(BD2ModError::ArchiveNotExtracted))
        } else if has_extension(path, MOD_EXTENSIONS) {
            (true, Some(BD2ModError::ShouldBeInFolder))
        } else {
            (false, None)
        });
    }

    let mut analysis = ModAnalysis::default();

    for entry in read_dir(path)? {
        let entry = entry?;
        // avoid broken symlink/junction inside a mod not to fail the whole scan, just skip it and log a warning
        if let Err(e) = analysis.analyze_entry(&entry) {
            warn!("Skipping unreadable path {:?}: {}", entry.path(), e);
        }
    }

    Ok(analysis.determine_mod_status())
}

pub fn create_mod(staging_directory: &Path, path: &Path, error: Option<BD2ModError>) -> BD2Mod {
    // normalize names from 'parent\mod' to 'parent/mod'
    let full_name = path
        .strip_prefix(staging_directory)
        .unwrap_or(path)
        .to_string_lossy()
        .replace("\\", "/");

    let display_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_string());


    let mut errors: Vec<BD2ModError> = error.into_iter().collect();
    
    // check if the mod contains is from a older version of spine (4.1) and add an error if so
    if !crate::mods::spine::is_spine41_version(path).is_empty() {
        errors.push(BD2ModError::SpineVersion41);
    }

    BD2Mod {
        path: path.to_path_buf(),
        name: full_name,
        display_name,
        mod_type: get_mod_type(path),
        asset: get_mod_asset(path),
        errors,
        ..Default::default()
    }
}

fn discover_mods_recursive(dir: &Path, staging_directory: &Path, depth: usize) -> io::Result<Vec<BD2Mod>> {
    if depth >= MAX_DEPTH {
        warn!(
            "Max depth ({}) reached at {:?}, stopping recursion",
            MAX_DEPTH, dir
        );
        return Err(io::Error::other(format!("Mod search reached the depth limit at {}", dir.display())));
    }

    let staging_dir = Arc::new(staging_directory.to_path_buf());

    let mods = fs::read_dir(dir)?
            .par_bridge()
            .map(|entry| -> io::Result<Vec<BD2Mod>> {
                let entry = entry?;
                let path = entry.path();
                if is_textures_folder(&path) {
                    return Ok(Vec::new());
                }

                // add this check to avoid scanning the whole drive if a symlink/junction points to it
                // it would be a disaster
                if links_to_drive_root(&path) {
                    warn!("Skipping {:?}: it links to a whole drive. ", path);
                    return Ok(Vec::new());
                }

                let (is_mod, error) = match analyze_mod_path(&path) {
                    Ok(result) => result,
                    Err(e) => {
                        // skip paths we can't read (ex. a symlink/junction whose target was moved or deleted)
                        // so one broken entry doesn't fail the whole mod list
                        warn!("Skipping unreadable path {:?}: {}", path, e);
                        return Ok(Vec::new());
                    }
                };

                debug!("(is_mod = {:?}) {:?} -> error = {:?}", is_mod, path, error);

                if is_mod {
                    Ok(vec![create_mod(&staging_dir, &path, error)])
                } else if fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false) {
                    discover_mods_recursive(&path, &staging_dir, depth + 1)
                } else {
                    warn!("Path {:?} not valid! {:?}", path, error);
                    Ok(Vec::new())
                }
            })
            .collect::<io::Result<Vec<_>>>()?;
    Ok(mods.into_iter().flatten().collect())
}

pub fn discover_staging_mods(staging_directory: &Path, recursive: bool) -> io::Result<Vec<BD2Mod>> {
    let start: Instant = Instant::now();

    let mods: Vec<BD2Mod> = if recursive {
        discover_mods_recursive(staging_directory, staging_directory, 0)?
    } else {
        fs::read_dir(staging_directory)?
                .par_bridge()
                .map(|entry| -> io::Result<Option<BD2Mod>> {
                    let entry = entry?;
                    let path = entry.path();

                    if links_to_drive_root(&path) {
                        warn!("Skipping {:?}: it links to a whole drive", path);
                        return Ok(None);
                    }

                    let (is_mod, error) = match analyze_mod_path(&path) {
                        Ok(result) => result,
                        Err(e) => {
                            warn!("Skipping unreadable path {:?}: {}", path, e);
                            return Ok(None);
                        }
                    };
                    
                    debug!("(is_mod = {:?}) {:?} -> error = {:?}", is_mod, path, error);
                    if is_mod {
                        Ok(Some(create_mod(staging_directory, &path, error)))
                    } else {
                        Ok(None)
                    }
                })
                .collect::<io::Result<Vec<_>>>()?
                .into_iter()
                .flatten()
                .collect()
    };

    info!("discover_staging_mods() took {:?}", start.elapsed());
    Ok(mods)
}


pub fn discover_unmanaged_mods(game_directory: &Path, staging_mods: &mut [BD2Mod]) -> Vec<BD2Mod> {
    let manifest_path = game_directory.join(".bd2mm.json");

    let manifest = match load_manifest(&manifest_path) {
        Ok(manifest) => manifest,
        Err(error) => {
            warn!("Failed to load manifest: {}", error);
            return Vec::new();
        }
    };

    let game_mods_path =
        game_directory.join("BepInEx/plugins/BrownDustX/mods");

    // staging mods by the folder name they get in the game
    let staging_by_folder: HashMap<String, usize> = staging_mods
        .iter()
        .enumerate()
        .map(|(index, m)| (game_folder_name(&m.name).to_lowercase(), index))
        .collect();
    
    let mut mods_unmanaged = Vec::new();

    let mut entries = WalkDir::new(&game_mods_path)
        .follow_links(false)
        .min_depth(1)
        .into_iter();

    while let Some(entry) = entries.next() {
        let Ok(entry) = entry else {
            continue;
        };

        let path = entry.path().to_path_buf();

        let relative = path
            .strip_prefix(&game_mods_path)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        let is_managed = manifest.as_ref().is_some_and(|manifest| {
            manifest.synced_mods.iter().any(|mod_entry| {
                let managed_path = format!("BD2MM/{}", mod_entry.game_folder.replace('\\', "/"));
                managed_path.eq_ignore_ascii_case(&relative)
            })
        });

        if is_managed {
            if entry.file_type().is_dir() {
                entries.skip_current_dir();
            }

            continue;
        }
        if entry.file_type().is_dir() || entry.file_type().is_symlink() {
            let staging_index = relative
                .split_once('/')
                .filter(|(root, _)| root.eq_ignore_ascii_case("BD2MM"))
                .and_then(|(_, folder)| staging_by_folder.get(&folder.to_lowercase()))
                .copied();

            if let Some(index) = staging_index {
                let errors = &mut staging_mods[index].errors;
                if !errors.iter().any(|e| matches!(e, BD2ModError::UnmanagedButInStaging)) {
                    errors.insert(0, BD2ModError::UnmanagedButInStaging);
                }
                if entry.file_type().is_dir() {
                    entries.skip_current_dir();
                }
                continue;
            }
        }

        if entry.file_type().is_symlink() {
            let (is_mod, error) = match analyze_mod_path(&path) {
                Ok(result) => result,
                Err(error) => {
                    warn!("Failed to read mod {:?}: {}", path, error);
                    continue;
                }
            };

            if is_mod {
                let mut _mod = create_mod(&game_mods_path, &path, error);
                _mod.name = format!("BD2MMUnmanaged/{}", _mod.name);
                _mod.errors.insert(0, BD2ModError::Unmanaged);
                mods_unmanaged.push(_mod);
            }
            continue;
        }

        if !entry.file_type().is_dir() {
            continue;
        }

        let (is_mod, error) = match analyze_mod_path(&path) {
            Ok(result) => result,
            Err(error) => {
                warn!("Failed to read mod {:?}: {}", path, error);
                entries.skip_current_dir();
                continue;
            }
        };

        if is_mod {
            let mut _mod = create_mod(
                &game_mods_path,
                &path,
                error,
            );
            // we add a new namespce just to not collide with staging with the same name
            _mod.name = format!("BD2MMUnmanaged/{}", _mod.name);
            _mod.errors.insert(0, BD2ModError::Unmanaged);

            mods_unmanaged.push(_mod);

            entries.skip_current_dir();
        }
    }

    mods_unmanaged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mod_dir(name: &str, files: &[&str]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bd2mm_discover_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for f in files {
            fs::write(dir.join(f), b"").unwrap();
        }
        dir
    }

    #[test]
    fn multiple_modfiles_is_an_error() {
        let dir = mod_dir("multi", &["a.modfile", "b.modfile", "a.skel", "a.atlas", "a.png"]);
        let result = analyze_mod_path(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(result, (true, Some(BD2ModError::MultipleModfiles)));
    }

    #[test]
    fn intro_modfile_is_not_counted() {
        let dir = mod_dir("intro", &["intro.modfile", "a.modfile", "a.skel", "a.atlas", "a.png"]);
        let result = analyze_mod_path(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(result, (true, None));
    }
}
