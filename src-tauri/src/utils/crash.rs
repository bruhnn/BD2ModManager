use std::io::Write;
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

#[cfg(windows)]
const ISSUES_URL: &str = "https://github.com/bruhnn/BD2ModManager/issues/new";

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

        log::error!("PANIC in thread '{thread_name}' at {location}: {}", mask_user(&message));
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

    let error = mask_user(error);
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
        let report = build_report(ctx, kind, &error, location, &now);
        let handle = std::thread::Builder::new()
            .name("crash-dialog".to_string())
            .spawn(move || native::show_dialog(&report));
        if let Ok(handle) = handle {
            let _ = handle.join();
        }
    }

    #[cfg(not(windows))]
    let _ = show_dialog;
}

#[cfg(windows)]
struct Report {
    content: String,
    issue_url: String,
    logs_dir: PathBuf,
}

#[cfg(windows)]
fn build_report(ctx: &CrashContext, kind: &str, error: &str, location: &str, now: &str) -> Report {
    let version = env!("CARGO_PKG_VERSION");
    let webview = ctx
        .webview_version
        .clone()
        .unwrap_or_else(|| "NOT FOUND".to_string());

    let details = |error_max: usize| {
        format!(
            "Version: {version}\n\
             System: {}\n\
             WebView2: {webview}\n\
             Time: {now}\n\
             Type: {kind}\n\
             Where: {location}\n\
             Error: {}",
            ctx.os_version,
            truncate(error, error_max),
        )
    };

    let mut content = String::new();
    for hint in hints(error, ctx.webview_version.is_none()) {
        content.push_str(hint);
        content.push_str("\n\n");
    }
    content.push_str(
        "请点击“在 GitHub 上报告”，并附上此窗口的截图和 crash.log 文件。\n\
         Click \"Report on GitHub\" and attach a screenshot of this window and crash.log.\n\n",
    );
    content.push_str("------------------------------\n");
    content.push_str(&details(400));
    content.push_str("\n------------------------------");

    let title = format!("Crash: {}", truncate(error, 80));
    let body = format!(
        "**Crash report**\n\n```\n{}\n```\n\n\
         Please attach `crash.log` (click \"Open log folder\" in the error window).\n\n\
         **What were you doing when it happened?**\n\n",
        details(1500),
    );
    let encode = |s: &str| {
        percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
    };
    let issue_url = format!("{ISSUES_URL}?title={}&body={}", encode(&title), encode(&body));

    Report {
        content,
        issue_url,
        logs_dir: ctx.logs_dir.clone(),
    }
}

#[cfg(windows)]
fn hints(error: &str, webview_missing: bool) -> Vec<&'static str> {
    let mut hints = Vec::new();

    if error.contains("(os error 5)") || error.contains("PermissionDenied") {
        hints.push(
            "拒绝访问：Windows 不允许 BD2ModManager 写入下方错误中显示的位置。\n\
             解决方法：\n\
             1. 将 BD2ModManager 移到普通文件夹，例如 D:\\BD2ModManager（不要放在 C:\\Program Files 等系统文件夹中）。\n\
             2. 如果开启了“受控文件夹访问”，请允许 BD2ModManager.exe：Windows 安全中心 > 病毒和威胁防护 > 勒索软件防护。\n\
             3. 确认该文件夹不是只读的，且没有被杀毒软件拦截。\n\n\
             Access denied: Windows won't let BD2ModManager write to the location shown in the error below.\n\
             How to fix:\n\
             1. Move BD2ModManager to a normal folder such as D:\\BD2ModManager (not C:\\Program Files or another system folder).\n\
             2. If \"Controlled folder access\" is on, allow BD2ModManager.exe: Windows Security > Virus & threat protection > Ransomware protection.\n\
             3. Make sure the folder isn't read-only and isn't blocked by antivirus.",
        );
    }

    if error.contains("(os error 32)") || error.contains("(os error 33)") {
        hints.push(
            "文件正被其他程序使用。请关闭其他正在运行的 BD2ModManager 后重试，杀毒软件也可能导致此问题。\n\
             A file is being used by another program. Close any other running BD2ModManager and try again. Antivirus software can also cause this.",
        );
    }

    if error.contains("(os error 112)") || error.contains("(os error 39)") {
        hints.push(
            "磁盘空间不足。请释放一些空间后重试。\n\
             The disk is full. Free up some space and try again.",
        );
    }

    if webview_missing {
        hints.push(
            "未检测到 WebView2，请安装 Microsoft Edge WebView2 Runtime 后重试。\n\
             WebView2 was not found. Install Microsoft Edge WebView2 Runtime and try again.",
        );
    }

    hints
}

#[cfg(windows)]
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}...", text.chars().take(max).collect::<String>())
    }
}

fn mask_user(text: &str) -> String {
    match std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        Ok(home) if home.len() > 3 => text.replace(&home, "%USERPROFILE%"),
        _ => text.to_string(),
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

    if display.is_empty() {
        format!("{name} ({build}.{ubr})")
    } else {
        format!("{name} {display} ({build}.{ubr})")
    }
}

#[cfg(not(windows))]
fn os_version() -> String {
    std::env::consts::OS.to_string()
}

#[cfg(windows)]
mod native {
    use super::Report;
    use windows_sys::core::HRESULT;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetUnhandledExceptionFilter, EXCEPTION_POINTERS,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GetProcAddress, LoadLibraryW,
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    use windows_sys::Win32::UI::Controls::{
        TASKDIALOGCONFIG, TASKDIALOG_BUTTON, TDCBF_CLOSE_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION,
        TDF_SIZE_TO_CONTENT, TDN_BUTTON_CLICKED, TD_ERROR_ICON,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONERROR, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, SW_SHOWNORMAL,
    };

    const BUTTON_OPEN_LOGS: i32 = 100;
    const BUTTON_REPORT: i32 = 101;

    type TaskDialogIndirectFn =
        unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut i32) -> HRESULT;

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

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open(target: &str) {
        let operation = wide("open");
        let target = wide(target);
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    unsafe extern "system" fn callback(
        _hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        _lparam: LPARAM,
        data: isize,
    ) -> HRESULT {
        if msg as i32 != TDN_BUTTON_CLICKED {
            return 0;
        }
        let report = unsafe { &*(data as *const Report) };
        match wparam as i32 {
            BUTTON_OPEN_LOGS => {
                open(&report.logs_dir.to_string_lossy());
                1
            }
            BUTTON_REPORT => {
                open(&report.issue_url);
                1
            }
            _ => 0,
        }
    }

    fn task_dialog_indirect() -> Option<TaskDialogIndirectFn> {
        let library = wide("comctl32.dll");
        unsafe {
            let module = LoadLibraryW(library.as_ptr());
            if module.is_null() {
                return None;
            }
            let proc = GetProcAddress(module, c"TaskDialogIndirect".as_ptr() as *const u8)?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                TaskDialogIndirectFn,
            >(proc))
        }
    }

    pub fn show_dialog(report: &Report) {
        let title = wide("BD2ModManager - Error");
        let instruction = wide(
            "BD2ModManager 遇到错误，需要关闭\nBD2ModManager ran into an error and has to close",
        );
        let content = wide(&report.content);
        let open_logs = wide("打开日志文件夹 / Open log folder");
        let report_issue = wide("在 GitHub 上报告 / Report on GitHub");
        let buttons = [
            TASKDIALOG_BUTTON {
                nButtonID: BUTTON_OPEN_LOGS,
                pszButtonText: open_logs.as_ptr(),
            },
            TASKDIALOG_BUTTON {
                nButtonID: BUTTON_REPORT,
                pszButtonText: report_issue.as_ptr(),
            },
        ];

        if let Some(task_dialog) = task_dialog_indirect() {
            let mut config = TASKDIALOGCONFIG::default();
            config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
            config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT;
            config.dwCommonButtons = TDCBF_CLOSE_BUTTON;
            config.pszWindowTitle = title.as_ptr();
            config.Anonymous1.pszMainIcon = TD_ERROR_ICON;
            config.pszMainInstruction = instruction.as_ptr();
            config.pszContent = content.as_ptr();
            config.cButtons = buttons.len() as u32;
            config.pButtons = buttons.as_ptr();
            config.pfCallback = Some(callback);
            config.lpCallbackData = report as *const Report as isize;

            let result = unsafe {
                task_dialog(
                    &config,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if result >= 0 {
                return;
            }
        }

        let text = wide(&format!(
            "BD2ModManager 遇到错误，需要关闭。\n\
             BD2ModManager ran into an error and has to close.\n\n\
             {}\n\n\
             是否打开日志文件夹（crash.log）？\n\
             Open the log folder (crash.log)?",
            report.content
        ));
        let result = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
            )
        };
        if result == IDYES {
            open(&report.logs_dir.to_string_lossy());
        }
    }
}
