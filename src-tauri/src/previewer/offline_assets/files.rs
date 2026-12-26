use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

pub const INDEX_FILE: &str = "offline-index.json";
pub const INSTALLED_FILE: &str = "offline-installed.txt";
const OFFLINE_DIR: &str = "offline";

const HASHED_FOLDERS: [(&str, &str); 3] = [
    ("audio/dating/", "dating-audio"),
    ("audio/cutscene/", "cutscene-audio"),
    ("backgrounds/cutscene/", "game-backgrounds"),
];

#[derive(Deserialize, Clone)]
pub struct AssetFile {
    pub path: String,
    pub size: u64,
    pub hash: String,
}

#[derive(Deserialize)]
pub struct Category {
    pub id: String,
    pub files: Vec<AssetFile>,
}

#[derive(Deserialize)]
pub struct Index {
    pub categories: Vec<Category>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryStatus {
    pub id: String,
    pub files: usize,
    pub size: u64,
    pub downloaded_files: usize,
    pub downloaded_size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineAssets {
    pub root: PathBuf,
    pub files: Vec<String>,
    pub categories: Vec<CategoryStatus>,
    pub index_error: Option<String>,
}

impl OfflineAssets {
    pub fn empty(cache: &Path) -> Self {
        Self {
            root: cache.join(OFFLINE_DIR),
            files: Vec::new(),
            categories: Vec::new(),
            index_error: None,
        }
    }
}

impl Index {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let mut index: Self = serde_json::from_slice(data).map_err(|e| format!("Invalid offline index: {e}"))?;

        if index.categories.is_empty() {
            return Err("The offline index is empty".into());
        }

        for category in &mut index.categories {
            category.files.retain(|file| is_safe_path(&file.path));
        }

        Ok(index)
    }

    fn files(&self) -> impl Iterator<Item = &AssetFile> {
        self.categories.iter().flat_map(|category| &category.files)
    }

    fn selected<'a>(&'a self, categories: &'a [String]) -> impl Iterator<Item = &'a AssetFile> {
        self.categories
            .iter()
            .filter(|category| categories.contains(&category.id))
            .flat_map(|category| &category.files)
    }
}

pub struct OfflineFiles {
    cache: PathBuf,
    root: PathBuf,
    index: Index,
    installed: HashMap<String, String>,
}

impl OfflineFiles {
    pub fn open(cache: &Path) -> Result<Self, String> {
        let data = fs::read(cache.join(INDEX_FILE)).map_err(|_| "The offline index has not been downloaded")?;

        Ok(Self::new(cache, Index::parse(&data)?))
    }

    pub fn new(cache: &Path, index: Index) -> Self {
        Self {
            cache: cache.to_path_buf(),
            root: cache.join(OFFLINE_DIR),
            index,
            installed: read_installed(cache),
        }
    }

    pub fn cache(&self) -> &Path {
        &self.cache
    }

    pub fn target(&self, path: &str) -> PathBuf {
        let (folder, name) = HASHED_FOLDERS
            .iter()
            .find_map(|(prefix, folder)| Some((self.cache.join(folder), path.strip_prefix(prefix)?)))
            .unwrap_or_else(|| (self.root.clone(), path));

        name.split('/').fold(folder, |folder, part| folder.join(part))
    }

    pub fn status(&self) -> OfflineAssets {
        let categories = self.index.categories.iter().map(|category| self.category_status(category)).collect();
        let files = self
            .index
            .files()
            .filter(|file| {
                let target = self.target(&file.path);
                target.starts_with(&self.root) && target.is_file()
            })
            .map(|file| file.path.clone())
            .collect();

        OfflineAssets {
            root: self.root.clone(),
            files,
            categories,
            index_error: None,
        }
    }

    fn category_status(&self, category: &Category) -> CategoryStatus {
        let downloaded: Vec<_> = category.files.iter().filter(|file| self.is_current(file)).collect();

        CategoryStatus {
            id: category.id.clone(),
            files: category.files.len(),
            size: category.files.iter().map(|file| file.size).sum(),
            downloaded_files: downloaded.len(),
            downloaded_size: downloaded.iter().map(|file| file.size).sum(),
        }
    }

    fn is_current(&self, file: &AssetFile) -> bool {
        let target = self.target(&file.path);
        let same_size = fs::metadata(&target).is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.size);

        same_size && self.saved_hash(file, &target) == Some(&file.hash)
    }

    fn saved_hash<'a>(&'a self, file: &'a AssetFile, target: &Path) -> Option<&'a String> {
        if target.starts_with(&self.root) {
            self.installed.get(&file.path)
        } else {
            Some(&file.hash)
        }
    }

    pub fn to_download(&self, categories: &[String]) -> Vec<Vec<AssetFile>> {
        let mut groups: BTreeMap<&str, BTreeMap<&str, AssetFile>> = BTreeMap::new();

        for file in self.index.selected(categories) {
            if self.is_current(file) {
                continue;
            }

            let group = match file.path.rsplit_once('/') {
                Some((folder, _)) if file.path.starts_with("spine-4.2/") => folder,
                _ => &file.path,
            };

            groups.entry(group).or_default().insert(&file.path, file.clone());
        }

        groups.into_values().map(|group| group.into_values().collect()).collect()
    }

    pub fn remove_damaged(&self) {
        for file in self.index.files() {
            let target = self.target(&file.path);

            let Some(expected) = self.saved_hash(file, &target) else { continue };
            let Ok(hash) = hash_file(&target) else { continue };

            if hash != *expected {
                log::warn!("Offline asset is damaged, removing it: {}", file.path);
                let _ = fs::remove_file(&target);
            }
        }
    }

    pub fn remove_old(&self) -> Result<(), String> {
        let known: HashSet<PathBuf> = self.index.files().map(|file| self.target(&file.path)).collect();

        for entry in WalkDir::new(&self.root).into_iter().flatten() {
            if entry.file_type().is_file() && !known.contains(entry.path()) {
                let _ = fs::remove_file(entry.path());
            }
        }

        self.remove_empty_folders();

        let installed: String = self
            .index
            .files()
            .filter_map(|file| Some(installed_line(self.installed.get(&file.path)?, &file.path)))
            .collect();

        write_file(&self.cache.join(INSTALLED_FILE), installed.as_bytes())
    }

    pub fn remove_categories(&self, categories: &[String]) {
        for file in self.index.selected(categories) {
            let _ = fs::remove_file(self.target(&file.path));
        }

        self.remove_empty_folders();
    }

    fn remove_empty_folders(&self) {
        for entry in WalkDir::new(&self.root).contents_first(true).into_iter().flatten() {
            if entry.file_type().is_dir() {
                let _ = fs::remove_dir(entry.path());
            }
        }
    }
}

fn is_safe_path(path: &str) -> bool {
    path.split('/')
        .all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', ':', '?', '#', '%']))
}

fn read_installed(cache: &Path) -> HashMap<String, String> {
    fs::read_to_string(cache.join(INSTALLED_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(hash, path)| (path.to_string(), hash.to_string()))
        .collect()
}

pub fn installed_line(hash: &str, path: &str) -> String {
    format!("{hash} {path}\n")
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;

    Ok(hex::encode(hasher.finalize()))
}

pub fn write_temporary(target: &Path, data: &[u8]) -> Result<PathBuf, String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut temporary = target.as_os_str().to_owned();
    temporary.push(".download");
    fs::write(&temporary, data).map_err(|e| e.to_string())?;

    Ok(temporary.into())
}

pub fn write_file(target: &Path, data: &[u8]) -> Result<(), String> {
    let temporary = write_temporary(target, data)?;

    fs::rename(temporary, target).map_err(|e| e.to_string())
}
