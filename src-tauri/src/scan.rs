//! Reads the registry and produces the flat item lists shown by the UI.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winreg::RegKey;

use crate::config::Settings;
use crate::registry::{self, RegRef, classes_candidates, get_dword, get_string, hkcu_classes};
use crate::scenes::SceneId;
use crate::winutil;

const COMMAND_STORE_PARENT: &str =
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CommandStore";
pub const COMMAND_STORE_REL: &str =
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CommandStore\\shell";
const SYSFILEASSOC: &str = "SystemFileAssociations";
const MENU_PATH_DESKTOP: &str = "DesktopBackground";
const MENU_PATH_BACKGROUND: &str = "Directory\\Background";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Shell,
    ShellEx,
    Rule,
    FileLink,
    NewItem,
    OpenWith,
    WinX,
    WinXGroup,
    Jump,
    Packaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleKind {
    Shell,
    ShellEx,
    Rule,
    FileAttribute,
    OpenWith,
    NewItem,
    Packaged,
    None,
}

#[derive(Clone, Debug)]
pub struct JumpTarget {
    pub scene: SceneId,
    pub extension: Option<String>,
    pub perceived_type: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub uid: String,
    pub kind: ItemKind,
    pub name: String,
    pub subtitle: String,
    pub enabled: bool,
    pub command: Option<String>,
    pub reg_path: String,
    pub physical_paths: Vec<String>,
    pub sources: Vec<RegRef>,
    pub rules: Vec<(RegRef, String)>,
    pub source_labels: Vec<String>,
    pub file_path: Option<PathBuf>,
    pub guid: Option<String>,
    pub has_submenu: bool,
    pub is_graphic: bool,
    pub modern: bool,
    pub can_toggle: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub is_group: bool,
    pub note: Option<String>,
    pub key_name: String,
    pub toggle: ToggleKind,
    pub jump: Option<JumpTarget>,
    pub protected: bool,
    pub icon: Option<String>,
}

impl MenuItem {
    pub fn icon_hint(&self) -> IconHint {
        IconHint {
            icon: self.icon.clone(),
            guid: self.guid.clone(),
            file_path: self.file_path.clone(),
            command: self.command.clone(),
            kind: self.kind,
            key_name: self.key_name.clone(),
        }
    }

    fn merge_from(&mut self, other: MenuItem) {
        for source in other.sources {
            if !self.sources.contains(&source) {
                self.sources.push(source);
            }
        }
        for path in other.physical_paths {
            if !self.physical_paths.contains(&path) {
                self.physical_paths.push(path);
            }
        }
        for label in other.source_labels {
            if !self.source_labels.contains(&label) {
                self.source_labels.push(label);
            }
        }
        self.is_graphic |= other.is_graphic;
        if self.note.is_none() {
            self.note = other.note;
        }
    }

    pub fn source_text(&self) -> String {
        let mut order: Vec<String> = Vec::new();
        let mut groups: HashMap<String, Vec<String>> = HashMap::new();
        for label in &self.source_labels {
            let (root, location) = match label.split_once(" · ") {
                Some((root, location)) => (root.to_owned(), Some(location.to_owned())),
                None => (label.clone(), None),
            };
            if !groups.contains_key(&root) {
                order.push(root.clone());
            }
            let locations = groups.entry(root).or_default();
            if let Some(location) = location {
                if !locations.contains(&location) {
                    locations.push(location);
                }
            }
        }
        order
            .iter()
            .map(|root| match groups.get(root) {
                Some(locations) if !locations.is_empty() => {
                    format!("{root} [{}]", locations.join(" / "))
                }
                _ => root.clone(),
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// The information needed to select an icon without cloning a whole item.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconHint {
    pub icon: Option<String>,
    pub guid: Option<String>,
    pub file_path: Option<PathBuf>,
    pub command: Option<String>,
    pub kind: ItemKind,
    pub key_name: String,
}

pub struct ScanInputs<'a> {
    pub settings: &'a Settings,
    pub custom_extension: &'a str,
    pub perceived_type: &'a str,
    pub directory_type: &'a str,
    pub custom_reg_path: &'a str,
    pub analysis_path: &'a str,
}

pub struct ScanResult {
    pub items: Vec<MenuItem>,
    pub note: String,
}

#[derive(Clone)]
struct ScanRoot {
    display: String,
    physical: RegRef,
    label: String,
    desktop_merge: bool,
}

fn location_tag(reference: &RegRef) -> &'static str {
    use crate::registry::{Hive, View};
    match (reference.hive, reference.view) {
        (Hive::Hkcu, _) => "HKCU",
        (Hive::Hklm, View::Wow32) => "HKLM 32位",
        (Hive::Hkcr, _) => "HKCR",
        _ => "HKLM 64位",
    }
}

fn push_item(
    items: &mut Vec<MenuItem>,
    index: &mut HashMap<String, usize>,
    item: MenuItem,
    dedupe_key: Option<String>,
) {
    if let Some(key) = dedupe_key {
        if let Some(&position) = index.get(&key) {
            items[position].merge_from(item);
            return;
        }
        index.insert(key, items.len());
    }
    items.push(item);
}

pub fn scan_scene(scene: SceneId, inputs: &ScanInputs<'_>) -> ScanResult {
    let mut result = match scene {
        SceneId::New => scan_new(inputs.settings),
        SceneId::SendTo => scan_send_to(inputs.settings),
        SceneId::OpenWith => scan_open_with(inputs.settings),
        SceneId::WinX => scan_winx(inputs.settings),
        SceneId::CommandStore => scan_command_store(inputs.settings),
        SceneId::CustomRegPath => scan_custom_reg_path(inputs),
        SceneId::CustomExtension => scan_file_type(inputs.custom_extension, inputs.settings),
        SceneId::PerceivedType => scan_perceived_type(inputs.perceived_type, inputs.settings),
        SceneId::DirectoryType => scan_directory_type(inputs.directory_type, inputs.settings),
        SceneId::LnkFile => scan_file_type(".lnk", inputs.settings),
        SceneId::ExeFile => scan_exe(inputs.settings),
        SceneId::MenuAnalysis => scan_menu_analysis(inputs.analysis_path),
        SceneId::DriverCheck => scan_driver_check(inputs.settings),
        SceneId::Settings | SceneId::About => ScanResult {
            items: Vec::new(),
            note: String::new(),
        },
        _ => scan_static(scene, inputs.settings),
    };

    match scene {
        SceneId::Background => result.items.push(rule_custom_folder()),
        SceneId::Computer => result.items.push(rule_network_drive()),
        SceneId::RecycleBin => result.items.push(rule_recycle_bin_properties()),
        SceneId::SendTo => {
            result.items.push(rule_send_to_drive());
            result.items.push(rule_defer_send_to());
        }
        SceneId::OpenWith => result.items.push(rule_use_store_open_with()),
        _ => {}
    }

    if matches!(
        scene,
        SceneId::Background
            | SceneId::Desktop
            | SceneId::DriverCheck
            | SceneId::File
            | SceneId::Folder
            | SceneId::Directory
            | SceneId::AllObjects
            | SceneId::Drive
            | SceneId::Library
    ) {
        let packaged = crate::packaged::scan_packaged(scene, inputs.settings);
        result.items.extend(packaged);
    }

    if scene == SceneId::DriverCheck {
        let total = result.items.iter().filter(|item| !item.is_group).count();
        let graphics = result.items.iter().filter(|item| item.is_graphic).count();
        let disabled = result
            .items
            .iter()
            .filter(|item| !item.enabled && !item.is_group)
            .count();
        let shellex = result
            .items
            .iter()
            .filter(|item| item.kind == ItemKind::ShellEx)
            .count();
        let packaged = result
            .items
            .iter()
            .filter(|item| item.kind == ItemKind::Packaged)
            .count();
        result.note = format!(
            "已扫描 DesktopBackground 与 Directory\\Background 的 Shell/ShellEx（HKCU、HKLM 64 位{}）。共 {total} 项，其中 ShellEx {shellex} 项、打包应用 {packaged} 项、显卡/显示相关 {graphics} 项、已禁用 {disabled} 项。",
            if inputs.settings.scan_32bit {
                "、HKLM 32 位"
            } else {
                ""
            }
        );
    }

    if result.note.is_empty() {
        result.note = generic_note(scene, &result.items, inputs.settings);
    }
    result
}

fn generic_note(scene: SceneId, items: &[MenuItem], settings: &Settings) -> String {
    let disabled = items
        .iter()
        .filter(|item| !item.enabled && !item.is_group)
        .count();
    let graphics = items.iter().filter(|item| item.is_graphic).count();
    let mut text = format!(
        "共 {} 项{}",
        items.iter().filter(|item| !item.is_group).count(),
        if disabled > 0 {
            format!("，其中 {disabled} 项已禁用")
        } else {
            String::new()
        }
    );
    if settings.scan_32bit {
        text.push_str("；已同时读取 32 位注册表视图");
    }
    if scene == SceneId::Desktop {
        let merged = items
            .iter()
            .filter(|item| {
                item.source_labels
                    .iter()
                    .any(|label| label.contains("目录背景"))
            })
            .count();
        text.push_str(&format!(
            "；桌面项已合并 Directory\\Background（{merged} 项来自目录背景）"
        ));
        if graphics > 0 {
            text.push_str(&format!("，识别到显卡/显示相关菜单 {graphics} 项"));
        }
    }
    text.push('。');
    text
}

fn scan_static(scene: SceneId, settings: &Settings) -> ScanResult {
    let roots = scene.shell_roots(settings);
    let merge_roots = scene == SceneId::Desktop;
    let dedupe = scene != SceneId::DriverCheck;
    let mut items = Vec::new();
    let mut index = HashMap::new();

    for root in roots {
        for physical in classes_candidates(root.path) {
            if !settings.scan_32bit && physical.view == crate::registry::View::Wow32 {
                continue;
            }
            let scan_root = ScanRoot {
                display: format!("HKEY_CLASSES_ROOT\\{}", root.path),
                physical,
                label: root.label.to_owned(),
                desktop_merge: root.desktop_merge,
            };
            if scene != SceneId::DragDrop {
                for item in scan_shell_root(&scan_root, dedupe) {
                    let key = if !dedupe {
                        None
                    } else if merge_roots {
                        // Keep items with the same key name but different text
                        // or command visible separately; only merge true
                        // duplicates coming from the two desktop roots.
                        Some(format!(
                            "shell:{}:{}:{}",
                            item.key_name.to_lowercase(),
                            item.name.to_lowercase(),
                            item.command.as_deref().unwrap_or("").to_lowercase()
                        ))
                    } else {
                        Some(format!(
                            "shell:{}:{}",
                            scan_root.display.to_lowercase(),
                            item.key_name.to_lowercase()
                        ))
                    };
                    push_item(&mut items, &mut index, item, key);
                }
            }
            if scene.uses_shell_ex() {
                for item in scan_shellex_root(&scan_root, scene, dedupe) {
                    let identity = item
                        .guid
                        .clone()
                        .unwrap_or_else(|| item.key_name.clone())
                        .to_lowercase();
                    let key = if !dedupe {
                        None
                    } else if merge_roots {
                        Some(format!("shellex:{identity}"))
                    } else {
                        Some(format!(
                            "shellex:{}:{}",
                            scan_root.display.to_lowercase(),
                            identity
                        ))
                    };
                    push_item(&mut items, &mut index, item, key);
                }
            }
        }
    }
    ScanResult {
        items,
        note: String::new(),
    }
}

fn scan_shell_root(root: &ScanRoot, driver_mode: bool) -> Vec<MenuItem> {
    let shell_ref = root.physical.child("shell");
    let Some(shell_key) = shell_ref.open_read() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for key_name in shell_key.enum_keys().flatten() {
        let actual = shell_ref.child(&key_name);
        if let Some(item) = build_shell_item(root, &actual, &key_name, driver_mode) {
            items.push(item);
        }
    }
    items
}

fn build_shell_item(
    root: &ScanRoot,
    actual: &RegRef,
    key_name: &str,
    driver_mode: bool,
) -> Option<MenuItem> {
    let key = actual.open_read()?;
    let is_multi = key.get_raw_value("SubCommands").is_ok()
        || get_string(&key, "ExtendedSubCommandsKey")
            .map(|value| !value.is_empty())
            .unwrap_or(false);

    let command_ref = actual.child("command");
    let command_key = command_ref.open_read();
    let command = if is_multi {
        None
    } else {
        command_key
            .as_ref()
            .and_then(|key| get_string(key, ""))
            .map(|value| winutil::expand_env(&value))
            .filter(|value| !value.trim().is_empty())
    };

    let mut raw_name = get_string(&key, "MUIVerb").unwrap_or_default();
    if raw_name.trim().is_empty() && !is_multi {
        raw_name = get_string(&key, "").unwrap_or_default();
    }
    let mut name = winutil::resource_string(&raw_name);
    if name.trim().is_empty() {
        name = default_shell_name(key_name).to_owned();
    }
    if name.trim().is_empty() {
        name = key_name.to_owned();
    }

    let explorer_command = get_string(&key, "ExplorerCommandHandler");
    let guid = command_key
        .as_ref()
        .and_then(|key| get_string(key, "DelegateExecute"))
        .or_else(|| {
            actual
                .child("DropTarget")
                .open_read()
                .and_then(|key| get_string(&key, "CLSID"))
        })
        .or_else(|| explorer_command.clone())
        .and_then(|value| normalize_guid(&value));
    let modern =
        explorer_command.is_some() || guid.as_deref().map(is_packaged_clsid).unwrap_or(false);
    let info = guid.as_deref().map(guid_info).unwrap_or_default();
    let file_path = info
        .file
        .clone()
        .or_else(|| command.as_deref().and_then(winutil::extract_file_path));

    let mut notes = Vec::new();
    if key.get_raw_value("Extended").is_ok() {
        notes.push("按住 Shift 才显示");
    }
    if key.get_raw_value("OnlyInBrowserWindow").is_ok() {
        notes.push("仅在资源管理器窗口显示");
    }
    if key.get_raw_value("ProgrammaticAccessOnly").is_ok() {
        notes.push("仅允许程序访问（已隐藏）");
    }
    if key.get_raw_value("LegacyDisable").is_ok() {
        notes.push("含 LegacyDisable（已禁用）");
    }
    if get_dword(&key, "HideBasedOnVelocityId") == Some(0x639bc8) {
        notes.push("系统按使用频率隐藏（已禁用）");
    }
    if get_dword(&key, "CommandFlags")
        .map(|flags| flags % 16 >= 8)
        .unwrap_or(false)
    {
        notes.push("CommandFlags 隐藏（已禁用）");
    }
    if is_multi {
        notes.push("包含子菜单");
    }
    if key_name.eq_ignore_ascii_case("opennewwindow") {
        notes.push("受保护的“在新窗口中打开”项");
    }

    let enabled = shell_enabled(&key);
    let logical_path = format!("{}\\shell\\{}", root.display, key_name);
    let physical_path = actual.display_path();
    let uid = if driver_mode {
        format!("shell:{}", physical_path.to_lowercase())
    } else {
        format!("shell:{}", logical_path.to_lowercase())
    };
    let is_graphic = is_graphic_text(&format!(
        "{name} {key_name} {} {} {}",
        command.as_deref().unwrap_or(""),
        file_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        guid.clone().unwrap_or_default()
    ));

    Some(MenuItem {
        uid,
        kind: ItemKind::Shell,
        name,
        subtitle: command.clone().unwrap_or_else(|| logical_path.clone()),
        enabled,
        command,
        reg_path: logical_path,
        physical_paths: vec![physical_path],
        sources: vec![actual.clone()],
        rules: Vec::new(),
        source_labels: vec![format!("{} · {}", root.label, location_tag(actual))],
        file_path,
        guid,
        has_submenu: is_multi,
        is_graphic,
        modern,
        can_toggle: true,
        can_edit: true,
        can_delete: true,
        is_group: false,
        note: if notes.is_empty() {
            None
        } else {
            Some(notes.join("；"))
        },
        key_name: key_name.to_owned(),
        toggle: ToggleKind::Shell,
        jump: None,
        protected: key_name.eq_ignore_ascii_case("opennewwindow"),
        icon: get_string(&key, "Icon"),
    })
}

fn scan_shellex_root(root: &ScanRoot, scene: SceneId, driver_mode: bool) -> Vec<MenuItem> {
    let parts: &[&str] = if scene == SceneId::DragDrop {
        &["DragDropHandlers", "-DragDropHandlers"]
    } else {
        &["ContextMenuHandlers", "-ContextMenuHandlers"]
    };
    let mut items = Vec::new();
    for part in parts {
        let part_ref = root.physical.child("ShellEx").child(part);
        let Some(part_key) = part_ref.open_read() else {
            continue;
        };
        for key_name in part_key.enum_keys().flatten() {
            let actual = part_ref.child(&key_name);
            if let Some(item) = build_shellex_item(root, part, &actual, &key_name) {
                items.push(item);
            }
        }
    }
    let _ = driver_mode;
    items
}

fn build_shellex_item(
    root: &ScanRoot,
    part: &str,
    actual: &RegRef,
    key_name: &str,
) -> Option<MenuItem> {
    let key = actual.open_read()?;
    let default_value = get_string(&key, "").unwrap_or_default();
    let guid = normalize_guid(&default_value).or_else(|| normalize_guid(key_name));
    let info = guid.as_deref().map(guid_info).unwrap_or_default();
    let name = info
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            if !key_name.trim().is_empty() && normalize_guid(key_name).is_none() {
                key_name.to_owned()
            } else if !default_value.trim().is_empty() && normalize_guid(&default_value).is_none() {
                winutil::resource_string(&default_value)
            } else if !key_name.trim().is_empty() {
                key_name.to_owned()
            } else if let Some(file) = &info.file {
                file.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| default_value.clone())
            } else {
                default_value.clone()
            }
        });
    let enabled = !part.starts_with('-');
    let logical_path = format!("{}\\ShellEx\\{}\\{}", root.display, part, key_name);
    let physical_path = actual.display_path();
    let guid_text = guid.clone().unwrap_or_default();
    let file_text = info
        .file
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let is_graphic = is_graphic_text(&format!(
        "{name} {key_name} {guid_text} {file_text} {}",
        actual.path
    ));
    let note = if guid.is_none() {
        Some("处理器未使用标准 GUID 注册".to_owned())
    } else {
        None
    };
    Some(MenuItem {
        uid: if root.desktop_merge {
            format!("shellex:{}", physical_path.to_lowercase())
        } else {
            format!("shellex:{}", logical_path.to_lowercase())
        },
        kind: ItemKind::ShellEx,
        name,
        subtitle: logical_path.clone(),
        enabled,
        command: None,
        reg_path: logical_path,
        physical_paths: vec![physical_path],
        sources: vec![actual.clone()],
        rules: Vec::new(),
        source_labels: vec![format!("{} · {}", root.label, location_tag(actual))],
        file_path: info.file,
        guid,
        has_submenu: false,
        is_graphic,
        modern: false,
        can_toggle: true,
        can_edit: false,
        can_delete: true,
        is_group: false,
        note,
        key_name: key_name.to_owned(),
        toggle: ToggleKind::ShellEx,
        jump: None,
        protected: false,
        icon: None,
    })
}

fn normalize_guid(value: &str) -> Option<String> {
    let text = value
        .trim()
        .trim_matches('"')
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    if text.len() != 36 {
        return None;
    }
    let mut hyphens = 0;
    for ch in text.chars() {
        if ch == '-' {
            hyphens += 1;
        } else if !ch.is_ascii_hexdigit() {
            return None;
        }
    }
    if hyphens != 4 {
        return None;
    }
    Some(format!("{{{}}}", text.to_ascii_uppercase()))
}

/// A CLSID registered under PackagedCom is a Windows 11 packaged/IExplorerCommand
/// server, which is shown in the new top-level context menu rather than the
/// legacy ShellEx "Show more options" area.
fn is_packaged_clsid(guid: &str) -> bool {
    classes_candidates(&format!("PackagedCom\\ClassIndex\\{guid}"))
        .iter()
        .any(RegRef::exists)
}

#[derive(Default, Clone)]
pub struct GuidInfo {
    pub name: Option<String>,
    pub file: Option<PathBuf>,
    pub clsid_path: Option<String>,
}

pub fn guid_info(guid: &str) -> GuidInfo {
    let mut info = GuidInfo::default();
    if let Some(name) = known_guid_name(guid) {
        info.name = Some(name.to_owned());
    }
    let relative = format!("CLSID\\{guid}");
    for clsid in classes_candidates(&relative) {
        let Some(key) = clsid.open_read() else {
            continue;
        };
        info.clsid_path.get_or_insert_with(|| clsid.display_path());
        if info.name.is_none() {
            for value_name in ["LocalizedString", "InfoTip", ""] {
                if let Some(value) = get_string(&key, value_name) {
                    let value = winutil::resource_string(&value);
                    if !value.trim().is_empty() {
                        info.name = Some(value);
                        break;
                    }
                }
            }
        }
        if info.file.is_none() {
            for server in ["InprocServer32", "LocalServer32"] {
                let Some(server_key) = clsid.child(server).open_read() else {
                    continue;
                };
                if let Some(code_base) = get_string(&server_key, "CodeBase") {
                    let decoded = code_base.trim_start_matches("file:///").replace('/', "\\");
                    if Path::new(&decoded).is_file() {
                        info.file = Some(PathBuf::from(decoded));
                        break;
                    }
                }
                if let Some(value) = get_string(&server_key, "") {
                    if let Some(path) = winutil::extract_file_path(&value) {
                        info.file = Some(path);
                        break;
                    }
                }
            }
        }
    }
    if info.name.is_none() {
        if let Some(file) = &info.file {
            info.name = file
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
        }
    }
    info
}

fn known_guid_name(guid: &str) -> Option<&'static str> {
    Some(match guid.to_ascii_uppercase().as_str() {
        "{B41DB860-64E4-11D2-9906-E49FADC173CA}" => "NVIDIA 控制面板",
        "{B41DB860-8EE4-11D2-9906-E49FADC173CA}" => "NVIDIA 控制面板（桌面）",
        "{5E2121EE-0300-11D4-A3B3-444553540000}" => "AMD Software: Adrenalin Edition",
        "{6767B3BC-8FF7-11EC-B909-0242AC120002}" => "AMD Software: Adrenalin Edition",
        "{23170F69-40C1-278A-1000-000100020000}" => "7-Zip",
        "{00021401-0000-0000-C000-000000000046}" => "快捷方式",
        _ => return None,
    })
}

fn default_shell_name(key_name: &str) -> &'static str {
    match key_name.to_ascii_lowercase().as_str() {
        "open" => "打开",
        "edit" => "编辑",
        "print" => "打印",
        "find" => "查找",
        "play" => "播放",
        "runas" => "以管理员身份运行",
        "explore" => "浏览",
        "preview" => "预览",
        _ => "",
    }
}

fn shell_enabled(key: &RegKey) -> bool {
    if get_dword(key, "HideBasedOnVelocityId") == Some(0x639bc8) {
        return false;
    }
    if key.get_raw_value("LegacyDisable").is_ok()
        || key.get_raw_value("ProgrammaticAccessOnly").is_ok()
    {
        return false;
    }
    if get_dword(key, "CommandFlags")
        .map(|flags| flags % 16 >= 8)
        .unwrap_or(false)
    {
        return false;
    }
    true
}

pub fn is_graphic_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    const MARKERS: &[&str] = &[
        "nvidia",
        "geforce",
        "nvcpl",
        "nvcplui",
        "nvcp",
        "nvshell",
        "nvcontainer",
        "nvsr",
        "amd",
        "amdsoftware",
        "radeon",
        "radeonsoftware",
        "catalyst",
        "adrenalin",
        "ati technologies",
        "intel",
        "intelgraphics",
        "igfx",
        "igfxcui",
        "graphics",
        "display",
        "显卡",
        "图形",
        "显示",
        "驱动",
        "arc control",
    ];
    MARKERS.iter().any(|marker| lower.contains(marker))
}

/* ------------------------------- file types ------------------------------- */

pub fn normalize_extension(ext: &str) -> String {
    let ext = ext.trim();
    if ext.is_empty() {
        return String::new();
    }
    if ext.eq_ignore_ascii_case("folder") {
        return "Folder".to_owned();
    }
    if ext.starts_with('.') {
        ext.to_ascii_lowercase()
    } else {
        format!(".{}", ext.to_ascii_lowercase())
    }
}

pub fn resolve_open_mode(ext: &str) -> Option<String> {
    let ext = normalize_extension(ext);
    if ext.is_empty() {
        return None;
    }
    let user_choice = RegRef::new(
        crate::registry::Hive::Hkcu,
        format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\UserChoice"
        ),
    );
    if let Some(key) = user_choice.open_read() {
        if let Some(prog_id) = get_string(&key, "ProgId") {
            if valid_prog_id(&prog_id) {
                return Some(prog_id);
            }
        }
    }
    for candidate in classes_candidates(&ext) {
        if let Some(key) = candidate.open_read() {
            if let Some(prog_id) = get_string(&key, "") {
                if valid_prog_id(&prog_id) {
                    return Some(prog_id);
                }
            }
        }
    }
    None
}

fn valid_prog_id(prog_id: &str) -> bool {
    let prog_id = prog_id.trim();
    if prog_id.is_empty()
        || prog_id.len() > 255
        || prog_id.to_ascii_lowercase().starts_with("applications\\")
    {
        return false;
    }
    !classes_candidates(prog_id).is_empty()
}

fn dynamic_scan_roots(entries: &[(&str, &str)]) -> Vec<ScanRoot> {
    let mut roots = Vec::new();
    for (path, label) in entries {
        for physical in classes_candidates(path) {
            roots.push(ScanRoot {
                display: format!("HKEY_CLASSES_ROOT\\{path}"),
                physical,
                label: (*label).to_owned(),
                desktop_merge: false,
            });
        }
    }
    roots
}

fn scan_roots_with_items(roots: Vec<ScanRoot>, scene: SceneId, settings: &Settings) -> ScanResult {
    let mut items = Vec::new();
    let mut index = HashMap::new();
    for root in roots {
        if !settings.scan_32bit && root.physical.view == crate::registry::View::Wow32 {
            continue;
        }
        if scene != SceneId::DragDrop && scene != SceneId::MenuAnalysis {
            for item in scan_shell_root(&root, false) {
                let key = format!(
                    "shell:{}:{}",
                    root.display.to_lowercase(),
                    item.key_name.to_lowercase()
                );
                push_item(&mut items, &mut index, item, Some(key));
            }
        }
        if scene.uses_shell_ex() {
            for item in scan_shellex_root(&root, scene, false) {
                let identity = item
                    .guid
                    .clone()
                    .unwrap_or_else(|| item.key_name.clone())
                    .to_lowercase();
                let key = format!("shellex:{}:{}", root.display.to_lowercase(), identity);
                push_item(&mut items, &mut index, item, Some(key));
            }
        }
    }
    ScanResult {
        items,
        note: String::new(),
    }
}

fn scan_file_type(extension: &str, settings: &Settings) -> ScanResult {
    let ext = if extension.trim().is_empty() {
        ".txt".to_owned()
    } else {
        normalize_extension(extension)
    };
    let mut roots: Vec<ScanRoot> = Vec::new();
    if let Some(open_mode) = resolve_open_mode(&ext) {
        roots.extend(dynamic_scan_roots(&[(open_mode.as_str(), "关联打开方式")]));
    }
    let sys_rel = format!("{SYSFILEASSOC}\\{ext}");
    roots.extend(dynamic_scan_roots(&[(sys_rel.as_str(), "系统扩展名")]));
    let mut result = scan_roots_with_items(roots, SceneId::CustomExtension, settings);
    result.note = format!(
        "扩展名 {ext}{}；共 {} 项。",
        resolve_open_mode(&ext)
            .map(|mode| format!("，关联打开方式 {mode}"))
            .unwrap_or_else(|| "，未找到关联打开方式".to_owned()),
        result.items.len()
    );
    result
}

fn scan_exe(settings: &Settings) -> ScanResult {
    let mut roots = dynamic_scan_roots(&[("SystemFileAssociations\\.exe", "可执行程序")]);
    if let Some(open_mode) = resolve_open_mode(".exe") {
        roots.extend(dynamic_scan_roots(&[(open_mode.as_str(), "关联打开方式")]));
    }
    let mut result = scan_roots_with_items(roots, SceneId::ExeFile, settings);
    result.note = format!("共 {} 项。", result.items.len());
    result
}

fn scan_perceived_type(perceived: &str, settings: &Settings) -> ScanResult {
    let perceived = if perceived.trim().is_empty() {
        "Text"
    } else {
        perceived.trim()
    };
    let rel = format!("{SYSFILEASSOC}\\{perceived}");
    let roots = dynamic_scan_roots(&[(rel.as_str(), "感知类型")]);
    let mut result = scan_roots_with_items(roots, SceneId::PerceivedType, settings);
    result.note = format!("感知类型 {perceived}，共 {} 项。", result.items.len());
    result
}

fn scan_directory_type(directory_type: &str, settings: &Settings) -> ScanResult {
    let directory_type = if directory_type.trim().is_empty() {
        "Document"
    } else {
        directory_type.trim()
    };
    let rel = format!("{SYSFILEASSOC}\\Directory.{directory_type}");
    let roots = dynamic_scan_roots(&[(rel.as_str(), "目录类型")]);
    let mut result = scan_roots_with_items(roots, SceneId::DirectoryType, settings);
    result.note = format!(
        "目录类型 Directory.{directory_type}，共 {} 项。",
        result.items.len()
    );
    result
}

fn scan_custom_reg_path(inputs: &ScanInputs<'_>) -> ScanResult {
    let path = inputs.custom_reg_path.trim();
    if path.is_empty() {
        return ScanResult {
            items: Vec::new(),
            note: "请输入注册表路径，例如 HKEY_CLASSES_ROOT\\Directory\\Background".to_owned(),
        };
    }
    let refs = registry::parse_full_path(path);
    if refs.is_empty() {
        return ScanResult {
            items: Vec::new(),
            note: format!("路径不存在或不受支持：{path}"),
        };
    }
    let roots: Vec<ScanRoot> = refs
        .into_iter()
        .map(|physical| ScanRoot {
            display: physical.display_path(),
            physical,
            label: "自定义路径".to_owned(),
            desktop_merge: false,
        })
        .collect();
    let mut result = scan_roots_with_items(roots, SceneId::CustomRegPath, inputs.settings);
    result.note = format!("{path}；共 {} 项。", result.items.len());
    result
}

/* -------------------------------- ShellNew -------------------------------- */

fn scan_new(settings: &Settings) -> ScanResult {
    let mut extensions = BTreeSet::new();
    for (hive, path, view) in [
        (
            crate::registry::Hive::Hkcu,
            "Software\\Classes",
            crate::registry::View::Default,
        ),
        (
            crate::registry::Hive::Hklm,
            "SOFTWARE\\Classes",
            crate::registry::View::Default,
        ),
        (
            crate::registry::Hive::Hklm,
            "SOFTWARE\\Classes",
            crate::registry::View::Wow32,
        ),
    ] {
        if !settings.scan_32bit && view == crate::registry::View::Wow32 {
            continue;
        }
        let reference = match view {
            crate::registry::View::Wow32 => RegRef::wow32(hive, path),
            _ => RegRef::new(hive, path),
        };
        if let Some(key) = reference.open_read() {
            for name in key.enum_keys().flatten() {
                if name.starts_with('.') || name.eq_ignore_ascii_case("Folder") {
                    extensions.insert(name);
                }
            }
        }
    }

    let mut items = Vec::new();
    for extension in extensions {
        let ext = extension.to_ascii_lowercase();
        let mut shell_new_sources: Vec<RegRef> = Vec::new();
        let mut add_sources = |reference: RegRef| {
            if !shell_new_sources.contains(&reference) {
                shell_new_sources.push(reference);
            }
        };
        for ext_key in classes_candidates(&extension) {
            for part in ["ShellNew", "-ShellNew"] {
                let candidate = ext_key.child(part);
                if candidate.exists() {
                    add_sources(candidate);
                }
            }
        }
        if let Some(mode) = resolve_open_mode(&extension) {
            for mode_key in classes_candidates(&mode) {
                for part in ["ShellNew", "-ShellNew"] {
                    let candidate = mode_key.child(part);
                    if candidate.exists() {
                        add_sources(candidate);
                    }
                }
            }
        }
        drop(add_sources);
        if shell_new_sources.is_empty() {
            continue;
        }
        let enabled = shell_new_sources
            .iter()
            .any(|reference| reference.key_name().eq_ignore_ascii_case("ShellNew"));
        let mode = resolve_open_mode(&extension);
        let (name, file_path) = shell_new_name_and_file(&extension, mode.as_deref());
        let name = name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| {
                if extension.eq_ignore_ascii_case("Folder") {
                    "文件夹".to_owned()
                } else {
                    extension.clone()
                }
            });
        let primary = shell_new_sources
            .iter()
            .find(|reference| reference.key_name().eq_ignore_ascii_case("ShellNew"))
            .unwrap_or(&shell_new_sources[0])
            .clone();
        let physical_paths = shell_new_sources
            .iter()
            .map(RegRef::display_path)
            .collect::<Vec<_>>();
        let is_graphic = is_graphic_text(&format!("{name} {ext}"));
        items.push(MenuItem {
            uid: format!("new:{ext}"),
            kind: ItemKind::NewItem,
            name,
            subtitle: primary.display_path(),
            enabled,
            command: None,
            reg_path: primary.display_path(),
            physical_paths,
            sources: shell_new_sources,
            rules: Vec::new(),
            source_labels: vec!["ShellNew".to_owned()],
            file_path,
            guid: None,
            has_submenu: false,
            is_graphic,
            modern: false,
            can_toggle: true,
            can_edit: false,
            can_delete: true,
            is_group: false,
            note: None,
            key_name: extension,
            toggle: ToggleKind::NewItem,
            jump: None,
            protected: false,
            icon: None,
        });
    }
    items.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.uid.cmp(&b.uid))
    });
    ScanResult {
        items,
        note:
            "显示资源管理器“新建”菜单中注册的文件类型；禁用通过重命名 ShellNew 为 -ShellNew 实现。"
                .to_owned(),
    }
}

fn shell_new_name_and_file(
    extension: &str,
    open_mode: Option<&str>,
) -> (Option<String>, Option<PathBuf>) {
    let mut name = None;
    let mut file = None;
    if let Some(mode) = open_mode {
        for mode_key in classes_candidates(mode) {
            let Some(key) = mode_key.open_read() else {
                continue;
            };
            if name.is_none() {
                for value_name in ["FriendlyTypeName", ""] {
                    if let Some(value) = get_string(&key, value_name) {
                        let value = winutil::resource_string(&value);
                        if !value.trim().is_empty() {
                            name = Some(value);
                            break;
                        }
                    }
                }
            }
            if file.is_none() {
                if let Some(command) = key
                    .open_subkey("shell")
                    .ok()
                    .and_then(|shell| shell.open_subkey("open").ok())
                    .and_then(|open| open.open_subkey("command").ok())
                    .and_then(|command| get_string(&command, ""))
                {
                    file = winutil::extract_file_path(&command);
                }
            }
        }
    }
    if name.is_none() {
        name = Some(if extension.eq_ignore_ascii_case("Folder") {
            "文件夹".to_owned()
        } else {
            extension.to_owned()
        });
    }
    (name, file)
}

/* --------------------------------- SendTo --------------------------------- */

fn scan_send_to(settings: &Settings) -> ScanResult {
    let dir = winutil::send_to_dir();
    let mut items = Vec::new();

    let note = match std::fs::read_dir(&dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .file_name()
                    .map(|name| name.to_string_lossy().eq_ignore_ascii_case("desktop.ini"))
                    .unwrap_or(false)
                {
                    continue;
                }
                let name = path
                    .file_stem()
                    .or_else(|| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let enabled = !winutil::is_hidden(&path);
                let is_graphic = is_graphic_text(&format!("{name} {}", path.display()));
                items.push(MenuItem {
                    uid: format!("sendto:{}", path.display().to_string().to_lowercase()),
                    kind: ItemKind::FileLink,
                    name,
                    subtitle: path.display().to_string(),
                    enabled,
                    command: None,
                    reg_path: path.display().to_string(),
                    physical_paths: vec![path.display().to_string()],
                    sources: Vec::new(),
                    rules: Vec::new(),
                    source_labels: vec!["发送到文件夹".to_owned()],
                    file_path: Some(path),
                    guid: None,
                    has_submenu: false,
                    is_graphic,
                    modern: false,
                    can_toggle: true,
                    can_edit: false,
                    can_delete: true,
                    is_group: false,
                    note: None,
                    key_name: String::new(),
                    toggle: ToggleKind::FileAttribute,
                    jump: None,
                    protected: false,
                    icon: None,
                });
            }
            items.sort_by_key(|a| a.name.to_lowercase());
            format!("{}；共 {} 项。", dir.display(), items.len())
        }
        Err(error) => {
            format!("无法读取 {}：{error}", dir.display())
        }
    };
    let _ = settings;
    ScanResult { items, note }
}

/* -------------------------------- OpenWith -------------------------------- */

fn scan_open_with(settings: &Settings) -> ScanResult {
    let mut items = Vec::new();
    let mut index = HashMap::new();
    for applications in classes_candidates("Applications") {
        if !settings.scan_32bit && applications.view == crate::registry::View::Wow32 {
            continue;
        }
        let Some(apps_key) = applications.open_read() else {
            continue;
        };
        for app_name in apps_key.enum_keys().flatten() {
            if !app_name.contains('.') {
                continue;
            }
            let app_ref = applications.child(&app_name);
            if let Some(item) = build_open_with_item(&app_ref, &app_name) {
                push_item(
                    &mut items,
                    &mut index,
                    item,
                    Some(format!("openwith:{}", app_name.to_lowercase())),
                );
            }
        }
    }
    items.sort_by_key(|a| a.name.to_lowercase());
    ScanResult {
        items,
        note: "列出 HKCR\\Applications 中注册了打开命令的应用。".to_owned(),
    }
}

fn build_open_with_item(app_ref: &RegRef, app_name: &str) -> Option<MenuItem> {
    let app_key = app_ref.open_read()?;
    let shell = app_key.open_subkey("shell").ok()?;
    let mut names = shell.enum_keys().flatten().collect::<Vec<_>>();
    if let Some(position) = names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("open"))
    {
        let open = names.remove(position);
        names.insert(0, open);
    }
    let mut command = None;
    let mut selected_shell = None;
    for name in &names {
        let shell_ref = app_ref.child("shell").child(name);
        let Some(shell_key) = shell_ref.open_read() else {
            continue;
        };
        if shell_key.get_raw_value("NeverDefault").is_ok() {
            continue;
        }
        if let Some(command_key) = shell_ref.child("command").open_read() {
            if let Some(value) = get_string(&command_key, "") {
                command = Some(value);
                selected_shell = Some(name.clone());
                break;
            }
        }
    }
    let command = command?;
    let file_path = winutil::extract_file_path(&command)?;
    let mut name = get_string(&app_key, "FriendlyAppName")
        .map(|value| winutil::resource_string(&value))
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            file_path
                .file_stem()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| app_name.to_owned());
    if name.trim().is_empty() {
        name = app_name.to_owned();
    }
    let enabled = app_key.get_raw_value("NoOpenWith").is_err();
    let is_graphic = is_graphic_text(&format!("{name} {} {}", app_name, file_path.display()));
    Some(MenuItem {
        uid: format!("openwith:{}", app_name.to_lowercase()),
        kind: ItemKind::OpenWith,
        name,
        subtitle: command.clone(),
        enabled,
        command: Some(command),
        reg_path: app_ref.display_path(),
        physical_paths: vec![app_ref.display_path()],
        sources: vec![app_ref.clone()],
        rules: Vec::new(),
        source_labels: vec![format!("Applications · {}", location_tag(app_ref))],
        file_path: Some(file_path),
        guid: None,
        has_submenu: false,
        is_graphic,
        modern: false,
        can_toggle: true,
        can_edit: true,
        can_delete: true,
        is_group: false,
        note: selected_shell.map(|shell| format!("打开命令：{shell}")),
        key_name: app_name.to_owned(),
        toggle: ToggleKind::OpenWith,
        jump: None,
        protected: false,
        icon: None,
    })
}

/* ---------------------------------- WinX ---------------------------------- */

fn scan_winx(settings: &Settings) -> ScanResult {
    let dir = winutil::winx_dir();
    let mut items = Vec::new();

    let note = match std::fs::read_dir(&dir) {
        Ok(entries) => {
            let mut groups = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect::<Vec<_>>();
            groups.sort();
            groups.reverse();
            for group in groups {
                let group_name = group
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| group.display().to_string());
                items.push(group_item(&group, &group_name));
                let mut files = std::fs::read_dir(&group)
                    .map(|entries| {
                        entries
                            .flatten()
                            .map(|entry| entry.path())
                            .filter(|path| {
                                path.extension()
                                    .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("lnk"))
                                    .unwrap_or(false)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                files.sort();
                files.reverse();
                for file in files {
                    let raw_name = file
                        .file_stem()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let name = strip_winx_index(&raw_name);
                    let enabled = !winutil::is_hidden(&file);
                    let is_graphic = is_graphic_text(&format!("{name} {}", file.display()));
                    items.push(MenuItem {
                        uid: format!("winx:{}", file.display().to_string().to_lowercase()),
                        kind: ItemKind::WinX,
                        name,
                        subtitle: file.display().to_string(),
                        enabled,
                        command: None,
                        reg_path: file.display().to_string(),
                        physical_paths: vec![file.display().to_string()],
                        sources: Vec::new(),
                        rules: Vec::new(),
                        source_labels: vec![format!("WinX · {group_name}")],
                        file_path: Some(file),
                        guid: None,
                        has_submenu: false,
                        is_graphic,
                        modern: false,
                        can_toggle: true,
                        can_edit: false,
                        can_delete: true,
                        is_group: false,
                        note: None,
                        key_name: String::new(),
                        toggle: ToggleKind::FileAttribute,
                        jump: None,
                        protected: false,
                        icon: None,
                    });
                }
            }
            format!("{}；共 {} 项。", dir.display(), items.len())
        }
        Err(error) => {
            format!("无法读取 {}：{error}", dir.display())
        }
    };
    let _ = settings;
    ScanResult { items, note }
}

fn group_item(path: &Path, name: &str) -> MenuItem {
    MenuItem {
        uid: format!("winxgroup:{}", path.display().to_string().to_lowercase()),
        kind: ItemKind::WinXGroup,
        name: name.to_owned(),
        subtitle: path.display().to_string(),
        enabled: true,
        command: None,
        reg_path: path.display().to_string(),
        physical_paths: vec![path.display().to_string()],
        sources: Vec::new(),
        rules: Vec::new(),
        source_labels: vec!["WinX 分组".to_owned()],
        file_path: Some(path.to_path_buf()),
        guid: None,
        has_submenu: false,
        is_graphic: false,
        modern: false,
        can_toggle: false,
        can_edit: false,
        can_delete: false,
        is_group: true,
        note: None,
        key_name: String::new(),
        toggle: ToggleKind::None,
        jump: None,
        protected: false,
        icon: None,
    }
}

fn strip_winx_index(name: &str) -> String {
    if let Some((prefix, rest)) = name.split_once(" - ") {
        if prefix.len() <= 3 && prefix.chars().all(|ch| ch.is_ascii_digit()) {
            return rest.trim().to_owned();
        }
    }
    name.to_owned()
}

/* ------------------------------- CommandStore ----------------------------- */

fn scan_command_store(settings: &Settings) -> ScanResult {
    let mut items = Vec::new();
    let root = RegRef::new(crate::registry::Hive::Hklm, COMMAND_STORE_PARENT);
    if let Some(key) = root.child("shell").open_read() {
        let scan_root = ScanRoot {
            display: format!("HKEY_LOCAL_MACHINE\\{COMMAND_STORE_PARENT}"),
            physical: root.clone(),
            label: "公共引用".to_owned(),
            desktop_merge: false,
        };
        for key_name in key.enum_keys().flatten() {
            if settings.hide_sys_store_items
                && key_name.to_ascii_lowercase().starts_with("windows.")
            {
                continue;
            }
            let actual = root.child("shell").child(&key_name);
            if let Some(mut item) = build_shell_item(&scan_root, &actual, &key_name, false) {
                item.source_labels = vec!["CommandStore".to_owned()];
                items.push(item);
            }
        }
    }
    ScanResult {
        items,
        note: "公共引用项会显示在所有引用它的右键菜单中。".to_owned(),
    }
}

/* -------------------------------- analysis -------------------------------- */

fn scan_menu_analysis(path: &str) -> ScanResult {
    let path = path.trim().trim_matches('"');
    if path.is_empty() {
        return ScanResult {
            items: Vec::new(),
            note: "输入文件或目录路径后，可分析其实际使用的右键菜单位置。".to_owned(),
        };
    }
    let path_buf = PathBuf::from(path);
    let mut items = Vec::new();
    if path_buf.is_file() {
        let extension = path_buf
            .extension()
            .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
            .unwrap_or_else(|| ".".to_owned());
        items.push(jump_item(SceneId::File, "文件菜单", "HKCR\\*", None, None));
        items.push(jump_item(
            SceneId::AllObjects,
            "所有对象菜单",
            "HKCR\\AllFilesystemObjects",
            None,
            None,
        ));
        if extension.eq_ignore_ascii_case(".exe") {
            items.push(jump_item(
                SceneId::ExeFile,
                "程序菜单",
                "HKCR\\SystemFileAssociations\\.exe",
                None,
                None,
            ));
        } else {
            items.push(jump_item(
                SceneId::CustomExtension,
                "扩展名菜单",
                &format!("{extension} 的关联菜单"),
                Some(extension.clone()),
                None,
            ));
        }
        if resolve_open_mode(&extension).is_none() {
            items.push(jump_item(
                SceneId::UnknownType,
                "未知格式菜单",
                "HKCR\\Unknown",
                None,
                None,
            ));
        }
        let perceived = classes_candidates(&extension)
            .into_iter()
            .find_map(|reference| {
                reference
                    .open_read()
                    .and_then(|key| get_string(&key, "PerceivedType"))
            });
        if let Some(perceived) = perceived {
            items.push(jump_item(
                SceneId::PerceivedType,
                "感知类型菜单",
                &format!("SystemFileAssociations\\{perceived}"),
                None,
                Some(perceived),
            ));
        }
        if extension.eq_ignore_ascii_case(".lnk") {
            items.push(jump_item(
                SceneId::LnkFile,
                "快捷方式菜单",
                "HKCR\\lnkfile",
                None,
                None,
            ));
        }
    } else if path_buf.is_dir() {
        if path.ends_with(":\\") {
            items.push(jump_item(
                SceneId::Folder,
                "文件夹菜单",
                "HKCR\\Folder",
                None,
                None,
            ));
            items.push(jump_item(
                SceneId::Drive,
                "磁盘分区菜单",
                "HKCR\\Drive",
                None,
                None,
            ));
        } else {
            items.push(jump_item(
                SceneId::Folder,
                "文件夹菜单",
                "HKCR\\Folder",
                None,
                None,
            ));
            items.push(jump_item(
                SceneId::Directory,
                "目录菜单",
                "HKCR\\Directory",
                None,
                None,
            ));
            items.push(jump_item(
                SceneId::AllObjects,
                "所有对象菜单",
                "HKCR\\AllFilesystemObjects",
                None,
                None,
            ));
        }
    } else {
        return ScanResult {
            items: Vec::new(),
            note: format!("路径不存在：{path}"),
        };
    }
    ScanResult {
        items,
        note: format!("{path} 可能使用的右键菜单位置："),
    }
}

fn jump_item(
    scene: SceneId,
    name: &str,
    description: &str,
    extension: Option<String>,
    perceived_type: Option<String>,
) -> MenuItem {
    MenuItem {
        uid: format!("jump:{scene:?}:{name}"),
        kind: ItemKind::Jump,
        name: format!("跳转到 {}", scene.title()),
        subtitle: format!("{name} · {description}"),
        enabled: true,
        command: None,
        reg_path: description.to_owned(),
        physical_paths: Vec::new(),
        sources: Vec::new(),
        rules: Vec::new(),
        source_labels: vec!["菜单分析".to_owned()],
        file_path: None,
        guid: None,
        has_submenu: false,
        is_graphic: false,
        modern: false,
        can_toggle: false,
        can_edit: false,
        can_delete: false,
        is_group: false,
        note: Some(name.to_owned()),
        key_name: String::new(),
        toggle: ToggleKind::None,
        jump: Some(JumpTarget {
            scene,
            extension,
            perceived_type,
        }),
        protected: false,
        icon: None,
    }
}

/* ------------------------------ driver check ------------------------------ */

fn scan_driver_check(settings: &Settings) -> ScanResult {
    let roots = [
        (MENU_PATH_DESKTOP, "DesktopBackground", false),
        (MENU_PATH_BACKGROUND, "Directory\\Background", true),
    ];
    let mut items = Vec::new();
    for (path, label, merge) in roots {
        for physical in classes_candidates(path) {
            if !settings.scan_32bit && physical.view == crate::registry::View::Wow32 {
                continue;
            }
            let scan_root = ScanRoot {
                display: format!("HKEY_CLASSES_ROOT\\{path}"),
                physical,
                label: label.to_owned(),
                desktop_merge: merge,
            };
            for item in scan_shell_root(&scan_root, true) {
                items.push(item);
            }
            for item in scan_shellex_root(&scan_root, SceneId::DriverCheck, true) {
                items.push(item);
            }
        }
    }
    let graphics = items.iter().filter(|item| item.is_graphic).count();
    let disabled = items.iter().filter(|item| !item.enabled).count();
    let total = items.len();
    let shellex = items
        .iter()
        .filter(|item| item.kind == ItemKind::ShellEx)
        .count();
    ScanResult {
        items,
        note: format!(
            "已扫描 DesktopBackground 与 Directory\\Background 的 Shell/ShellEx（HKCU、HKLM 64 位{}）。共 {} 项，其中 ShellEx {shellex} 项、显卡/显示相关 {graphics} 项、已禁用 {disabled} 项。",
            if settings.scan_32bit {
                "、HKLM 32 位"
            } else {
                ""
            },
            total
        ),
    }
}

/* ------------------------------- rule items ------------------------------- */

const CU_POLICY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
const LM_POLICY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
const CU_EXPLORER: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer";
const LM_EXPLORER: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer";
const CU_POLICY_EXPLORER: &str = "Software\\Policies\\Microsoft\\Windows\\Explorer";
const LM_POLICY_EXPLORER: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\Explorer";

fn policy_rules(value: &str, cu_path: &str, lm_path: &str) -> Vec<(RegRef, String)> {
    // Machine policy first: when the process is not elevated this fails before
    // any part of the operation has been applied, avoiding a half-written rule.
    vec![
        (
            RegRef::new(crate::registry::Hive::Hklm, lm_path),
            value.to_owned(),
        ),
        (
            RegRef::new(crate::registry::Hive::Hkcu, cu_path),
            value.to_owned(),
        ),
    ]
}

fn rule_item(name: &str, subtitle: &str, rules: Vec<(RegRef, String)>) -> MenuItem {
    let enabled = !rules.iter().any(|(reference, value)| {
        reference.open_read().and_then(|key| get_dword(&key, value)) == Some(1)
    });
    let sources = rules
        .iter()
        .map(|(reference, _)| reference.clone())
        .collect();
    MenuItem {
        uid: format!("rule:{}", name.to_lowercase()),
        kind: ItemKind::Rule,
        name: name.to_owned(),
        subtitle: subtitle.to_owned(),
        enabled,
        command: None,
        reg_path: rules
            .first()
            .map(|(reference, _)| reference.display_path())
            .unwrap_or_default(),
        physical_paths: rules
            .iter()
            .map(|(reference, _)| reference.display_path())
            .collect(),
        sources,
        rules,
        source_labels: vec!["系统策略".to_owned()],
        file_path: None,
        guid: None,
        has_submenu: false,
        is_graphic: false,
        modern: false,
        can_toggle: true,
        can_edit: false,
        can_delete: false,
        is_group: false,
        note: Some("通过 Explorer 策略注册表值控制显示/隐藏".to_owned()),
        key_name: String::new(),
        toggle: ToggleKind::Rule,
        jump: None,
        protected: false,
        icon: None,
    }
}

fn rule_custom_folder() -> MenuItem {
    rule_item(
        "自定义此文件夹",
        "隐藏目录背景中的“自定义此文件夹”菜单项",
        [
            policy_rules("NoCustomizeThisFolder", CU_POLICY, LM_POLICY),
            policy_rules("NoCustomizeWebView", CU_POLICY, LM_POLICY),
        ]
        .concat(),
    )
}

fn rule_network_drive() -> MenuItem {
    rule_item(
        "映射/断开网络驱动器",
        "控制此电脑右键菜单中的“映射网络驱动器”和“断开网络驱动器”",
        policy_rules("NoNetConnectDisconnect", CU_POLICY, LM_POLICY),
    )
}

fn rule_recycle_bin_properties() -> MenuItem {
    rule_item(
        "回收站属性",
        "控制回收站右键菜单中的“属性”",
        policy_rules("NoPropertiesRecycleBin", CU_POLICY, LM_POLICY),
    )
}

fn rule_send_to_drive() -> MenuItem {
    rule_item(
        "驱动器（发送到）",
        "控制“发送到”菜单中是否显示驱动器",
        policy_rules("NoDrivesInSendToMenu", CU_POLICY, LM_POLICY),
    )
}

fn rule_defer_send_to() -> MenuItem {
    rule_item(
        "延迟生成“发送到”菜单",
        "启用后资源管理器会延迟生成发送到菜单",
        policy_rules("DelaySendToMenuBuild", CU_EXPLORER, LM_EXPLORER),
    )
}

fn rule_use_store_open_with() -> MenuItem {
    rule_item(
        "在应用商店中查找应用",
        "控制“打开方式”对话框中的商店入口",
        policy_rules("NoUseStoreOpenWith", CU_POLICY_EXPLORER, LM_POLICY_EXPLORER),
    )
}

/* -------------------------------- mutations ------------------------------- */

pub fn set_enabled(item: &MenuItem, enabled: bool) -> Result<(), String> {
    match item.toggle {
        ToggleKind::Shell => {
            for source in &item.sources {
                let Ok(key) = source.open_write() else {
                    continue;
                };
                if enabled {
                    let _ = key.delete_value("HideBasedOnVelocityId");
                    let _ = key.delete_value("LegacyDisable");
                    let _ = key.delete_value("ProgrammaticAccessOnly");
                    if get_dword(&key, "CommandFlags")
                        .map(|flags| flags % 16 >= 8)
                        .unwrap_or(false)
                    {
                        let _ = key.delete_value("CommandFlags");
                    }
                } else {
                    let _ = key.set_value("HideBasedOnVelocityId", &0x639bc8u32);
                    if !item.key_name.eq_ignore_ascii_case("opennewwindow") {
                        let _ = key.set_value("LegacyDisable", &"");
                    }
                    let _ = key.set_value("ProgrammaticAccessOnly", &"");
                }
            }
            Ok(())
        }
        ToggleKind::ShellEx => {
            for source in &item.sources {
                move_variant_key(source, enabled).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        ToggleKind::NewItem => {
            for source in &item.sources {
                move_variant_key(source, enabled).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        ToggleKind::Rule => {
            for (reference, value) in &item.rules {
                if enabled {
                    reference
                        .delete_value(value)
                        .map_err(|error| error.to_string())?;
                } else {
                    reference
                        .set_dword(value, 1)
                        .map_err(|error| error.to_string())?;
                }
            }
            Ok(())
        }
        ToggleKind::OpenWith => {
            for source in &item.sources {
                if enabled {
                    source
                        .delete_value("NoOpenWith")
                        .map_err(|error| error.to_string())?;
                } else {
                    source
                        .set_string("NoOpenWith", "")
                        .map_err(|error| error.to_string())?;
                }
            }
            Ok(())
        }
        ToggleKind::FileAttribute => {
            if let Some(path) = &item.file_path {
                winutil::set_hidden(path, !enabled).map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        ToggleKind::Packaged => crate::packaged::set_enabled(item, enabled),
        ToggleKind::None => Err("该项不支持启用/禁用".to_owned()),
    }
}

fn move_variant_key(source: &RegRef, enabled: bool) -> std::io::Result<()> {
    let Some(parent) = source.parent() else {
        return Ok(());
    };
    let parent_name = parent.key_name();
    let (target_name, target_parent) = if enabled {
        let name = parent_name.strip_prefix('-').unwrap_or(parent_name);
        if name == parent_name {
            return Ok(());
        }
        (
            name.to_owned(),
            parent
                .parent()
                .map(|grand| grand.child(name))
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidInput, "no parent")
                })?,
        )
    } else {
        if parent_name.starts_with('-') {
            return Ok(());
        }
        let name = format!("-{parent_name}");
        (
            name.clone(),
            parent
                .parent()
                .map(|grand| grand.child(&name))
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidInput, "no parent")
                })?,
        )
    };
    if target_parent.key_name() == parent_name {
        return Ok(());
    }
    let _ = target_name;
    let target = target_parent.child(source.key_name());
    if target.exists() {
        let _ = target.delete_tree();
    }
    registry::move_key(source, &target)
}

pub fn delete_item(item: &MenuItem) -> Result<(), String> {
    match item.kind {
        ItemKind::Shell | ItemKind::ShellEx | ItemKind::NewItem | ItemKind::OpenWith => {
            for source in &item.sources {
                source.delete_tree().map_err(|error| error.to_string())?;
            }
            Ok(())
        }
        ItemKind::FileLink | ItemKind::WinX => {
            if let Some(path) = &item.file_path {
                if path.is_dir() {
                    std::fs::remove_dir_all(path).map_err(|error| error.to_string())
                } else {
                    std::fs::remove_file(path).map_err(|error| error.to_string())
                }
            } else {
                Err("没有可删除的文件路径".to_owned())
            }
        }
        ItemKind::Rule | ItemKind::Jump | ItemKind::WinXGroup | ItemKind::Packaged => {
            Err("该项不支持删除".to_owned())
        }
    }
}

pub fn set_shell_text(item: &MenuItem, text: &str) -> Result<(), String> {
    if item.kind != ItemKind::Shell && item.kind != ItemKind::OpenWith {
        return Err("该项不支持重命名".to_owned());
    }
    if item.kind == ItemKind::OpenWith {
        for source in &item.sources {
            source
                .set_string("FriendlyAppName", text)
                .map_err(|error| error.to_string())?;
        }
        return Ok(());
    }
    for source in &item.sources {
        if text.trim().is_empty() {
            source
                .delete_value("MUIVerb")
                .map_err(|error| error.to_string())?;
        } else {
            source
                .set_string("MUIVerb", text)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn set_shell_command(item: &MenuItem, command: &str) -> Result<(), String> {
    if item.kind != ItemKind::Shell {
        return Err("只有 Shell 菜单项支持修改命令".to_owned());
    }
    for source in &item.sources {
        let command_ref = source.child("command");
        if command.trim().is_empty() {
            let _ = command_ref.delete_value("");
        } else {
            command_ref
                .set_default(command)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn set_shell_icon(item: &MenuItem, icon: &str) -> Result<(), String> {
    if item.kind != ItemKind::Shell {
        return Err("只有 Shell 菜单项支持修改图标".to_owned());
    }
    for source in &item.sources {
        if icon.trim().is_empty() {
            source
                .delete_value("Icon")
                .map_err(|error| error.to_string())?;
        } else {
            source
                .set_string("Icon", icon)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn add_shell_item(
    scene: SceneId,
    key_name: &str,
    text: &str,
    command: &str,
    icon: &str,
) -> Result<String, String> {
    let key_name = key_name.trim().trim_matches('\\');
    if key_name.is_empty() || key_name.contains('\\') {
        return Err("项名不能为空且不能包含反斜杠".to_owned());
    }
    let root = scene
        .primary_root()
        .ok_or_else(|| "当前场景不支持新增 Shell 项".to_owned())?;
    let (shell_ref, logical_root) = if scene == SceneId::CommandStore {
        (
            RegRef::new(crate::registry::Hive::Hklm, COMMAND_STORE_REL),
            format!("HKEY_LOCAL_MACHINE\\{COMMAND_STORE_REL}"),
        )
    } else {
        (
            hkcu_classes(&format!("{root}\\shell")),
            format!("HKEY_CLASSES_ROOT\\{root}\\shell"),
        )
    };
    let existing = if scene == SceneId::CommandStore {
        shell_ref.child(key_name).exists()
    } else {
        classes_candidates(&format!("{root}\\shell\\{key_name}"))
            .iter()
            .any(RegRef::exists)
    };
    if existing {
        return Err("同名菜单项已存在".to_owned());
    }
    let item_ref = shell_ref.child(key_name);
    item_ref.ensure_key().map_err(|error| error.to_string())?;
    if !text.trim().is_empty() {
        item_ref
            .set_string("MUIVerb", text.trim())
            .map_err(|error| error.to_string())?;
    }
    if !command.trim().is_empty() {
        item_ref
            .child("command")
            .set_default(command.trim())
            .map_err(|error| error.to_string())?;
    }
    if !icon.trim().is_empty() {
        item_ref
            .set_string("Icon", icon.trim())
            .map_err(|error| error.to_string())?;
    }
    Ok(format!(
        "shell:{}",
        format!("{logical_root}\\{key_name}").to_lowercase()
    ))
}

pub fn add_shellex_item(
    scene: SceneId,
    root_override: Option<&str>,
    guid: &str,
) -> Result<String, String> {
    let guid = normalize_guid(guid).ok_or_else(|| "GUID 格式不正确".to_owned())?;
    let root = root_override
        .or_else(|| scene.primary_root())
        .ok_or_else(|| "当前场景不支持新增 ShellEx 处理器".to_owned())?;
    let part = if scene == SceneId::DragDrop {
        "DragDropHandlers"
    } else {
        "ContextMenuHandlers"
    };
    let base = hkcu_classes(&format!("{root}\\ShellEx\\{part}"));
    let target = base.child(&guid);
    if target.exists() {
        return Err("该 GUID 已在此场景注册".to_owned());
    }
    target.ensure_key().map_err(|error| error.to_string())?;
    target
        .set_default(&guid)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "shellex:{}",
        format!("HKEY_CLASSES_ROOT\\{root}\\ShellEx\\{part}\\{guid}").to_lowercase()
    ))
}

pub fn add_new_item(extension: &str) -> Result<String, String> {
    let ext = normalize_extension(extension);
    if ext.is_empty() || ext == "." {
        return Err("扩展名不能为空".to_owned());
    }
    if resolve_open_mode(&ext).is_none() {
        return Err("该扩展名没有关联打开方式，资源管理器不会显示新建菜单".to_owned());
    }
    if classes_candidates(&ext)
        .iter()
        .any(|candidate| candidate.child("ShellNew").exists())
    {
        return Err("该扩展名已有新建项".to_owned());
    }
    let target = hkcu_classes(&format!("{ext}\\ShellNew"));
    target.ensure_key().map_err(|error| error.to_string())?;
    target
        .set_string("NullFile", "")
        .map_err(|error| error.to_string())?;
    Ok(format!("new:{}", ext.to_lowercase()))
}

pub fn add_open_with_item(path: &str, name: &str) -> Result<String, String> {
    let path = PathBuf::from(path.trim().trim_matches('"'));
    if !path.is_file() {
        return Err("指定的程序文件不存在".to_owned());
    }
    let app_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "无法读取程序文件名".to_owned())?;
    let app_ref = hkcu_classes(&format!("Applications\\{app_name}"));
    if app_ref.exists() {
        return Err("该程序已在 Applications 中注册".to_owned());
    }
    app_ref.ensure_key().map_err(|error| error.to_string())?;
    let display_name = if name.trim().is_empty() {
        path.file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| app_name.clone())
    } else {
        name.trim().to_owned()
    };
    app_ref
        .set_string("FriendlyAppName", &display_name)
        .map_err(|error| error.to_string())?;
    app_ref
        .child("DefaultIcon")
        .set_default(&format!("{},0", path.display()))
        .map_err(|error| error.to_string())?;
    app_ref
        .child("shell")
        .child("open")
        .child("command")
        .set_default(&format!("\"{}\" \"%1\"", path.display()))
        .map_err(|error| error.to_string())?;
    Ok(format!("openwith:{}", app_name.to_lowercase()))
}

#[allow(dead_code)]
pub fn shell_open_mode(ext: &str) -> Option<String> {
    resolve_open_mode(ext)
}
