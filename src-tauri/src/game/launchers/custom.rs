//! Manual launch: the runner and prefix chosen in the settings instead of a detected launcher

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::config::{LinuxLaunchConfig, RunnerKind};
use crate::errors::AppError;
use crate::game::locate::GAME_EXE;
use crate::game::runners::{find_in_path, resolve_proton, resolve_wine};
use crate::utils::process::host_command;

/// BepInEx is loaded through winhttp.dll (Doorstop): native first to load it, builtin only to skip it
const WINHTTP_MODDED: &str = "winhttp=n,b";
const WINHTTP_VANILLA: &str = "winhttp=b";

#[derive(Debug, Clone, PartialEq)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
}

impl CommandSpec {
    /// the command as it could be typed in a shell
    pub fn to_shell(&self) -> String {
        let env = self
            .env
            .iter()
            .map(|(key, value)| format!("{key}={}", shell_quote(value)));
        let args = std::iter::once(self.program.as_os_str())
            .chain(self.args.iter().map(OsString::as_os_str))
            .map(|arg| shell_quote(&arg.to_string_lossy()));
        env.chain(args).collect::<Vec<_>>().join(" ")
    }
}

fn shell_quote(value: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c);
    if !value.is_empty() && value.chars().all(safe) {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

/// what the launch needs from the system, so the command can be built in tests
pub struct Host<'a> {
    pub find_program: &'a dyn Fn(&str) -> Option<PathBuf>,
    pub home: PathBuf,
    pub steam_dir: Option<PathBuf>,
    /// WINEDLLOVERRIDES the mod manager was started with
    pub dll_overrides: Option<String>,
}

impl Host<'_> {
    pub fn system() -> Host<'static> {
        Host {
            find_program: &find_in_path,
            home: dirs::home_dir().unwrap_or_default(),
            steam_dir: steamlocate::locate().ok().map(|dir| dir.path().to_path_buf()),
            dll_overrides: std::env::var("WINEDLLOVERRIDES").ok(),
        }
    }
}

fn expand(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

/// the variable that sets the prefix: the proton script reads STEAM_COMPAT_DATA_PATH, Wine and umu read WINEPREFIX
fn prefix_variable(config: &LinuxLaunchConfig) -> &'static str {
    if config.runner == RunnerKind::Proton && !config.use_umu {
        "STEAM_COMPAT_DATA_PATH"
    } else {
        "WINEPREFIX"
    }
}

/// the Wine prefix the game runs in, where the winhttp override is written
pub fn wine_prefix(config: &LinuxLaunchConfig, host: &Host) -> Option<PathBuf> {
    // a prefix set in the environment variables wins over the prefix field
    let key = prefix_variable(config);
    let from_env = config
        .env
        .iter()
        .rev()
        .find(|var| var.key.trim() == key)
        .map(|var| expand(var.value.trim(), &host.home))
        .filter(|path| path.is_absolute());
    if from_env.is_some() {
        return from_env;
    }

    match (config.runner, non_empty(&config.prefix)) {
        (RunnerKind::Wine, None) => Some(host.home.join(".wine")),
        (_, None) => None,
        (_, Some(prefix)) => Some(expand(prefix, &host.home)),
    }
}

/// Proton wants the compatdata folder and makes pfx/ inside it: accept either,
/// even a pfx folder that is still empty
fn compat_data_path(prefix: PathBuf) -> PathBuf {
    let is_pfx = prefix.file_name().is_some_and(|name| name == "pfx");
    match prefix.parent() {
        // a compatdata folder that happens to be named pfx has its own pfx/ inside
        Some(parent) if is_pfx && !prefix.join("pfx").exists() => parent.to_path_buf(),
        _ => prefix,
    }
}

pub fn build_command(
    config: &LinuxLaunchConfig,
    game_dir: &Path,
    vanilla: bool,
    host: &Host,
) -> Result<CommandSpec, AppError> {
    let runner_path = non_empty(&config.runner_path)
        .map(|path| expand(path, &host.home).to_string_lossy().to_string());
    let exe = game_dir.join(GAME_EXE);
    let mut env: Vec<(String, String)> = Vec::new();
    let mut runner: Vec<OsString> = Vec::new();

    match config.runner {
        RunnerKind::Wine => {
            let runner_path = runner_path.unwrap_or_else(|| "wine".to_string());
            let wine = if runner_path.contains('/') {
                resolve_wine(&runner_path)
            } else {
                (host.find_program)(&runner_path)
            }
            .ok_or(AppError::RunnerNotFound { path: runner_path })?;
            let prefix = wine_prefix(config, host).ok_or(AppError::PrefixNotSet)?;
            env.push(("WINEPREFIX".into(), prefix.to_string_lossy().to_string()));
            runner.push(wine.into());
        }
        RunnerKind::Proton if config.use_umu => {
            let umu = (host.find_program)("umu-run").ok_or(AppError::UmuNotFound)?;
            let prefix = wine_prefix(config, host).ok_or(AppError::PrefixNotSet)?;
            env.push(("WINEPREFIX".into(), prefix.to_string_lossy().to_string()));
            env.push(("GAMEID".into(), "umu-0".into()));
            env.push(("STORE".into(), "none".into()));
            // without PROTONPATH umu downloads and uses its own UMU-Proton
            if let Some(path) = runner_path {
                let proton = resolve_proton(&path).ok_or(AppError::RunnerNotFound { path })?;
                let dir = proton.parent().unwrap_or(&proton);
                env.push(("PROTONPATH".into(), dir.to_string_lossy().to_string()));
            }
            runner.push(umu.into());
        }
        RunnerKind::Proton => {
            let path = runner_path.ok_or(AppError::RunnerNotSet)?;
            let proton = resolve_proton(&path).ok_or(AppError::RunnerNotFound { path })?;
            let prefix = wine_prefix(config, host).ok_or(AppError::PrefixNotSet)?;
            let steam_dir = host
                .steam_dir
                .clone()
                .unwrap_or_else(|| host.home.join(".steam/steam"));
            env.push((
                "STEAM_COMPAT_DATA_PATH".into(),
                compat_data_path(prefix).to_string_lossy().to_string(),
            ));
            env.push((
                "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
                steam_dir.to_string_lossy().to_string(),
            ));
            runner.push(proton.into());
            runner.push("run".into());
        }
    }

    // user values win, but WINEDLLOVERRIDES is merged so BepInEx still loads (or stays off):
    // it starts from the value the mod manager was started with, a WINEDLLOVERRIDES row
    // replaces that (an empty row clears it) and the winhttp entry always goes last
    let winhttp = if vanilla { WINHTTP_VANILLA } else { WINHTTP_MODDED };
    let mut overrides = host.dll_overrides.clone().unwrap_or_default();
    for var in &config.env {
        let key = var.key.trim();
        if key.is_empty() {
            continue;
        }
        // already used by wine_prefix, so the launch and the winhttp override use the same prefix
        if key == prefix_variable(config) {
            continue;
        }
        if key == "WINEDLLOVERRIDES" {
            overrides = var.value.clone();
            continue;
        }
        env.retain(|(existing, _)| existing != key);
        env.push((key.to_string(), var.value.clone()));
    }
    let overrides = overrides.trim();
    if overrides.is_empty() {
        env.push(("WINEDLLOVERRIDES".into(), winhttp.to_string()));
    } else {
        env.push(("WINEDLLOVERRIDES".into(), format!("{overrides};{winhttp}")));
    }

    runner.push(exe.into());
    if vanilla {
        runner.extend(
            ["--doorstop-enable", "false", "--doorstop-enabled", "false"].map(OsString::from),
        );
    }

    let mut words: Vec<OsString> = non_empty(&config.wrapper)
        .map(|wrapper| wrapper.split_whitespace().map(OsString::from).collect())
        .unwrap_or_default();
    words.extend(runner);
    let program = PathBuf::from(words.remove(0));

    Ok(CommandSpec {
        program,
        args: words,
        env,
        cwd: game_dir.to_path_buf(),
    })
}

/// start the game detached, its output going to `log_path`
pub fn spawn(spec: &CommandSpec, log_path: Option<&Path>) -> std::io::Result<()> {
    let mut command = host_command(&spec.program);
    command
        .args(&spec.args)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .current_dir(&spec.cwd)
        .stdin(Stdio::null());

    match log_path.and_then(|path| File::create(path).ok()) {
        Some(log) => {
            let err = log.try_clone()?;
            command.stdout(log).stderr(err);
        }
        None => {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }

    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::EnvVar;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn touch_exe(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn host(home: &Path) -> Host<'static> {
        Host {
            find_program: &|name| match name {
                "wine" => Some(PathBuf::from("/usr/bin/wine")),
                "umu-run" => Some(PathBuf::from("/usr/bin/umu-run")),
                _ => None,
            },
            home: home.to_path_buf(),
            steam_dir: Some(PathBuf::from("/steam")),
            dll_overrides: None,
        }
    }

    fn env<'a>(spec: &'a CommandSpec, key: &str) -> Option<&'a str> {
        spec.env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn args(spec: &CommandSpec) -> Vec<String> {
        spec.args.iter().map(|a| a.to_string_lossy().to_string()).collect()
    }

    const GAME: &str = "/games/bd2";

    #[test]
    fn system_wine_defaults_to_home_prefix() {
        let config = LinuxLaunchConfig::default();
        let spec = build_command(&config, Path::new(GAME), false, &host(Path::new("/home/u"))).unwrap();

        assert_eq!(spec.program, PathBuf::from("/usr/bin/wine"));
        assert_eq!(args(&spec), [format!("{GAME}/{GAME_EXE}")]);
        assert_eq!(env(&spec, "WINEPREFIX"), Some("/home/u/.wine"));
        assert_eq!(env(&spec, "WINEDLLOVERRIDES"), Some("winhttp=n,b"));
        assert_eq!(spec.cwd, PathBuf::from(GAME));
    }

    #[test]
    fn wine_build_folder_and_custom_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let build = tmp.path().join("wine-ge");
        touch_exe(&build.join("bin/wine"));
        let config = LinuxLaunchConfig {
            runner_path: Some(build.to_string_lossy().to_string()),
            prefix: Some("~/Games/bd2-prefix".into()),
            ..Default::default()
        };
        let spec = build_command(&config, Path::new(GAME), false, &host(Path::new("/home/u"))).unwrap();

        assert_eq!(spec.program, build.join("bin/wine"));
        assert_eq!(env(&spec, "WINEPREFIX"), Some("/home/u/Games/bd2-prefix"));
    }

    #[test]
    fn missing_runner_is_an_error() {
        let config = LinuxLaunchConfig {
            runner_path: Some("/nope/wine".into()),
            ..Default::default()
        };
        let result = build_command(&config, Path::new(GAME), false, &host(Path::new("/h")));
        assert!(matches!(result, Err(AppError::RunnerNotFound { .. })));
    }

    #[test]
    fn proton_direct_uses_compatdata() {
        let tmp = tempfile::tempdir().unwrap();
        let proton = tmp.path().join("GE-Proton9-20");
        touch_exe(&proton.join("proton"));
        let compat = tmp.path().join("compat");
        fs::create_dir_all(compat.join("pfx/drive_c")).unwrap();
        fs::write(compat.join("pfx/user.reg"), "").unwrap();

        let config = LinuxLaunchConfig {
            runner: RunnerKind::Proton,
            use_umu: false,
            runner_path: Some(proton.to_string_lossy().to_string()),
            // picking the pfx folder itself still points Proton at compatdata
            prefix: Some(compat.join("pfx").to_string_lossy().to_string()),
            ..Default::default()
        };
        let spec = build_command(&config, Path::new(GAME), false, &host(Path::new("/h"))).unwrap();

        assert_eq!(spec.program, proton.join("proton"));
        assert_eq!(args(&spec), ["run".to_string(), format!("{GAME}/{GAME_EXE}")]);
        assert_eq!(env(&spec, "STEAM_COMPAT_DATA_PATH"), Some(&*compat.to_string_lossy()));
        assert_eq!(env(&spec, "STEAM_COMPAT_CLIENT_INSTALL_PATH"), Some("/steam"));
    }

    #[test]
    fn proton_needs_a_prefix() {
        let config = LinuxLaunchConfig {
            runner: RunnerKind::Proton,
            use_umu: true,
            ..Default::default()
        };
        let result = build_command(&config, Path::new(GAME), false, &host(Path::new("/h")));
        assert!(matches!(result, Err(AppError::PrefixNotSet)));
    }

    #[test]
    fn umu_with_proton_path() {
        let tmp = tempfile::tempdir().unwrap();
        let proton = tmp.path().join("GE-Proton9-20");
        touch_exe(&proton.join("proton"));
        let config = LinuxLaunchConfig {
            runner: RunnerKind::Proton,
            use_umu: true,
            runner_path: Some(proton.to_string_lossy().to_string()),
            prefix: Some("/prefixes/bd2".into()),
            ..Default::default()
        };
        let spec = build_command(&config, Path::new(GAME), false, &host(Path::new("/h"))).unwrap();

        assert_eq!(spec.program, PathBuf::from("/usr/bin/umu-run"));
        assert_eq!(env(&spec, "PROTONPATH"), Some(&*proton.to_string_lossy()));
        assert_eq!(env(&spec, "WINEPREFIX"), Some("/prefixes/bd2"));
        assert_eq!(env(&spec, "GAMEID"), Some("umu-0"));
    }

    #[test]
    fn vanilla_turns_bepinex_off() {
        let spec = build_command(
            &LinuxLaunchConfig::default(),
            Path::new(GAME),
            true,
            &host(Path::new("/h")),
        )
        .unwrap();

        assert_eq!(env(&spec, "WINEDLLOVERRIDES"), Some("winhttp=b"));
        assert!(args(&spec).contains(&"--doorstop-enable".to_string()));
    }

    #[test]
    fn wrapper_and_user_env() {
        let config = LinuxLaunchConfig {
            wrapper: Some(" gamemoderun  mangohud ".into()),
            env: vec![
                EnvVar { key: "DXVK_HUD".into(), value: "fps".into() },
                EnvVar { key: "WINEPREFIX".into(), value: "/override".into() },
                EnvVar { key: "WINEDLLOVERRIDES".into(), value: "d3d11=n".into() },
                EnvVar { key: " ".into(), value: "ignored".into() },
            ],
            ..Default::default()
        };
        let spec = build_command(&config, Path::new(GAME), false, &host(Path::new("/h"))).unwrap();

        assert_eq!(spec.program, PathBuf::from("gamemoderun"));
        assert_eq!(&args(&spec)[..2], ["mangohud", "/usr/bin/wine"]);
        assert_eq!(env(&spec, "DXVK_HUD"), Some("fps"));
        assert_eq!(env(&spec, "WINEPREFIX"), Some("/override"));
        assert_eq!(env(&spec, "WINEDLLOVERRIDES"), Some("d3d11=n;winhttp=n,b"));
        assert_eq!(spec.env.iter().filter(|(k, _)| k == "WINEPREFIX").count(), 1);
    }

    #[test]
    fn shell_preview_quotes_spaces() {
        let spec = build_command(
            &LinuxLaunchConfig::default(),
            Path::new(GAME),
            false,
            &host(Path::new("/h")),
        )
        .unwrap();
        assert_eq!(
            spec.to_shell(),
            "WINEPREFIX=/h/.wine WINEDLLOVERRIDES=winhttp=n,b /usr/bin/wine '/games/bd2/BrownDust II.exe'"
        );
    }
}
