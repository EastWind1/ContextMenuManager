//! Detects context menus registered by packaged (Appx/MSIX) applications.
//!
//! Windows 11 exposes packaged shell context menus through
//! `HKCR\PackagedCom\ClassIndex` plus the package's `AppxManifest.xml`
//! (`windows.fileExplorerContextMenus`). These do not appear under the classic
//! `shell` / `ShellEx` registry locations, so a traditional scanner misses
//! entries such as AMD Software: Adrenalin Edition.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use winreg::enums::{
    HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE,
};
use winreg::RegKey;

use crate::config::Settings;
use crate::scan::{is_graphic_text, ItemKind, MenuItem, ToggleKind};
use crate::scenes::SceneId;
use crate::winutil;

const AMD_PACKAGED_CLSID: &str = "{6767B3BC-8FF7-11EC-B909-0242AC120002}";
const PACKAGED_BACKUP_FILE: &str = "packaged_backup.json";

static BACKUP_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
struct PackagedMenu {
    clsid: String,
    package: String,
    item_type: String,
    verb_id: String,
    display_name: String,
    package_display: String,
    com_path: Option<PathBuf>,
    app_path: Option<PathBuf>,
    logo: Option<PathBuf>,
    app_id: Option<String>,
}

#[derive(Default)]
struct ParsedManifest {
    display_name: String,
    app_display: Option<String>,
    com_display: Option<String>,
    logo: Option<String>,
    app_exe: Option<String>,
    app_id: Option<String>,
    com_paths: HashMap<String, String>,
    items: Vec<(String, String, String)>,
}

/// Return packaged context menu entries relevant to the given scene.
pub fn scan_packaged(scene: SceneId, settings: &Settings) -> Vec<MenuItem> {
    packaged_menus()
        .iter()
        .filter(|menu| scene_matches(scene, &menu.item_type, settings))
        .map(PackagedMenu::to_item)
        .collect()
}

fn packaged_menus() -> &'static [PackagedMenu] {
    static CACHE: OnceLock<Vec<PackagedMenu>> = OnceLock::new();
    CACHE.get_or_init(discover)
}

fn scene_matches(scene: SceneId, item_type: &str, settings: &Settings) -> bool {
    let is = |value: &str| item_type.eq_ignore_ascii_case(value);
    match scene {
        SceneId::Background => is("Directory\\Background"),
        SceneId::Desktop => {
            is("DesktopBackground")
                || (settings.merge_desktop_background && is("Directory\\Background"))
        }
        SceneId::DriverCheck => is("Directory\\Background") || is("DesktopBackground"),
        SceneId::File => is("*") || is("AllFilesystemObjects"),
        SceneId::Folder => is("Directory") || is("Folder") || is("AllFilesystemObjects"),
        SceneId::Directory => is("Directory") || is("AllFilesystemObjects"),
        SceneId::AllObjects => {
            is("*") || is("Directory") || is("Folder") || is("AllFilesystemObjects")
        }
        SceneId::Drive => is("Drive"),
        SceneId::Library => is("LibraryFolder"),
        _ => false,
    }
}

impl PackagedMenu {
    fn to_item(&self) -> MenuItem {
        let com_path = self
            .com_path
            .clone()
            .filter(|path| path.is_file())
            .or_else(|| self.app_path.clone().filter(|path| path.is_file()));
        let icon = self
            .logo
            .clone()
            .filter(|path| path.is_file())
            .or_else(|| com_path.clone())
            .map(|path| path.display().to_string());
        let file_path = com_path.or_else(|| self.app_path.clone().filter(|path| path.is_file()));
        let physical_path = format!(
            "HKEY_CLASSES_ROOT\\PackagedCom\\ClassIndex\\{}\\{}",
            self.clsid, self.package
        );
        let text = format!(
            "{} {} {} {}",
            self.display_name,
            self.package,
            self.item_type,
            file_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_default()
        );
        MenuItem {
            uid: format!(
                "packaged:{}:{}:{}",
                self.package.to_lowercase(),
                self.clsid.to_lowercase(),
                self.item_type.to_lowercase()
            ),
            kind: ItemKind::Packaged,
            name: self.display_name.clone(),
            subtitle: format!("打包应用 · {}", self.package_display),
            enabled: is_enabled(&self.package, &self.clsid),
            command: None,
            reg_path: physical_path.clone(),
            physical_paths: vec![physical_path],
            sources: Vec::new(),
            rules: Vec::new(),
            source_labels: vec!["打包应用 · WindowsApps".to_owned()],
            file_path,
            guid: Some(self.clsid.clone()),
            has_submenu: false,
            is_graphic: is_graphic_text(&text),
            modern: true,
            can_toggle: true,
            can_edit: false,
            can_delete: false,
            is_group: false,
            note: Some(
                "由 Windows 打包应用（Appx/MSIX）注册；通过清空/恢复 PackagedCom 的 ApplicationId 启用或禁用。修改需要管理员权限，完成后请重启资源管理器。"
                    .to_owned(),
            ),
            key_name: if self.verb_id.is_empty() {
                self.clsid.clone()
            } else {
                self.verb_id.clone()
            },
            toggle: ToggleKind::Packaged,
            jump: None,
            protected: true,
            icon,
        }
    }
}

fn discover() -> Vec<PackagedMenu> {
    let class_index = match RegKey::predef(HKEY_CLASSES_ROOT).open_subkey("PackagedCom\\ClassIndex")
    {
        Ok(key) => key,
        Err(_) => return Vec::new(),
    };
    let install_root = match windows_apps_dir() {
        Some(path) => path,
        None => return Vec::new(),
    };

    let mut parsed: HashMap<String, Option<ParsedManifest>> = HashMap::new();
    let mut menus: Vec<PackagedMenu> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut amd_package: Option<String> = None;

    for clsid in class_index.enum_keys().flatten() {
        let Ok(clsid_key) = class_index.open_subkey(&clsid) else {
            continue;
        };
        for package in clsid_key.enum_keys().flatten() {
            if package.starts_with("AdvancedMicroDevicesInc-2.AMDRadeonSoftware") {
                amd_package.get_or_insert_with(|| package.clone());
            }
            let manifest = parsed
                .entry(package.clone())
                .or_insert_with(|| read_manifest(&install_root.join(&package)));
            let Some(manifest) = manifest else {
                continue;
            };
            let install_dir = install_root.join(&package);
            let display_name = display_name(&package, manifest);
            let package_display = package_display_name(&package, manifest, &display_name);
            for (item_type, verb_clsid, verb_id) in &manifest.items {
                if !verb_clsid.eq_ignore_ascii_case(&normalize_clsid(&clsid)) {
                    continue;
                }
                let key = format!(
                    "{}:{}",
                    item_type.to_lowercase(),
                    display_name.to_lowercase()
                );
                let com_path = manifest
                    .com_paths
                    .get(&normalize_clsid(verb_clsid))
                    .map(|path| install_dir.join(path));
                let menu = PackagedMenu {
                    clsid: normalize_clsid(&clsid),
                    package: package.clone(),
                    item_type: item_type.clone(),
                    verb_id: verb_id.clone(),
                    display_name: display_name.clone(),
                    package_display: package_display.clone(),
                    com_path,
                    app_path: manifest.app_exe.as_ref().map(|path| install_dir.join(path)),
                    logo: manifest.logo.as_ref().map(|path| install_dir.join(path)),
                    app_id: manifest.app_id.clone(),
                };
                if let Some(&index) = seen.get(&key) {
                    // Prefer an entry that actually resolves an on-disk file.
                    if menus[index].com_path.is_none() && menu.com_path.is_some() {
                        menus[index] = menu;
                    }
                } else {
                    seen.insert(key, menus.len());
                    menus.push(menu);
                }
            }
        }
    }

    // If the manifest cannot be read (or changed format), still show the known
    // AMD packaged entry on systems where the package is installed.
    if !menus
        .iter()
        .any(|menu| menu.clsid.eq_ignore_ascii_case(AMD_PACKAGED_CLSID))
    {
        if let Some(package) = amd_package {
            let install_dir = install_root.join(&package);
            menus.push(PackagedMenu {
                clsid: AMD_PACKAGED_CLSID.to_owned(),
                package,
                item_type: "Directory\\Background".to_owned(),
                verb_id: "Command1".to_owned(),
                display_name: "AMD Software: Adrenalin Edition".to_owned(),
                package_display: "AMD Radeon Software".to_owned(),
                com_path: existing(&install_dir.join("radeonsoftware\\atiacm64.dll")),
                app_path: existing(&install_dir.join("radeonsoftware\\radeonsoftware.exe")),
                logo: existing(&install_dir.join("Assets\\Square44x44Logo.png")),
                app_id: Some("AMDRadeonsoftwareUWP".to_owned()),
            });
        }
    }
    menus
}

fn read_manifest(package_dir: &Path) -> Option<ParsedManifest> {
    let path = package_dir.join("AppxManifest.xml");
    let text = std::fs::read_to_string(path).ok()?;
    if !text.contains("windows.fileExplorerContextMenus") {
        return None;
    }
    let doc = roxmltree::Document::parse(&text).ok()?;
    let mut parsed = ParsedManifest::default();

    if let Some(properties) = doc
        .descendants()
        .find(|node| node.tag_name().name() == "Properties")
    {
        parsed.display_name = child_text(properties, "DisplayName").unwrap_or_default();
        parsed.logo = child_text(properties, "Logo");
    }
    if let Some(visual) = doc
        .descendants()
        .find(|node| node.tag_name().name() == "VisualElements")
    {
        parsed.app_display = visual
            .attribute("DisplayName")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if parsed.logo.is_none() {
            parsed.logo = visual
                .attribute("Square44x44Logo")
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned);
        }
    }
    if let Some(application) = doc
        .descendants()
        .find(|node| node.tag_name().name() == "Application")
    {
        parsed.app_exe = application
            .attribute("Executable")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        parsed.app_id = application
            .attribute("Id")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
    }
    if let Some(server) = doc
        .descendants()
        .find(|node| node.tag_name().name() == "SurrogateServer")
    {
        parsed.com_display = server
            .attribute("DisplayName")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
    }
    for class in doc
        .descendants()
        .filter(|node| node.tag_name().name() == "Class")
    {
        if let (Some(id), Some(path)) = (class.attribute("Id"), class.attribute("Path")) {
            parsed
                .com_paths
                .insert(normalize_clsid(id), path.trim().to_owned());
        }
    }
    for item_type in doc
        .descendants()
        .filter(|node| node.tag_name().name() == "ItemType")
    {
        let Some(kind) = item_type.attribute("Type") else {
            continue;
        };
        for verb in item_type
            .descendants()
            .filter(|node| node.tag_name().name() == "Verb")
        {
            let Some(clsid) = verb.attribute("Clsid") else {
                continue;
            };
            let id = verb.attribute("Id").unwrap_or_default();
            parsed.items.push((
                kind.trim().to_owned(),
                normalize_clsid(clsid),
                id.trim().to_owned(),
            ));
        }
    }
    if parsed.items.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn child_text(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn display_name(package: &str, manifest: &ParsedManifest) -> String {
    if package.starts_with("AdvancedMicroDevicesInc-2.AMDRadeonSoftware") {
        return "AMD Software: Adrenalin Edition".to_owned();
    }
    for candidate in [
        manifest.app_display.as_deref(),
        Some(manifest.display_name.as_str()),
        manifest.com_display.as_deref(),
        manifest
            .app_exe
            .as_deref()
            .and_then(|path| Path::new(path).file_stem())
            .and_then(|stem| stem.to_str()),
    ] {
        if let Some(name) = candidate
            .map(str::trim)
            .filter(|value| valid_display(value))
        {
            return name.to_owned();
        }
    }
    package_short_name(package)
}

fn package_display_name(package: &str, manifest: &ParsedManifest, fallback: &str) -> String {
    let display = manifest.display_name.trim();
    if valid_display(display) {
        display.to_owned()
    } else if valid_display(fallback) {
        fallback.to_owned()
    } else {
        package_short_name(package)
    }
}

fn valid_display(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && !value.starts_with("ms-resource:")
        && !value.starts_with("@{")
        && !value.contains("DisplayName")
}

fn package_short_name(package: &str) -> String {
    package
        .split('_')
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or(package)
        .to_owned()
}

fn normalize_clsid(value: &str) -> String {
    format!(
        "{{{}}}",
        value
            .trim()
            .trim_matches('{')
            .trim_matches('}')
            .trim()
            .to_uppercase()
    )
}

fn windows_apps_dir() -> Option<PathBuf> {
    std::env::var_os("ProgramW6432")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .map(PathBuf::from)
        .map(|root| root.join("WindowsApps"))
        .filter(|path| path.is_dir())
}

fn existing(path: &Path) -> Option<PathBuf> {
    path.is_file().then(|| path.to_path_buf())
}

/* ---------------------------- enable / disable ---------------------------- */

/// Enable or disable a packaged context menu by clearing/restoring the
/// `ApplicationId` value of its PackagedCom server registration.
pub fn set_enabled(item: &MenuItem, enabled: bool) -> Result<(), String> {
    let package =
        package_from_item(item).ok_or_else(|| "无法从菜单项解析打包应用名称".to_owned())?;
    let clsid = item
        .guid
        .as_deref()
        .ok_or_else(|| "打包应用菜单缺少 CLSID".to_owned())?;
    let key = server_key(&package, clsid, KEY_READ | KEY_WRITE).ok_or_else(|| {
        "无法打开打包应用注册键。请确认应用仍已安装，并以管理员身份重新启动本程序。".to_owned()
    })?;

    if enabled {
        let original = load_backup(&package, clsid)
            .or_else(|| fallback_application_id(&package))
            .ok_or_else(|| {
                "找不到原始 ApplicationId，无法恢复；请重新注册或重装该应用。".to_owned()
            })?;
        key.set_value("ApplicationId", &original)
            .map_err(map_io_error)?;
    } else {
        if let Ok(original) = key.get_value::<String, _>("ApplicationId") {
            if !original.trim().is_empty() {
                save_backup(&package, clsid, &original)?;
            }
        }
        let empty = String::new();
        key.set_value("ApplicationId", &empty)
            .map_err(map_io_error)?;
    }
    Ok(())
}

pub fn is_enabled(package: &str, clsid: &str) -> bool {
    application_id(package, clsid)
        .map(|value| !value.trim().is_empty())
        .unwrap_or(true)
}

fn application_id(package: &str, clsid: &str) -> Option<String> {
    let key = server_key(package, clsid, KEY_READ)?;
    key.get_value::<String, _>("ApplicationId").ok()
}

fn server_key(package: &str, clsid: &str, access: u32) -> Option<RegKey> {
    let server = server_id(package, clsid);
    for (root, base) in [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Classes\\PackagedCom\\Package",
        ),
        (HKEY_CURRENT_USER, "Software\\Classes\\PackagedCom\\Package"),
    ] {
        let path = format!("{base}\\{package}\\Server\\{server}");
        if let Ok(key) = RegKey::predef(root).open_subkey_with_flags(&path, access) {
            return Some(key);
        }
    }
    None
}

fn server_id(package: &str, clsid: &str) -> u32 {
    for (root, base) in [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Classes\\PackagedCom\\Package",
        ),
        (HKEY_CURRENT_USER, "Software\\Classes\\PackagedCom\\Package"),
    ] {
        let path = format!("{base}\\{package}\\Class\\{clsid}");
        if let Ok(key) = RegKey::predef(root).open_subkey_with_flags(&path, KEY_READ) {
            if let Ok(server) = key.get_value::<u32, _>("ServerId") {
                return server;
            }
        }
    }
    0
}

fn package_from_item(item: &MenuItem) -> Option<String> {
    item.physical_paths
        .first()
        .and_then(|path| path.rsplit_once('\\'))
        .map(|(_, package)| package.trim().to_owned())
        .filter(|package| !package.is_empty())
        .or_else(|| {
            item.uid
                .strip_prefix("packaged:")
                .and_then(|rest| rest.split(':').next())
                .map(str::to_owned)
        })
}

fn fallback_application_id(package: &str) -> Option<String> {
    packaged_menus()
        .iter()
        .find(|menu| menu.package.eq_ignore_ascii_case(package))
        .and_then(|menu| menu.app_id.clone())
}

fn backup_path() -> PathBuf {
    winutil::config_dir().join(PACKAGED_BACKUP_FILE)
}

fn backup_key(package: &str, clsid: &str) -> String {
    format!("{package}|{clsid}")
}

fn load_backups() -> HashMap<String, String> {
    std::fs::read_to_string(backup_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn load_backup(package: &str, clsid: &str) -> Option<String> {
    load_backups().remove(&backup_key(package, clsid))
}

fn save_backup(package: &str, clsid: &str, value: &str) -> Result<(), String> {
    let _guard = BACKUP_LOCK.lock().unwrap();
    let mut backups = load_backups();
    backups.insert(backup_key(package, clsid), value.to_owned());
    let dir = winutil::config_dir();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let text = serde_json::to_string_pretty(&backups).map_err(|error| error.to_string())?;
    std::fs::write(backup_path(), text).map_err(|error| error.to_string())
}

fn map_io_error(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        "需要管理员权限才能修改打包应用注册；请点击“提权”并以管理员身份重新启动本程序。".to_owned()
    } else {
        error.to_string()
    }
}
