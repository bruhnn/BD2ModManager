use std::time::Duration;

use tauri::Manager;

use super::only_from;

pub const RENDERER_LABEL: &str = "thumbnail-renderer";

const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

static RENDERER_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tauri::command]
pub async fn start_thumbnail_renderer(
    app: tauri::AppHandle,
    webview: tauri::Webview,
) -> Result<bool, String> {
    only_from(&webview, "main")?;

    let _lock = RENDERER_LOCK.lock().await;

    if app.get_webview_window(RENDERER_LABEL).is_some() {
        return Ok(false);
    }

    let url = tauri::WebviewUrl::App("thumbnail-renderer.html".into());

    let window = tauri::WebviewWindowBuilder::new(&app, RENDERER_LABEL, url)
        .title("Thumbnail renderer")
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .inner_size(64.0, 64.0)
        .build()
        .map_err(|e| e.to_string())?;

    if app.get_webview_window("main").is_none() {
        let _ = window.destroy();
        return Err("The main window is closed".into());
    }

    Ok(true)
}

#[tauri::command]
pub async fn stop_thumbnail_renderer(
    app: tauri::AppHandle,
    webview: tauri::Webview,
) -> Result<(), String> {
    only_from(&webview, "main")?;

    let _lock = RENDERER_LOCK.lock().await;

    let Some(window) = app.get_webview_window(RENDERER_LABEL) else {
        return Ok(());
    };

    let (sender, receiver) = tokio::sync::oneshot::channel();
    let sender = std::sync::Mutex::new(Some(sender));

    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            if let Some(sender) = sender.lock().ok().and_then(|mut sender| sender.take()) {
                let _ = sender.send(());
            }
        }
    });

    #[cfg(target_os = "linux")]
    let _ = window.with_webview(|webview| {
        use webkit2gtk::WebViewExt;
        webview.inner().terminate_web_process();
    });

    window.destroy().map_err(|e| e.to_string())?;

    tokio::time::timeout(CLOSE_TIMEOUT, receiver)
        .await
        .map_err(|_| "The thumbnail renderer took too long to close".to_string())?
        .map_err(|e| e.to_string())
}

pub fn close_thumbnail_renderer(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window(RENDERER_LABEL) else {
        return;
    };

    if let Err(e) = window.destroy() {
        log::warn!("Could not close the thumbnail renderer: {e}");
    }
}
