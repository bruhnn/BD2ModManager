//! Wine and Proton builds installed on the system, for the manual launch settings

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::RunnerKind;
use crate::game::launchers::flatpak_dir;

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunnerInfo {
    pub kind: RunnerKind,
    pub name: String,
    pub path: String,
    /// system, steam, lutris, heroic or bottles
    pub source: &'static str,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RunnerList {
    pub runners: Vec<RunnerInfo>,
    /// umu-run in PATH, if any
    pub umu: Option<String>,
}

/// a program in the host PATH, skipping the AppImage's own folders
pub fn find_in_path(program: &str) -> Option<PathBuf> {
    let appdir = std::env::var("APPDIR").ok().filter(|dir| !dir.is_empty());
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|dir| {
            appdir
                .as_deref()
                .is_none_or(|appdir| !dir.starts_with(appdir))
        })
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// the wine binary of a runner path: a binary, a Wine build folder, a Proton folder or a command in PATH
pub fn resolve_wine(runner_path: &str) -> Option<PathBuf> {
    let path = Path::new(runner_path);
    if !runner_path.contains('/') {
        return find_in_path(runner_path);
    }
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    ["bin/wine", "bin/wine64", "files/bin/wine", "dist/bin/wine"]
        .iter()
        .map(|bin| path.join(bin))
        .find(|bin| bin.is_file())
}

/// the proton script of a Proton folder (or the script itself)
pub fn resolve_proton(runner_path: &str) -> Option<PathBuf> {
    let path = Path::new(runner_path);
    if path.is_file() && path.file_name().is_some_and(|name| name == "proton") {
        return Some(path.to_path_buf());
    }
    let script = path.join("proton");
    script.is_file().then_some(script)
}

pub fn list_runners() -> RunnerList {
    let mut runners = Vec::new();

    for name in ["wine", "wine64"] {
        if let Some(bin) = find_in_path(name) {
            runners.push(RunnerInfo {
                kind: RunnerKind::Wine,
                name: format!("System Wine ({name})"),
                path: bin.to_string_lossy().to_string(),
                source: "system",
            });
            break;
        }
    }

    for dir in proton_dirs() {
        scan(&dir, RunnerKind::Proton, "steam", &mut runners);
    }

    let data_dirs = [dirs::data_dir(), flatpak_dir("net.lutris.Lutris", "data")];
    for data in data_dirs.into_iter().flatten() {
        scan(&data.join("lutris/runners/wine"), RunnerKind::Wine, "lutris", &mut runners);
        scan(&data.join("lutris/runners/proton"), RunnerKind::Proton, "lutris", &mut runners);
    }

    let heroic_dirs = [
        dirs::config_dir(),
        flatpak_dir("com.heroicgameslauncher.hgl", "config"),
    ];
    for config in heroic_dirs.into_iter().flatten() {
        let tools = config.join("heroic/tools");
        scan(&tools.join("wine"), RunnerKind::Wine, "heroic", &mut runners);
        scan(&tools.join("proton"), RunnerKind::Proton, "heroic", &mut runners);
    }

    let bottles_dirs = [dirs::data_dir(), flatpak_dir("com.usebottles.bottles", "data")];
    for data in bottles_dirs.into_iter().flatten() {
        scan(&data.join("bottles/runners"), RunnerKind::Wine, "bottles", &mut runners);
    }

    let mut seen = HashSet::new();
    runners.retain(|runner| {
        let key = Path::new(&runner.path)
            .canonicalize()
            .unwrap_or_else(|_| PathBuf::from(&runner.path));
        seen.insert(key)
    });

    RunnerList {
        runners,
        umu: find_in_path("umu-run").map(|path| path.to_string_lossy().to_string()),
    }
}

/// Steam's own Proton builds and compatibility tools (GE-Proton, UMU-Proton...)
fn proton_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/steam/compatibilitytools.d"),
        PathBuf::from("/usr/local/share/steam/compatibilitytools.d"),
    ];
    if let Ok(steam_dirs) = steamlocate::locate_all() {
        for steam_dir in steam_dirs {
            dirs.push(steam_dir.path().join("compatibilitytools.d"));
            if let Ok(libraries) = steam_dir.library_paths() {
                dirs.extend(libraries.into_iter().map(|lib| lib.join("steamapps/common")));
            }
        }
    }
    dirs
}

/// every Wine or Proton build directly inside `dir`
fn scan(dir: &Path, kind: RunnerKind, source: &'static str, out: &mut Vec<RunnerInfo>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut found: Vec<RunnerInfo> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| match kind {
            RunnerKind::Wine => resolve_wine(&path.to_string_lossy()).is_some(),
            RunnerKind::Proton => path.join("proton").is_file(),
        })
        .map(|path| RunnerInfo {
            kind,
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: path.to_string_lossy().to_string(),
            source,
        })
        .collect();
    // newest first: GE-Proton10-1 before GE-Proton9-20
    found.sort_by_key(|runner| std::cmp::Reverse(natural_key(&runner.name)));
    out.extend(found);
}

/// numbers compared as numbers, the rest as text
fn natural_key(name: &str) -> Vec<(u64, String)> {
    let mut key = Vec::new();
    let mut chars = name.chars().peekable();
    while let Some(&c) = chars.peek() {
        let digit = c.is_ascii_digit();
        let mut part = String::new();
        while let Some(&c) = chars.peek().filter(|c| c.is_ascii_digit() == digit) {
            part.push(c);
            chars.next();
        }
        key.push(match digit {
            true => (part.parse().unwrap_or(u64::MAX), String::new()),
            false => (0, part.to_lowercase()),
        });
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn touch_exe(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn resolves_wine_in_build_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let lutris = tmp.path().join("wine-ge-8-26");
        touch_exe(&lutris.join("bin/wine"));
        let proton = tmp.path().join("GE-Proton9-20");
        touch_exe(&proton.join("files/bin/wine"));

        assert_eq!(resolve_wine(&lutris.to_string_lossy()), Some(lutris.join("bin/wine")));
        assert_eq!(resolve_wine(&proton.to_string_lossy()), Some(proton.join("files/bin/wine")));
        assert_eq!(resolve_wine(&tmp.path().join("missing").to_string_lossy()), None);
    }

    #[test]
    fn resolves_proton_script() {
        let tmp = tempfile::tempdir().unwrap();
        let proton = tmp.path().join("GE-Proton9-20");
        touch_exe(&proton.join("proton"));

        assert_eq!(resolve_proton(&proton.to_string_lossy()), Some(proton.join("proton")));
        assert_eq!(
            resolve_proton(&proton.join("proton").to_string_lossy()),
            Some(proton.join("proton"))
        );
        assert_eq!(resolve_proton(&tmp.path().to_string_lossy()), None);
    }

    #[test]
    fn scans_only_runner_folders() {
        let tmp = tempfile::tempdir().unwrap();
        touch_exe(&tmp.path().join("GE-Proton9-20/proton"));
        touch_exe(&tmp.path().join("GE-Proton10-1/proton"));
        fs::create_dir_all(tmp.path().join("not-a-runner")).unwrap();

        let mut found = Vec::new();
        scan(tmp.path(), RunnerKind::Proton, "steam", &mut found);
        let names: Vec<_> = found.iter().map(|runner| runner.name.as_str()).collect();
        assert_eq!(names, ["GE-Proton10-1", "GE-Proton9-20"]);
    }
}
