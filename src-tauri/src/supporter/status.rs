use std::sync::Mutex;

use chrono::{DateTime, Utc};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

use crate::{utils::path::get_session_path};

/// Key of the supporter entry inside session.json.
pub const SUPPORTER_STORE_KEY: &str = "supporter";
// pub const SUPPORTER_PUBLIC_KEY: [u8; 32] = [170, 175, 175, 235, 103, 197, 208, 166, 131, 72, 214, 199, 222, 10, 133, 129, 1, 162, 212, 227, 34, 212, 253, 141, 187, 42, 212, 72, 5, 124, 167, 227];

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct SupporterStatus {
    pub is_supporter: bool,
    pub token: Option<String>,
    pub access_until: Option<DateTime<Utc>>,
}

// a simple struct to return to frontend without the token
#[derive(Serialize)]
pub struct SupporterInfo {
    pub is_supporter: bool,
    pub access_until: Option<DateTime<Utc>>
}

impl From<&SupporterStatus> for SupporterInfo {
    fn from(s: &SupporterStatus) -> Self {
        let access_ended = s.access_until.is_some_and(|date| date <= Utc::now());

        Self {
            is_supporter: s.is_supporter && !access_ended,
            access_until: s.access_until
        }
    }
}

#[derive(Default)]
pub struct SupporterState(pub Mutex<SupporterStatus>);


pub fn load_supporter_status(app: &AppHandle) -> SupporterStatus {
    let Some(path) = get_session_path(app) else {
        warn!("could not resolve session path");
        return SupporterStatus::default();
    };

    let store = match app.store(&path) {
        Ok(store) => store,
        Err(e) => {
            warn!("failed to open session store {:?}: {}", path, e);
            return SupporterStatus::default();
        }
    };

    let Some(value) = store.get(SUPPORTER_STORE_KEY) else {
        return SupporterStatus::default();
    };

    let status = match serde_json::from_value::<SupporterStatus>(value) {
        Ok(status) => status,
        Err(e) => {
            warn!("failed to parse supporter status: {}", e);
            return SupporterStatus::default();
        }
    };

    if cfg!(debug_assertions) {
        info!(
            "Saved supporter status: {}, access until {}, token {}",
            if status.is_supporter { "supporter" } else { "not a supporter" },
            status.access_until.map(|date| date.to_rfc3339()).unwrap_or_else(|| "no end".into()),
            if status.token.is_some() { "saved" } else { "none" },
        );
    }

    status
}

pub fn save_supporter_status(app: &AppHandle, status: &SupporterStatus) {
    let Some(path) = get_session_path(app) else {
        warn!("could not resolve session path");
        return;
    };

    let store = match app.store(&path) {
        Ok(store) => store,
        Err(e) => {
            warn!("failed to open session store {:?}: {}", path, e);
            return;
        }
    };

    match serde_json::to_value(status) {
        Ok(value) => store.set(SUPPORTER_STORE_KEY, value),
        Err(e) => {
            warn!("failed to serialize supporter status: {}", e);
            return;
        }
    }

    if let Err(e) = store.save() {
        warn!("failed to save session store {:?}: {}", path, e);
    }
}
