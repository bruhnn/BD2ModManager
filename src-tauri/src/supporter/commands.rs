use chrono::{DateTime, Utc};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use tauri::Emitter;

use crate::{errors::AppError, supporter::{error::SupporterError, status::{SupporterInfo, SupporterState, SupporterStatus, save_supporter_status}}, utils::commands::get_machine_id};

const API_URL: &str = "https://shy-waterfall-2797.bruhnn.workers.dev";

#[derive(Deserialize)]
struct CheckResponse {
    // payload: String,
    // signature: String,
    is_supporter: bool,
    /// milliseconds
    valid_until: i64,
    token: Option<String>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Deserialize)]
struct RedeemResponse {
    token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RedeemRequest<'a> {
    code: &'a str,
    machine_id: &'a str,
}


#[tauri::command]
pub fn get_supporter_status(supporter_state: tauri::State<SupporterState>) -> SupporterInfo {
    let sup_status = supporter_state.0.lock().unwrap();
    let mut info = SupporterInfo::from(&*sup_status);
    info.is_supporter &= sup_status.valid_until.is_some_and(|value| value > Utc::now());
    info
}

fn machine_id_prefix(machine_id: &str) -> &str {
    machine_id.get(..8).unwrap_or(machine_id)
}

fn http_client() -> Result<reqwest::Client, SupporterError> {
    Ok(reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?)
}

/// asks the server for the current status, then updates the state and session.json
pub async fn refresh_supporter_status(app_handle: &tauri::AppHandle, supporter_state: &SupporterState) -> Result<SupporterInfo, AppError> {
    let machine_id = get_machine_id()?;
    let token = supporter_state.0.lock().unwrap().token.clone();
    // [TODO] after some time add if no token supporter wanst activated

    if cfg!(debug_assertions) {
        info!(
            "Checking supporter status (machine {}, token {})",
            machine_id_prefix(&machine_id),
            if token.is_some() { "saved" } else { "none" },
        );
    }

    let mut request = http_client()?
        .get(format!("{API_URL}/v2/check"))
        .header("X-Machine-ID", &machine_id);

    if let Some(token) = &token {
        request = request.bearer_auth(token);
    }

    let response = request.send().await.map_err(SupporterError::from)?;

    if !response.status().is_success() {
        return Err(SupporterError::BadStatus { status: response.status().as_u16() }.into());
    }

    let data = response.json::<CheckResponse>().await.map_err(SupporterError::from)?;

    if data.token.is_some() {
        if cfg!(debug_assertions) {
            info!("Supporter token received and saved");
        }
    }
    if let Some(reason) = data.reason.as_deref().filter(|_| cfg!(debug_assertions)) {
        warn!("Supporter check returned {reason}");
    }

    let token = match data.reason.as_deref() {
        // the token was revoked or replaced, it will never work again
        Some("tokenInvalid") => None,
        _ => data.token.or(token),
    };

    let supp = SupporterStatus {
        is_supporter: data.is_supporter,
        token,
        valid_until: DateTime::from_timestamp_millis(data.valid_until),
    };

    if cfg!(debug_assertions) {
        info!(
            "Supporter status: {}, valid until {}",
            if supp.is_supporter { "supporter" } else { "not a supporter" },
            supp.valid_until.map(|date| date.to_rfc3339()).unwrap_or_else(|| "unknown".into()),
        );
    }

    *supporter_state.0.lock().unwrap() = supp.clone();
    save_supporter_status(app_handle, &supp);

    let info = SupporterInfo::from(&supp);
    let _  = app_handle.emit("supporter-changed", &info);
    Ok(info)
}

#[tauri::command]
pub async fn check_supporter_status(app_handle: tauri::AppHandle, supporter_state: tauri::State<'_, SupporterState>) -> Result<SupporterInfo, AppError> {
    refresh_supporter_status(&app_handle, &supporter_state).await
}

#[tauri::command]
pub async fn redeem_supporter_code(app_handle: tauri::AppHandle, supporter_state: tauri::State<'_, SupporterState>, code: String) -> Result<SupporterInfo, AppError> {
    let machine_id = get_machine_id()?;

    let response = http_client()?
        .post(format!("{API_URL}/redeem"))
        .json(&RedeemRequest {
            code: code.trim(),
            machine_id: &machine_id,
        })
        .send()
        .await
        .map_err(SupporterError::from)?;

    if !response.status().is_success() {
        let status = response.status().as_u16();
        let error = match response.json::<ErrorResponse>().await {
            Ok(body) => {
                warn!("supporter redeem rejected: {} (status {})", body.error, status);
                SupporterError::from_redeem_code(&body.error)
            }
            Err(_) => SupporterError::BadStatus { status },
        };
        return Err(error.into());
    }

    let data = response.json::<RedeemResponse>().await.map_err(SupporterError::from)?;

    // we need to save the token before anything else can fail: redeeming again would replace it
    {
        let mut status = supporter_state.0.lock().unwrap();
        status.token = Some(data.token);
        save_supporter_status(&app_handle, &status);
    }
    if cfg!(debug_assertions) {
        info!("Supporter code redeemed, token saved");
    }

    refresh_supporter_status(&app_handle, &supporter_state).await
}
