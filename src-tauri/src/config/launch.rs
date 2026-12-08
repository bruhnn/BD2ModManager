use std::fmt;

use serde::{Deserialize, Serialize};

/// how the game is started on Linux
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LaunchMode {
    /// through the launcher that installed the game (Lutris, Heroic, Steam...)
    #[default]
    Auto,
    /// with the runner and prefix set in the settings
    Manual,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum RunnerKind {
    #[default]
    Wine,
    Proton,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EnvVar {
    pub key: String,
    pub value: String,
}

// values can hold tokens or passwords, keep them out of the logs
impl fmt::Debug for EnvVar {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("EnvVar")
            .field("key", &self.key)
            .field("value", &"***")
            .finish()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LinuxLaunchConfig {
    pub mode: LaunchMode,
    pub runner: RunnerKind,
    /// Wine: a wine binary, a Wine build folder or a command in PATH. Proton: the Proton folder
    pub runner_path: Option<String>,
    /// WINEPREFIX for Wine and umu, the compatdata folder (or its pfx) for Proton
    pub prefix: Option<String>,
    /// start Proton through umu-run instead of the proton script
    pub use_umu: bool,
    /// command put before the runner, e.g. "gamemoderun mangohud"
    pub wrapper: Option<String>,
    pub env: Vec<EnvVar>,
}

impl Default for LinuxLaunchConfig {
    fn default() -> Self {
        Self {
            mode: LaunchMode::Auto,
            runner: RunnerKind::Wine,
            runner_path: None,
            prefix: None,
            use_umu: true,
            wrapper: None,
            env: Vec::new(),
        }
    }
}
