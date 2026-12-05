use std::io::Write;
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

struct CrashContext {
    logs_dir: PathBuf,
    os_version: String,
    webview_version: Option<String>,
}

static CONTEXT: OnceLock<CrashContext> = OnceLock::new();
#[cfg(windows)]
static DIALOG_SHOWN: AtomicBool = AtomicBool::new(false);

pub fn install(logs_dir: PathBuf) {
    let _ = CONTEXT.set(CrashContext {
        logs_dir,
        os_version: os_version(),
        webview_version: tauri::webview_version().ok(),
    });

    install_panic_hook();

    #[cfg(windows)]
    native::install();
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_string());
        let location = info
            .location()
            .map(|l| format!("{}:{}", short_path(l.file()), l.line()))
            .unwrap_or_else(|| "unknown".to_string());
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");

        log::error!("PANIC in thread '{thread_name}' at {location}: {message}");
        record(
            "Panic",
            &message,
            &format!("{location} ({thread_name})"),
            thread_name == "main",
        );

        default_hook(info);
    }));
}

fn record(kind: &str, error: &str, location: &str, show_dialog: bool) {
    let Some(ctx) = CONTEXT.get() else {
        return;
    };

    let webview = ctx.webview_version.as_deref().unwrap_or("not found");
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let _ = std::fs::create_dir_all(&ctx.logs_dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ctx.logs_dir.join("crash.log"))
    {
        let _ = writeln!(
            file,
            "[{now}] v{} | {} | WebView2 {webview} | {kind} at {location}: {error}",
            env!("CARGO_PKG_VERSION"),
            ctx.os_version,
        );
    }

    #[cfg(windows)]
    if show_dialog && !DIALOG_SHOWN.swap(true, Ordering::SeqCst) {
        let text = dialog_text(ctx, kind, error, location, &now);
        let logs_dir = ctx.logs_dir.clone();
        let handle = std::thread::Builder::new()
            .name("crash-dialog".to_string())
            .spawn(move || native::show_dialog(&text, &logs_dir));
        if let Ok(handle) = handle {
            let _ = handle.join();
        }
    }

    #[cfg(not(windows))]
    let _ = show_dialog;
}

#[cfg(windows)]
fn dialog_text(ctx: &CrashContext, kind: &str, error: &str, location: &str, now: &str) -> String {
    let error = truncate(error, 400);
    let webview = match &ctx.webview_version {
        Some(v) => v.clone(),
        None => "NOT FOUND".to_string(),
    };
    let webview_hint = if ctx.webview_version.is_none() {
        "\n未检测到 WebView2，请安装 Microsoft Edge WebView2 Runtime 后重试。\n\
         WebView2 was not found. Install Microsoft Edge WebView2 Runtime and try again.\n"
    } else {
        ""
    };

    format!(
        "BD2ModManager 遇到错误，需要关闭。\n\
         BD2ModManager ran into an error and has to close.\n\n\
         请将此窗口的截图和 crash.log 文件发送给 bruhnn，\n\
         或在 github.com/bruhnn/BD2ModManager/issues 提交新问题。\n\
         Please send a screenshot of this window and the crash.log file to bruhnn,\n\
         or open a new issue at github.com/bruhnn/BD2ModManager/issues.\n\
         {webview_hint}\n\
         ------------------------------\n\
         Version: {}\n\
         System: {}\n\
         WebView2: {webview}\n\
         Time: {now}\n\
         Type: {kind}\n\
         Where: {location}\n\
         Error: {error}\n\
         ------------------------------\n\n\
         是否打开日志文件夹（crash.log）？\n\
         Open the log folder (crash.log)?",
        env!("CARGO_PKG_VERSION"),
        ctx.os_version,
    )
}

#[cfg(windows)]
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}...", text.chars().take(max).collect::<String>())
    }
}

fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let start = parts.len().saturating_sub(3);
    parts[start..].join("/")
}

#[cfg(windows)]
fn os_version() -> String {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
    else {
        return "Windows (unknown)".to_string();
    };

    let build: String = key.get_value("CurrentBuildNumber").unwrap_or_default();
    let ubr: u32 = key.get_value("UBR").unwrap_or(0);
    let display: String = key.get_value("DisplayVersion").unwrap_or_default();
    let name = match build.parse::<u32>() {
        Ok(b) if b >= 22000 => "Windows 11",
        Ok(_) => "Windows 10",
        Err(_) => "Windows",
    };

    format!("{name} {display} ({build}.{ubr})")
}

#[cfg(not(windows))]
fn os_version() -> String {
    std::env::consts::OS.to_string()
}

#[cfg(windows)]
mod native {
    use std::path::Path;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetUnhandledExceptionFilter, EXCEPTION_POINTERS,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONERROR, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
    };

    pub fn install() {
        unsafe {
            SetUnhandledExceptionFilter(Some(filter));
        }
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        let record = unsafe { &*(*info).ExceptionRecord };
        let code = record.ExceptionCode as u32;
        let address = record.ExceptionAddress;
        let module = module_name(address as *const u16);

        super::record(
            "Native crash",
            &format!("0x{code:08X} {}", code_name(code)),
            &module,
            true,
        );

        0
    }

    fn module_name(address: *const u16) -> String {
        let mut module = std::ptr::null_mut();
        let mut buf = [0u16; 260];
        unsafe {
            if GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                address,
                &mut module,
            ) == 0
            {
                return "unknown module".to_string();
            }
            let len = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) as usize;
            let path = String::from_utf16_lossy(&buf[..len]);
            path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string()
        }
    }

    fn code_name(code: u32) -> &'static str {
        match code {
            0xC0000005 => "(access violation)",
            0xC00000FD => "(stack overflow)",
            0xC0000409 => "(stack buffer overrun)",
            0xC0000374 => "(heap corruption)",
            0xC000001D => "(illegal instruction)",
            0xC0000135 => "(DLL not found)",
            0xC0000139 => "(entry point not found)",
            0x80000003 => "(breakpoint)",
            _ => "",
        }
    }

    pub fn show_dialog(text: &str, logs_dir: &Path) {
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let text_w = wide(text);
        let title_w = wide("BD2ModManager - Error");

        let result = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text_w.as_ptr(),
                title_w.as_ptr(),
                MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
            )
        };

        if result == IDYES {
            let _ = std::process::Command::new("explorer").arg(logs_dir).spawn();
        }
    }
}
