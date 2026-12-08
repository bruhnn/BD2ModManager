//! Why BepInEx or BrownDustX don't load: their files, Doorstop's config, the BepInEx log
//! and, on Linux, the winhttp override Wine needs to load Doorstop

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::game::locate::is_game_dir;

pub const BEPINEX_LOG: &str = "BepInEx/LogOutput.log";
const BDX_DLL: &str = "BepInEx/plugins/BrownDustX/lynesth.bd2.browndustx.dll";
const BD2MM_DIR: &str = "BepInEx/plugins/BrownDustX/mods/BD2MM";
/// the end of a long log is what matters, the start is BepInEx's chainloader
const MAX_LOG_BYTES: u64 = 1024 * 1024;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BepInExLog {
    pub path: String,
    pub content: String,
    /// seconds since the Unix epoch
    pub modified: Option<u64>,
    /// only the end of the file was read
    pub truncated: bool,
}

pub fn read_bepinex_log(game_dir: &Path) -> std::io::Result<Option<BepInExLog>> {
    let path = game_dir.join(BEPINEX_LOG);
    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let metadata = file.metadata()?;
    let truncated = metadata.len() > MAX_LOG_BYTES;
    if truncated {
        file.seek(SeekFrom::End(-(MAX_LOG_BYTES as i64)))?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let mut content = String::from_utf8_lossy(&bytes).into_owned();
    if truncated {
        // drop the partial first line
        if let Some(newline) = content.find('\n') {
            content.drain(..=newline);
        }
    }
    Ok(Some(BepInExLog {
        path: path.to_string_lossy().to_string(),
        content,
        modified: metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs()),
        truncated,
    }))
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Error,
    /// couldn't be checked, e.g. an earlier check failed
    Skip,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// the frontend shows modLoaderTab.diagnostics.checks.<id>.<status>
    pub id: &'static str,
    pub status: CheckStatus,
    /// a path, a count... passed to the message as {detail}
    pub detail: Option<String>,
    /// an action the frontend can offer to fix it
    pub fix: Option<&'static str>,
}

impl Check {
    fn new(id: &'static str, status: CheckStatus) -> Self {
        Self { id, status, detail: None, fix: None }
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    fn fix(mut self, fix: &'static str) -> Self {
        self.fix = Some(fix);
        self
    }
}

/// what Doorstop reads from doorstop_config.ini, for the 3.x and 4.x key names
#[derive(Debug, Default, PartialEq)]
struct DoorstopConfig {
    enabled: Option<bool>,
    target_assembly: Option<String>,
}

fn parse_doorstop_config(text: &str) -> DoorstopConfig {
    let mut config = DoorstopConfig::default();
    for line in text.lines().map(str::trim) {
        if line.starts_with(['#', ';', '[']) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "enabled" => config.enabled = Some(value.eq_ignore_ascii_case("true")),
            "target_assembly" | "targetassembly" => {
                config.target_assembly = Some(value.to_string())
            }
            _ => {}
        }
    }
    config
}

/// what the end of LogOutput.log says about the last game start
#[derive(Debug, Default, PartialEq)]
struct LogSummary {
    browndustx_loaded: bool,
    errors: usize,
}

fn summarize_log(content: &str) -> LogSummary {
    let mut summary = LogSummary::default();
    for line in content.lines() {
        // [Info   :   BepInEx] Loading [BrownDustX 2.0.1]
        let Some(header) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) else {
            continue;
        };
        let (level_and_source, message) = (header.0, header.1);
        let (level, source) = level_and_source.split_once(':').unwrap_or((level_and_source, ""));
        let level = level.trim();
        let is_error = level.eq_ignore_ascii_case("error") || level.eq_ignore_ascii_case("fatal");
        if is_error {
            summary.errors += 1;
        }
        let message = message.trim_start();
        if is_browndustx_line(message, "Loading [BrownDustX ") {
            summary.browndustx_loaded = true;
        }
        // BepInEx logs "Loading" before it loads the plugin, and this line when that fails
        // [Error  :   BepInEx] Error loading [BrownDustX 2.0.1] : reason
        if is_error && source.trim() == "BepInEx" && is_browndustx_line(message, "Error loading [BrownDustX ") {
            summary.browndustx_loaded = false;
        }
    }
    summary
}

/// the plugin itself, not "BrownDustX Special Content" or other add-ons: a version number follows the name
fn is_browndustx_line(message: &str, start: &str) -> bool {
    message
        .strip_prefix(start)
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// the Wine side, worked out by the caller (it depends on the launch settings)
#[cfg_attr(windows, allow(dead_code))]
pub enum WinhttpOverride {
    /// set through WINEDLLOVERRIDES at every launch (manual mode)
    SetAtLaunch,
    /// read from the prefix's user.reg
    Prefix { prefix: PathBuf, set: Option<bool> },
    /// no prefix found for this game folder
    UnknownPrefix,
}

pub struct Options {
    pub use_game_folder_as_staging: bool,
    /// None on Windows, where there is no Wine
    pub winhttp: Option<WinhttpOverride>,
}

pub fn run(game_dir: Option<&Path>, options: &Options) -> Vec<Check> {
    use CheckStatus::*;

    let mut checks = Vec::new();
    let Some(game_dir) = game_dir.filter(|dir| is_game_dir(dir)) else {
        let check = Check::new("gameDirectory", Error);
        checks.push(match game_dir {
            Some(dir) => check.detail(dir.to_string_lossy()),
            None => check,
        });
        return checks;
    };
    checks.push(Check::new("gameDirectory", Ok).detail(game_dir.to_string_lossy()));

    let bepinex_installed = game_dir.join("BepInEx/core").is_dir();
    checks.push(Check::new("bepinex", if bepinex_installed { Ok } else { Error }));

    let doorstop_dll = game_dir.join("winhttp.dll").is_file();
    checks.push(Check::new("doorstopDll", if doorstop_dll { Ok } else { Error }));

    let config_path = game_dir.join("doorstop_config.ini");
    checks.push(match std::fs::read_to_string(&config_path) {
        Err(_) => Check::new("doorstopConfig", Error).detail("doorstop_config.ini"),
        Result::Ok(text) => {
            let config = parse_doorstop_config(&text);
            match (config.enabled, config.target_assembly) {
                (Some(false), _) => Check::new("doorstopDisabled", Error),
                (_, Some(target)) if !game_dir.join(target.replace('\\', "/")).is_file() => {
                    Check::new("doorstopTarget", Error).detail(target)
                }
                _ => Check::new("doorstopConfig", Ok),
            }
        }
    });

    let bdx_installed = game_dir.join(BDX_DLL).is_file();
    checks.push(Check::new("browndustx", if bdx_installed { Ok } else { Error }));

    if !options.use_game_folder_as_staging {
        let synced = game_dir.join(BD2MM_DIR).exists();
        checks.push(Check::new("modsSynced", if synced { Ok } else { Warn }));
    }

    if let Some(winhttp) = &options.winhttp {
        checks.push(match winhttp {
            WinhttpOverride::SetAtLaunch => Check::new("winhttpOverride", Ok).detail("WINEDLLOVERRIDES"),
            WinhttpOverride::UnknownPrefix => Check::new("winhttpOverride", Skip),
            WinhttpOverride::Prefix { prefix, set } => {
                let prefix = prefix.to_string_lossy().to_string();
                match set {
                    Some(true) => Check::new("winhttpOverride", Ok).detail(prefix),
                    Some(false) => {
                        let check = Check::new("winhttpOverride", Error).detail(prefix);
                        // the override is only written when winhttp.dll is there
                        if doorstop_dll { check.fix("winhttpOverride") } else { check }
                    }
                    None => Check::new("winhttpOverride", Skip).detail(prefix),
                }
            }
        });
    }

    match read_bepinex_log(game_dir) {
        Result::Ok(Some(log)) => {
            let summary = summarize_log(&log.content);
            checks.push(Check::new("bepinexLog", Ok));
            if bdx_installed {
                let status = if summary.browndustx_loaded {
                    Ok
                } else if log.truncated {
                    // only the end of a long log was read, the startup lines may be cut off
                    Skip
                } else {
                    Error
                };
                checks.push(Check::new("browndustxLoaded", status));
            }
            checks.push(match summary.errors {
                0 => Check::new("logErrors", Ok),
                count => Check::new("logErrors", Warn).detail(count.to_string()),
            });
        }
        // BepInEx never started: Doorstop wasn't loaded, or the game was never launched
        Result::Ok(None) => checks.push(Check::new(
            "bepinexLog",
            if bepinex_installed { Warn } else { Skip },
        )),
        Err(error) => checks.push(Check::new("bepinexLog", Error).detail(error.to_string())),
    }

    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parses_doorstop_3_and_4_configs() {
        let v4 = "[General]\n# Enable Doorstop?\nenabled = true\ntarget_assembly = BepInEx\\core\\BepInEx.Preloader.dll\n";
        assert_eq!(
            parse_doorstop_config(v4),
            DoorstopConfig {
                enabled: Some(true),
                target_assembly: Some("BepInEx\\core\\BepInEx.Preloader.dll".into())
            }
        );
        let v3 = "[UnityDoorstop]\nenabled=false\ntargetAssembly=BepInEx\\core\\BepInEx.Preloader.dll\n";
        assert_eq!(parse_doorstop_config(v3).enabled, Some(false));
        assert!(parse_doorstop_config(v3).target_assembly.is_some());
    }

    #[test]
    fn summarizes_bepinex_log() {
        let log = "\
[Message:   BepInEx] BepInEx 5.4.22.0 - BrownDust II
[Info   :   BepInEx] Loading [BrownDustX 2.0.1]
[Error  :BrownDustX] Failed to load mod foo
[Fatal  :   BepInEx] boom
[Warning:   BepInEx] not an error
plain text line";
        assert_eq!(
            summarize_log(log),
            LogSummary { browndustx_loaded: true, errors: 2 }
        );
        assert_eq!(summarize_log(""), LogSummary::default());
        let addon_only = "[Info   :   BepInEx] Loading [BrownDustX Special Content 1.0.0]";
        assert!(!summarize_log(addon_only).browndustx_loaded);
    }

    fn game(dir: &Path) {
        fs::create_dir_all(dir.join("BrownDust II_Data")).unwrap();
        fs::write(dir.join("BrownDust II.exe"), "").unwrap();
    }

    fn statuses(checks: &[Check]) -> Vec<(&str, CheckStatus)> {
        checks.iter().map(|check| (check.id, check.status)).collect()
    }

    const NO_WINE: Options = Options { use_game_folder_as_staging: false, winhttp: None };

    #[test]
    fn stops_without_a_game_folder() {
        assert_eq!(statuses(&run(None, &NO_WINE)), [("gameDirectory", CheckStatus::Error)]);
    }

    #[test]
    fn bare_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        game(tmp.path());
        use CheckStatus::*;
        assert_eq!(
            statuses(&run(Some(tmp.path()), &NO_WINE)),
            [
                ("gameDirectory", Ok),
                ("bepinex", Error),
                ("doorstopDll", Error),
                ("doorstopConfig", Error),
                ("browndustx", Error),
                ("modsSynced", Warn),
                ("bepinexLog", Skip),
            ]
        );
    }

    #[test]
    fn working_install() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        game(dir);
        fs::create_dir_all(dir.join("BepInEx/core")).unwrap();
        fs::write(dir.join("BepInEx/core/BepInEx.Preloader.dll"), "").unwrap();
        fs::write(dir.join("winhttp.dll"), "").unwrap();
        fs::write(
            dir.join("doorstop_config.ini"),
            "[General]\nenabled = true\ntarget_assembly = BepInEx\\core\\BepInEx.Preloader.dll\n",
        )
        .unwrap();
        fs::create_dir_all(dir.join(BD2MM_DIR)).unwrap();
        fs::write(dir.join(BDX_DLL), "").unwrap();
        fs::write(dir.join(BEPINEX_LOG), "[Info   :   BepInEx] Loading [BrownDustX 2.0.1]\n").unwrap();

        let options = Options {
            use_game_folder_as_staging: false,
            winhttp: Some(WinhttpOverride::Prefix { prefix: dir.into(), set: Some(false) }),
        };
        let checks = run(Some(dir), &options);
        use CheckStatus::*;
        assert_eq!(
            statuses(&checks),
            [
                ("gameDirectory", Ok),
                ("bepinex", Ok),
                ("doorstopDll", Ok),
                ("doorstopConfig", Ok),
                ("browndustx", Ok),
                ("modsSynced", Ok),
                ("winhttpOverride", Error),
                ("bepinexLog", Ok),
                ("browndustxLoaded", Ok),
                ("logErrors", Ok),
            ]
        );
        assert_eq!(checks[6].fix, Some("winhttpOverride"));
    }

    #[test]
    fn missing_doorstop_target_and_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        game(dir);
        fs::write(dir.join("doorstop_config.ini"), "targetAssembly=BepInEx\\core\\missing.dll\n").unwrap();
        let check = run(Some(dir), &NO_WINE).into_iter().find(|c| c.id == "doorstopTarget").unwrap();
        assert_eq!(check.detail.as_deref(), Some("BepInEx\\core\\missing.dll"));

        fs::write(dir.join("doorstop_config.ini"), "enabled=false\n").unwrap();
        assert!(run(Some(dir), &NO_WINE).iter().any(|c| c.id == "doorstopDisabled"));
    }

    #[test]
    fn reads_only_the_end_of_a_long_log() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("BepInEx")).unwrap();
        let line = "[Info   :   BepInEx] padding padding padding\n";
        let mut text = line.repeat((MAX_LOG_BYTES as usize / line.len()) + 10);
        text.push_str("last line\n");
        fs::write(tmp.path().join(BEPINEX_LOG), &text).unwrap();

        let log = read_bepinex_log(tmp.path()).unwrap().unwrap();
        assert!(log.truncated);
        assert!(log.content.starts_with('['));
        assert!(log.content.ends_with("last line\n"));
        assert!(read_bepinex_log(&tmp.path().join("nope")).unwrap().is_none());
    }
}
