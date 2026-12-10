pub mod cache;
pub mod find;
pub mod plan;
pub mod renderer;

fn only_from(webview: &tauri::Webview, label: &str) -> Result<(), String> {
    if webview.label() == label {
        Ok(())
    } else {
        Err(format!("Not allowed from the {} window", webview.label()))
    }
}
