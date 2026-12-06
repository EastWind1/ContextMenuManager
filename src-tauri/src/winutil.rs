//! Small Windows helpers: indirect resource strings, environment expansion,
//! command line -> executable extraction, elevation and Explorer helpers.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, GetFileAttributesW, SetFileAttributesW,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, SHLoadIndirectString, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn to_wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value
        .as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn from_wide(value: &[u16]) -> String {
    let end = value.iter().position(|c| *c == 0).unwrap_or(value.len());
    OsString::from_wide(&value[..end])
        .to_string_lossy()
        .into_owned()
}

/// Resolve values such as `@%SystemRoot%\system32\shell32.dll,-8506`.
pub fn resource_string(value: &str) -> String {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return String::new();
    }
    if !value.starts_with('@') {
        return value.to_owned();
    }
    // UWP resource references cannot be resolved by SHLoadIndirectString.
    if value.starts_with("@{") {
        return value.trim_start_matches('@').to_owned();
    }
    let source = to_wide(value);
    let mut buffer = vec![0u16; 2048];
    let hr = unsafe {
        SHLoadIndirectString(
            source.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            std::ptr::null_mut(),
        )
    };
    if hr >= 0 {
        let text = from_wide(&buffer);
        if !text.trim().is_empty() {
            return text;
        }
    }
    // A resource string such as `@windows.storage.dll,-8496` still gives the
    // user useful information when the resource cannot be loaded.
    value
        .trim_start_matches('@')
        .rsplit_once(',')
        .and_then(|(_, id)| known_resource_name(id.trim()))
        .map(str::to_owned)
        .unwrap_or_else(|| value.trim_start_matches('@').to_owned())
}

fn known_resource_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "8496" => "打开",
        "8497" => "打印",
        "8498" => "播放",
        "8499" => "预览",
        "8502" => "浏览",
        "8503" => "查找",
        "8505" => "以管理员身份运行",
        "8516" => "编辑",
        "-9309" => "驱动器（发送到）",
        "-8553" => "属性（回收站）",
        "-8556" => "映射网络驱动器",
        "-8557" => "断开网络驱动器",
        "-5383" => "在应用商店中查找应用",
        _ => return None,
    })
}

pub fn expand_env(value: &str) -> String {
    if !value.contains('%') {
        return value.to_owned();
    }
    unsafe extern "system" {
        fn ExpandEnvironmentStringsW(lp_src: *const u16, lp_dst: *mut u16, n_size: u32) -> u32;
    }
    let source = to_wide(value);
    let mut buffer = vec![0u16; 2048];
    let len = unsafe {
        ExpandEnvironmentStringsW(source.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    };
    if len == 0 || len as usize > buffer.len() {
        return value.to_owned();
    }
    from_wide(&buffer)
}

fn path_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        for part in path.split(';') {
            if !part.trim().is_empty() {
                dirs.push(PathBuf::from(part.trim()));
            }
        }
    }
    if let Ok(system_root) = std::env::var("SystemRoot") {
        dirs.push(PathBuf::from(&system_root).join("System32"));
        dirs.push(PathBuf::from(&system_root));
    }
    dirs
}

/// Friendly counterpart of the original `ObjectPath.GetFullFilePath`.
pub fn get_full_file_path(name: &str) -> Option<PathBuf> {
    let name = name.trim().trim_matches('"').trim_end_matches(',');
    if name.is_empty() || name.contains(['?', '*', '<', '>', '|']) {
        return None;
    }
    let expanded = expand_env(name);
    let path = Path::new(&expanded);
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let has_separator = expanded.contains('\\') || expanded.contains('/') || expanded.contains(':');
    for suffix in ["", ".exe"] {
        let candidate = format!("{expanded}{suffix}");
        let candidate_path = Path::new(&candidate);
        if candidate_path.is_file() {
            return Some(candidate_path.to_path_buf());
        }
        if !has_separator {
            for dir in path_search_dirs() {
                let candidate = dir.join(&candidate);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    // App Paths (HKLM and HKCU).
    if !has_separator {
        for suffix in ["", ".exe"] {
            let app_name = format!("{expanded}{suffix}");
            for (hive, base) in [
                (
                    winreg::enums::HKEY_LOCAL_MACHINE,
                    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
                ),
                (
                    winreg::enums::HKEY_CURRENT_USER,
                    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
                ),
            ] {
                if let Ok(root) =
                    winreg::RegKey::predef(hive).open_subkey(format!("{base}\\{app_name}"))
                {
                    if let Ok(value) = root.get_value::<String, _>("") {
                        let value = expand_env(value.trim_matches('"'));
                        if Path::new(&value).is_file() {
                            return Some(PathBuf::from(value));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Try hard to pull an existing executable out of a shell command line.
pub fn extract_file_path(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    if command.is_empty() {
        return None;
    }
    let expanded = expand_env(command).replace("\\\\", "\\");

    // Quoted executable, possibly followed by arguments.
    if let Some(rest) = expanded.trim_start().strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            if let Some(path) = get_full_file_path(&rest[..end]) {
                return Some(path);
            }
        }
    }

    // Each quoted part, in order.
    for part in expanded.split('"') {
        let part = part.trim().trim_end_matches(',');
        if !part.is_empty() {
            if let Some(path) = get_full_file_path(part) {
                return Some(path);
            }
        }
    }

    // Progressively remove arguments.  This handles both
    // `C:\Program Files\App\app.exe /foo` and `app.exe --flag`.
    for segment in expanded.split([',', ';']) {
        let words: Vec<&str> = segment.split_whitespace().collect();
        for count in (1..=words.len()).rev() {
            let candidate = words[..count].join(" ");
            if candidate.starts_with('%') {
                continue;
            }
            if let Some(path) = get_full_file_path(&candidate) {
                return Some(path);
            }
        }
    }
    None
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn elevate() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let operation = to_wide("runas");
    let file = to_wide(exe.as_os_str());
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        Err("无法请求管理员权限（UAC 被取消或启动失败）".to_owned())
    } else {
        Ok(())
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    let operation = to_wide("open");
    let file = to_wide(url);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        Err("无法打开链接".to_owned())
    } else {
        Ok(())
    }
}

pub fn open_folder(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("文件或目录不存在：{}", path.display()),
        ));
    }
    let mut command = std::process::Command::new("explorer.exe");
    if path.is_file() {
        // `/select,<path>` must be passed as one raw argument with the path
        // quoted inside it; otherwise Explorer treats `C:\Program Files\...`
        // as multiple parameters.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
    } else {
        command.arg(path);
    }
    command.spawn()?;
    Ok(())
}

pub fn restart_explorer() -> std::io::Result<()> {
    let _ = std::process::Command::new("taskkill.exe")
        .args(["/f", "/im", "explorer.exe"])
        .status();
    std::process::Command::new("explorer.exe").spawn()?;
    Ok(())
}

pub fn open_send_to_folder() -> std::io::Result<()> {
    let path = send_to_dir();
    std::fs::create_dir_all(&path)?;
    open_folder(&path)
}

pub fn send_to_dir() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    appdata.join("Microsoft\\Windows\\SendTo")
}

pub fn winx_dir() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    local.join("Microsoft\\Windows\\WinX")
}

pub fn config_dir() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    appdata.join("ContextMenuManagerRS")
}

pub fn is_hidden(path: &Path) -> bool {
    let wide = to_wide(path.as_os_str());
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    attrs != u32::MAX && (attrs & FILE_ATTRIBUTE_HIDDEN) != 0
}

pub fn set_hidden(path: &Path, hidden: bool) -> std::io::Result<()> {
    let wide = to_wide(path.as_os_str());
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == u32::MAX {
        return Err(std::io::Error::last_os_error());
    }
    let new_attrs = if hidden {
        attrs | FILE_ATTRIBUTE_HIDDEN
    } else {
        attrs & !FILE_ATTRIBUTE_HIDDEN
    };
    if unsafe { SetFileAttributesW(wide.as_ptr(), new_attrs) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn run_as_admin_hint() -> &'static str {
    if is_admin() {
        "管理员模式"
    } else {
        "普通权限（部分系统项可能无法修改）"
    }
}
