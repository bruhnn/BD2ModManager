use std::{
    fs,
    future::ready,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

use futures_util::{stream, StreamExt};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::previewer::asset_download::fetch_quiet;

use super::files::{installed_line, write_temporary, AssetFile, OfflineFiles, INSTALLED_FILE};

const PARALLEL: usize = 6;
const MAX_ERRORS: usize = 20;
const REPORT_INTERVAL: Duration = Duration::from_millis(250);
const RETRY_DELAY: Duration = Duration::from_secs(3);

static CANCELLED: AtomicBool = AtomicBool::new(false);

pub fn set_cancelled(cancelled: bool) {
    CANCELLED.store(cancelled, Ordering::SeqCst);
}

fn is_cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub failed: usize,
    pub total: usize,
    pub downloaded_size: u64,
    pub total_size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub downloaded: usize,
    pub failed: usize,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

enum DownloadError {
    Cancelled,
    Failed(String),
}

type Group = Vec<AssetFile>;

pub struct Downloader<'a, F> {
    files: &'a OfflineFiles,
    sources: Vec<(String, String)>,
    installed: Mutex<fs::File>,
    progress: Mutex<Progress>,
    last_report: Mutex<Instant>,
    on_progress: F,
}

impl<'a, F: Fn(Progress)> Downloader<'a, F> {
    pub fn new(files: &'a OfflineFiles, groups: &[Group], sources: Vec<(String, String)>, on_progress: F) -> Result<Self, String> {
        let installed = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(files.cache().join(INSTALLED_FILE))
            .map_err(|e| e.to_string())?;

        let progress = Progress {
            total: groups.iter().map(Vec::len).sum(),
            total_size: groups.iter().flatten().map(|file| file.size).sum(),
            ..Default::default()
        };

        Ok(Self {
            files,
            sources,
            installed: Mutex::new(installed),
            progress: Mutex::new(progress),
            last_report: Mutex::new(Instant::now()),
            on_progress,
        })
    }

    pub async fn run(&self, groups: Vec<Group>) -> DownloadResult {
        self.report();

        let mut failed = self.download_all(groups).await;

        if !failed.is_empty() && !is_cancelled() {
            log::info!("Trying {} failed offline downloads again", failed.len());
            tokio::time::sleep(RETRY_DELAY).await;

            let groups = failed.into_iter().map(|(group, _)| group).collect();
            failed = self.download_all(groups).await;
        }

        self.finish(failed)
    }

    fn finish(&self, failed: Vec<(Group, String)>) -> DownloadResult {
        let failed_files = failed.iter().map(|(group, _)| group.len()).sum();
        let mut errors: Vec<String> = failed.into_iter().map(|(_, error)| error).collect();
        errors.truncate(MAX_ERRORS);

        for error in &errors {
            log::warn!("Offline asset download failed: {error}");
        }

        let downloaded = {
            let mut progress = self.progress.lock().unwrap();
            let downloaded = progress.done;
            progress.done += failed_files;
            progress.failed = failed_files;
            downloaded
        };

        self.report();

        DownloadResult {
            downloaded,
            failed: failed_files,
            errors,
            cancelled: is_cancelled(),
        }
    }

    async fn download_all(&self, groups: Vec<Group>) -> Vec<(Group, String)> {
        stream::iter(groups)
            .map(|group| self.download_group(group))
            .buffer_unordered(PARALLEL)
            .filter_map(ready)
            .collect()
            .await
    }

    async fn download_group(&self, group: Group) -> Option<(Group, String)> {
        let mut temporary = Vec::new();

        let result = match self.download_files(&group, &mut temporary).await {
            Ok(()) => self.install(&group, &temporary).map_err(DownloadError::Failed),
            Err(error) => Err(error),
        };

        let Err(error) = result else {
            self.progress.lock().unwrap().done += group.len();
            self.report_throttled();
            return None;
        };

        self.discard(&group, temporary);

        match error {
            DownloadError::Cancelled => None,
            DownloadError::Failed(error) => Some((group, error)),
        }
    }

    async fn download_files(&self, group: &[AssetFile], temporary: &mut Vec<PathBuf>) -> Result<(), DownloadError> {
        for file in group {
            if is_cancelled() {
                return Err(DownloadError::Cancelled);
            }

            let path = self.download_file(file)
                .await
                .map_err(|error| DownloadError::Failed(format!("{}: {error}", file.path)))?;
            temporary.push(path);

            self.progress.lock().unwrap().downloaded_size += file.size;
            self.report_throttled();
        }

        Ok(())
    }

    async fn download_file(&self, file: &AssetFile) -> Result<PathBuf, String> {
        let verify = |data: &[u8]| hex::encode(Sha256::digest(data)) == file.hash;
        let data = fetch_quiet(&self.sources, &file.path, file.size as usize, verify).await?;

        write_temporary(&self.files.target(&file.path), &data)
    }

    fn install(&self, group: &[AssetFile], temporary: &[PathBuf]) -> Result<(), String> {
        for (file, temporary) in group.iter().zip(temporary) {
            fs::rename(temporary, self.files.target(&file.path)).map_err(|e| format!("{}: {e}", file.path))?;
        }

        let lines: String = group.iter().map(|file| installed_line(&file.hash, &file.path)).collect();

        self.installed
            .lock()
            .unwrap()
            .write_all(lines.as_bytes())
            .map_err(|e| e.to_string())
    }

    fn discard(&self, group: &[AssetFile], temporary: Vec<PathBuf>) {
        let size: u64 = group.iter().take(temporary.len()).map(|file| file.size).sum();
        self.progress.lock().unwrap().downloaded_size -= size;

        for path in temporary {
            let _ = fs::remove_file(path);
        }
    }

    fn report(&self) {
        *self.last_report.lock().unwrap() = Instant::now();

        let progress = self.progress.lock().unwrap().clone();
        (self.on_progress)(progress);
    }

    fn report_throttled(&self) {
        let elapsed = self.last_report.lock().unwrap().elapsed();

        if elapsed >= REPORT_INTERVAL {
            self.report();
        }
    }
}
