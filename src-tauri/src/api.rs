//! Tauri commands bridging the Vue interface to the registry scanner.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;
use winreg::enums::HKEY_LOCAL_MACHINE;

use crate::config::Settings;
use crate::icons;
use crate::registry::{self, Hive, RegRef};
use crate::scan::{self, IconHint, ItemKind, MenuItem, ScanInputs};
use crate::scenes::{SceneId, Tab};
use crate::winutil;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct AppState {
    settings: Mutex<Settings>,
    items: Mutex<Vec<MenuItem>>,
    scene: Mutex<SceneId>,
    options: Mutex<ScanOptions>,
    index: Mutex<Option<Vec<(SceneId, MenuItem)>>>,
    icon_cache: Mutex<HashMap<String, Option<String>>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: Mutex::new(Settings::load()),
            items: Mutex::new(Vec::new()),
            scene: Mutex::new(SceneId::File),
            options: Mutex::new(ScanOptions::default()),
            index: Mutex::new(None),
            icon_cache: Mutex::new(HashMap::new()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScanOptions {
    pub custom_extension: String,
    pub perceived_type: String,
    pub directory_type: String,
    pub custom_reg_path: String,
    pub analysis_path: String,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            custom_extension: ".txt".to_owned(),
            perceived_type: "Text".to_owned(),
            directory_type: "Document".to_owned(),
            custom_reg_path: "HKEY_CLASSES_ROOT\\Directory\\Background".to_owned(),
            analysis_path: String::new(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabDto {
    pub id: Tab,
    pub title: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneDto {
    pub id: SceneId,
    pub tab: Tab,
    pub title: &'static str,
    pub desc: &'static str,
    pub group_start: bool,
    pub primary_root: Option<&'static str>,
    pub uses_shell_ex: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaDto {
    pub tabs: Vec<TabDto>,
    pub scenes: Vec<SceneDto>,
    pub version: &'static str,
    pub admin: bool,
    pub hint: String,
    pub config_dir: String,
    pub windows11: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub admin: bool,
    pub hint: String,
    pub config_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootDto {
    pub label: String,
    pub path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    pub uid: String,
    pub kind: ItemKind,
    pub kind_label: &'static str,
    pub name: String,
    pub subtitle: String,
    pub enabled: bool,
    pub command: Option<String>,
    pub reg_path: String,
    pub physical_paths: Vec<String>,
    pub source_text: String,
    pub file_path: Option<String>,
    pub guid: Option<String>,
    pub icon: Option<String>,
    pub has_submenu: bool,
    pub is_graphic: bool,
    pub modern: bool,
    pub can_toggle: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub is_group: bool,
    pub note: Option<String>,
    pub key_name: String,
    pub protected: bool,
    pub icon_key: String,
    pub icon_hint: IconHint,
    pub rules: Vec<String>,
    pub jump_scene: Option<SceneId>,
    pub jump_extension: Option<String>,
    pub jump_perceived_type: Option<String>,
}

impl From<&MenuItem> for ItemDto {
    fn from(item: &MenuItem) -> Self {
        let icon_hint = item.icon_hint();
        Self {
            uid: item.uid.clone(),
            kind: item.kind,
            kind_label: kind_label(item.kind),
            name: item.name.clone(),
            subtitle: item.subtitle.clone(),
            enabled: item.enabled,
            command: item.command.clone(),
            reg_path: item.reg_path.clone(),
            physical_paths: item.physical_paths.clone(),
            source_text: item.source_text(),
            file_path: item
                .file_path
                .as_ref()
                .map(|path| path.display().to_string()),
            guid: item.guid.clone(),
            icon: item.icon.clone(),
            has_submenu: item.has_submenu,
            is_graphic: item.is_graphic,
            modern: item.modern,
            can_toggle: item.can_toggle,
            can_edit: item.can_edit,
            can_delete: item.can_delete,
            is_group: item.is_group,
            note: item.note.clone(),
            key_name: item.key_name.clone(),
            protected: item.protected,
            icon_key: icons::hint_key(&icon_hint),
            icon_hint,
            rules: item
                .rules
                .iter()
                .map(|(reference, value)| format!("{}  ->  {}", reference.display_path(), value))
                .collect(),
            jump_scene: item.jump.as_ref().map(|target| target.scene),
            jump_extension: item
                .jump
                .as_ref()
                .and_then(|target| target.extension.clone()),
            jump_perceived_type: item
                .jump
                .as_ref()
                .and_then(|target| target.perceived_type.clone()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResultDto {
    pub scene: SceneId,
    pub items: Vec<ItemDto>,
    pub note: String,
    pub roots: Vec<RootDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult {
    pub message: String,
    #[serde(flatten)]
    pub scan: ScanResultDto,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHitDto {
    pub scene: SceneId,
    pub uid: String,
    pub name: String,
    pub detail: String,
    pub source: String,
    pub enabled: bool,
    pub is_graphic: bool,
    pub modern: bool,
    pub icon_key: String,
    pub icon_hint: IconHint,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultDto {
    pub hits: Vec<SearchHitDto>,
    pub indexed: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconDto {
    pub key: String,
    pub data_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub directory: String,
    pub exported: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

/* ------------------------------- metadata -------------------------------- */

#[tauri::command]
pub fn get_meta(_state: State<'_, AppState>) -> MetaDto {
    let tabs = Tab::ALL
        .iter()
        .map(|tab| TabDto {
            id: *tab,
            title: tab.title(),
        })
        .collect();
    let scenes = Tab::ALL
        .iter()
        .flat_map(|tab| {
            SceneId::tab_scenes(*tab).iter().map(|scene| SceneDto {
                id: *scene,
                tab: scene.tab(),
                title: scene.title(),
                desc: scene.desc(),
                group_start: scene.starts_group(),
                primary_root: scene.primary_root(),
                uses_shell_ex: scene.uses_shell_ex(),
            })
        })
        .collect();
    MetaDto {
        tabs,
        scenes,
        version: VERSION,
        admin: winutil::is_admin(),
        hint: winutil::run_as_admin_hint().to_owned(),
        config_dir: winutil::config_dir().display().to_string(),
        windows11: is_windows_11(),
    }
}

fn is_windows_11() -> bool {
    winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .ok()
        .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|value| value.trim().parse::<u32>().ok())
        .map(|build| build >= 22000)
        .unwrap_or(true)
}

#[tauri::command]
pub fn get_status(_state: State<'_, AppState>) -> StatusDto {
    StatusDto {
        admin: winutil::is_admin(),
        hint: winutil::run_as_admin_hint().to_owned(),
        config_dir: winutil::config_dir().display().to_string(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    settings.save().map_err(|error| error.to_string())?;
    *state.settings.lock().unwrap() = settings;
    invalidate_index(&state);
    Ok(())
}

#[tauri::command]
pub fn set_always_on_top(window: tauri::Window, value: bool) -> Result<(), String> {
    window
        .set_always_on_top(value)
        .map_err(|error| error.to_string())
}

/* -------------------------------- scanning -------------------------------- */

fn scan_impl(state: &AppState, scene: SceneId, options: ScanOptions) -> ScanResultDto {
    let settings = state.settings.lock().unwrap().clone();
    let result = {
        let inputs = ScanInputs {
            settings: &settings,
            custom_extension: &options.custom_extension,
            perceived_type: &options.perceived_type,
            directory_type: &options.directory_type,
            custom_reg_path: &options.custom_reg_path,
            analysis_path: &options.analysis_path,
        };
        scan::scan_scene(scene, &inputs)
    };
    *state.items.lock().unwrap() = result.items.clone();
    *state.scene.lock().unwrap() = scene;
    *state.options.lock().unwrap() = options;
    let roots = scene
        .shell_roots(&settings)
        .into_iter()
        .map(|root| RootDto {
            label: root.label.to_owned(),
            path: root.path.to_owned(),
        })
        .collect();
    ScanResultDto {
        scene,
        items: result.items.iter().map(ItemDto::from).collect(),
        note: result.note,
        roots,
    }
}

#[tauri::command(async)]
pub fn scan_scene(
    state: State<'_, AppState>,
    scene: SceneId,
    options: ScanOptions,
) -> ScanResultDto {
    let options_changed = {
        let current = state.options.lock().unwrap();
        current.custom_extension != options.custom_extension
            || current.perceived_type != options.perceived_type
            || current.directory_type != options.directory_type
            || current.custom_reg_path != options.custom_reg_path
            || current.analysis_path != options.analysis_path
    };
    if options_changed {
        invalidate_index(&state);
    }
    scan_impl(&state, scene, options)
}

fn invalidate_index(state: &AppState) {
    *state.index.lock().unwrap() = None;
}

fn build_index(state: &AppState) -> Vec<(SceneId, MenuItem)> {
    if let Some(index) = state.index.lock().unwrap().clone() {
        return index;
    }
    let settings = state.settings.lock().unwrap().clone();
    let options = state.options.lock().unwrap().clone();
    let inputs = ScanInputs {
        settings: &settings,
        custom_extension: &options.custom_extension,
        perceived_type: &options.perceived_type,
        directory_type: &options.directory_type,
        custom_reg_path: &options.custom_reg_path,
        analysis_path: &options.analysis_path,
    };
    let mut index = Vec::new();
    for tab in Tab::ALL {
        for scene in SceneId::tab_scenes(tab) {
            if matches!(
                scene,
                SceneId::Settings
                    | SceneId::About
                    | SceneId::CustomExtension
                    | SceneId::PerceivedType
                    | SceneId::DirectoryType
                    | SceneId::CustomRegPath
                    | SceneId::MenuAnalysis
            ) {
                continue;
            }
            let result = scan::scan_scene(*scene, &inputs);
            index.extend(
                result
                    .items
                    .into_iter()
                    .filter(|item| !item.is_group)
                    .map(|item| (*scene, item)),
            );
        }
    }
    *state.index.lock().unwrap() = Some(index.clone());
    index
}

#[tauri::command(async)]
pub fn search_all(
    state: State<'_, AppState>,
    query: String,
    refresh: Option<bool>,
) -> SearchResultDto {
    if refresh.unwrap_or(false) {
        invalidate_index(&state);
    }
    let index = build_index(&state);
    let query = query.trim().to_lowercase();
    let mut hits = Vec::new();
    if !query.is_empty() {
        for (scene, item) in &index {
            let haystack = format!(
                "{} {} {} {} {}",
                item.name,
                item.subtitle,
                item.reg_path,
                item.source_text(),
                item.key_name
            );
            if !haystack.to_lowercase().contains(&query) {
                continue;
            }
            let hint = item.icon_hint();
            hits.push(SearchHitDto {
                scene: *scene,
                uid: item.uid.clone(),
                name: item.name.clone(),
                detail: item.subtitle.clone(),
                source: item.source_text(),
                enabled: item.enabled,
                is_graphic: item.is_graphic,
                modern: item.modern,
                icon_key: icons::hint_key(&hint),
                icon_hint: hint,
            });
        }
    }
    SearchResultDto {
        hits,
        indexed: index.len(),
    }
}

#[tauri::command(async)]
pub fn resolve_icons(state: State<'_, AppState>, hints: Vec<IconHint>) -> Vec<IconDto> {
    let mut cache = state.icon_cache.lock().unwrap();
    hints
        .into_iter()
        .map(|hint| {
            let key = icons::hint_key(&hint);
            let data_url = if let Some(cached) = cache.get(&key) {
                cached.clone()
            } else {
                let value = icons::data_url(&hint);
                cache.insert(key.clone(), value.clone());
                value
            };
            IconDto { key, data_url }
        })
        .collect()
}

#[tauri::command(async)]
pub fn backup_registry(
    state: State<'_, AppState>,
    uid: Option<String>,
) -> Result<BackupResult, String> {
    let scene = *state.scene.lock().unwrap();
    let scene_title = scene.title();
    let items = if let Some(uid) = uid.as_deref() {
        vec![find_item(&state, uid)?]
    } else {
        state.items.lock().unwrap().clone()
    };

    let mut targets = Vec::new();
    let mut seen = HashSet::new();
    for item in &items {
        for source in &item.sources {
            collect_source_target(source, &mut targets, &mut seen);
        }
        for (reference, _) in &item.rules {
            collect_source_target(reference, &mut targets, &mut seen);
        }
        if item.sources.is_empty() && item.rules.is_empty() {
            for path in &item.physical_paths {
                collect_string_target(path, &mut targets, &mut seen);
            }
        }
    }
    if targets.is_empty() {
        return Err(
            "当前场景没有可导出的注册表项；请选择包含注册表项的场景，或先刷新列表。".to_owned(),
        );
    }

    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let directory = winutil::config_dir()
        .join("backups")
        .join(format!("{stamp}_{}", sanitize_component(scene_title)));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;

    let mut manifest = format!(
        "ContextMenuManager RS registry backup\r\nScene: {scene_title}\r\nCreated: {}\r\nItems: {}\r\n\r\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        items.len()
    );
    let mut exported = 0usize;
    let mut failed = 0usize;
    let mut errors = Vec::new();

    for (index, target) in targets.iter().enumerate() {
        let suffix = if target.reg32 { "_32" } else { "" };
        let file_name = format!(
            "{:03}_{}{}.reg",
            index + 1,
            sanitize_component(&target.key),
            suffix
        );
        let file_path = directory.join(&file_name);
        let file_arg = file_path.to_string_lossy().to_string();
        let mut command = Command::new("reg.exe");
        command
            .arg("export")
            .arg(&target.key)
            .arg(&file_arg)
            .arg("/y");
        if target.reg32 {
            command.arg("/reg:32");
        }
        let output = command.output();
        match output {
            Ok(output) if output.status.success() => {
                exported += 1;
                manifest.push_str(&format!(
                    "{file_name} = {}{}\r\n",
                    target.key,
                    if target.reg32 { "  [32-bit]" } else { "" }
                ));
            }
            Ok(output) => {
                failed += 1;
                errors.push(format!(
                    "{}: 导出失败（退出码 {:?}）",
                    target.key,
                    output.status.code()
                ));
            }
            Err(error) => {
                failed += 1;
                errors.push(format!("{}: {error}", target.key));
            }
        }
    }
    std::fs::write(directory.join("manifest.txt"), manifest).map_err(|error| error.to_string())?;
    Ok(BackupResult {
        directory: directory.display().to_string(),
        exported,
        failed,
        errors,
    })
}

struct BackupTarget {
    key: String,
    reg32: bool,
}

fn collect_source_target(
    source: &RegRef,
    targets: &mut Vec<BackupTarget>,
    seen: &mut HashSet<String>,
) {
    let (root, reg32) = match source.hive {
        Hive::Hkcr => ("HKEY_CLASSES_ROOT", false),
        Hive::Hkcu => ("HKEY_CURRENT_USER", false),
        Hive::Hklm => (
            "HKEY_LOCAL_MACHINE",
            source.view == crate::registry::View::Wow32,
        ),
    };
    let key = format!("{root}\\{}", source.path);
    let dedupe = format!(
        "{}:{}",
        if reg32 { "32" } else { "64" },
        key.to_ascii_lowercase()
    );
    if seen.insert(dedupe) {
        targets.push(BackupTarget { key, reg32 });
    }
}

fn collect_string_target(path: &str, targets: &mut Vec<BackupTarget>, seen: &mut HashSet<String>) {
    let path = path.trim();
    if !path.to_ascii_uppercase().starts_with("HKEY_") {
        return;
    }
    let dedupe = format!("64:{}", path.to_ascii_lowercase());
    if seen.insert(dedupe) {
        targets.push(BackupTarget {
            key: path.to_owned(),
            reg32: false,
        });
    }
}

fn sanitize_component(value: &str) -> String {
    let mut result = String::new();
    for ch in value.chars() {
        if result.chars().count() >= 64 {
            break;
        }
        if ch.is_alphanumeric() || matches!(ch, '-' | '_' | '{' | '}') {
            result.push(ch);
        } else {
            result.push('_');
        }
    }
    if result.is_empty() {
        "key".to_owned()
    } else {
        result
    }
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    winutil::open_folder(Path::new(&path)).map_err(|error| error.to_string())
}

/* -------------------------------- actions --------------------------------- */

fn find_item(state: &AppState, uid: &str) -> Result<MenuItem, String> {
    state
        .items
        .lock()
        .unwrap()
        .iter()
        .find(|item| item.uid == uid)
        .cloned()
        .ok_or_else(|| "未找到该菜单项，请重新扫描".to_owned())
}

fn after_mutation(state: &AppState, scene: SceneId, message: impl Into<String>) -> CommandResult {
    invalidate_index(state);
    let options = state.options.lock().unwrap().clone();
    let scan = scan_impl(state, scene, options);
    CommandResult {
        message: message.into(),
        scan,
    }
}

fn after_current_mutation(state: &AppState, message: impl Into<String>) -> CommandResult {
    let scene = *state.scene.lock().unwrap();
    after_mutation(state, scene, message)
}

#[tauri::command(async)]
pub fn toggle_item(
    state: State<'_, AppState>,
    uid: String,
    enabled: bool,
) -> Result<CommandResult, String> {
    let item = find_item(&state, &uid)?;
    scan::set_enabled(&item, enabled)?;
    let message = if item.kind == ItemKind::Packaged {
        if enabled {
            format!("已启用：{}（重启资源管理器后生效）", item.name)
        } else {
            format!("已禁用：{}（重启资源管理器后生效）", item.name)
        }
    } else if enabled {
        format!("已启用：{}", item.name)
    } else {
        format!("已禁用：{}", item.name)
    };
    Ok(after_current_mutation(&state, message))
}

#[tauri::command(async)]
pub fn delete_item(state: State<'_, AppState>, uid: String) -> Result<CommandResult, String> {
    let item = find_item(&state, &uid)?;
    scan::delete_item(&item)?;
    Ok(after_current_mutation(
        &state,
        format!("已删除：{}", item.name),
    ))
}

#[tauri::command(async)]
pub fn set_name(
    state: State<'_, AppState>,
    uid: String,
    value: String,
) -> Result<CommandResult, String> {
    let item = find_item(&state, &uid)?;
    scan::set_shell_text(&item, &value)?;
    Ok(after_current_mutation(
        &state,
        "修改已保存；资源管理器可能需要刷新或重启",
    ))
}

#[tauri::command(async)]
pub fn set_command(
    state: State<'_, AppState>,
    uid: String,
    value: String,
) -> Result<CommandResult, String> {
    let item = find_item(&state, &uid)?;
    scan::set_shell_command(&item, &value)?;
    Ok(after_current_mutation(
        &state,
        "修改已保存；资源管理器可能需要刷新或重启",
    ))
}

#[tauri::command(async)]
pub fn set_icon(
    state: State<'_, AppState>,
    uid: String,
    value: String,
) -> Result<CommandResult, String> {
    let item = find_item(&state, &uid)?;
    scan::set_shell_icon(&item, &value)?;
    Ok(after_current_mutation(
        &state,
        "修改已保存；资源管理器可能需要刷新或重启",
    ))
}

#[tauri::command(async)]
pub fn add_shell(
    state: State<'_, AppState>,
    scene: SceneId,
    key: String,
    text: String,
    command: String,
    icon: String,
) -> Result<CommandResult, String> {
    scan::add_shell_item(scene, &key, &text, &command, &icon)?;
    Ok(after_mutation(&state, scene, "新菜单项已创建"))
}

#[tauri::command(async)]
pub fn add_shellex(
    state: State<'_, AppState>,
    scene: SceneId,
    root: String,
    guid: String,
) -> Result<CommandResult, String> {
    scan::add_shellex_item(scene, Some(&root), &guid)?;
    Ok(after_mutation(&state, scene, "ShellEx 处理器已注册"))
}

#[tauri::command(async)]
pub fn add_new(state: State<'_, AppState>, extension: String) -> Result<CommandResult, String> {
    scan::add_new_item(&extension)?;
    Ok(after_mutation(&state, SceneId::New, "“新建”菜单项已创建"))
}

#[tauri::command(async)]
pub fn add_open_with(
    state: State<'_, AppState>,
    path: String,
    name: String,
) -> Result<CommandResult, String> {
    scan::add_open_with_item(&path, &name)?;
    Ok(after_mutation(
        &state,
        SceneId::OpenWith,
        "程序已注册到“打开方式”",
    ))
}

/* ------------------------------- win helpers ------------------------------ */

#[tauri::command]
pub fn open_regedit(state: State<'_, AppState>, uid: String) -> Result<(), String> {
    let item = find_item(&state, &uid)?;
    let target = item
        .physical_paths
        .first()
        .cloned()
        .unwrap_or_else(|| item.reg_path.clone());
    if !target.to_ascii_uppercase().starts_with("HKEY_") {
        return Err("该项没有可定位的注册表路径".to_owned());
    }
    registry::open_in_regedit(&target).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_file_location(state: State<'_, AppState>, uid: String) -> Result<(), String> {
    let item = find_item(&state, &uid)?;
    let path = item
        .file_path
        .ok_or_else(|| "没有关联的文件路径".to_owned())?;
    winutil::open_folder(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_regedit_path(path: String) -> Result<(), String> {
    registry::open_in_regedit(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_send_to() -> Result<(), String> {
    winutil::open_send_to_folder().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_winx() -> Result<(), String> {
    let dir = winutil::winx_dir();
    let _ = std::fs::create_dir_all(&dir);
    winutil::open_folder(&dir).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_config_dir() -> Result<(), String> {
    let dir = winutil::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    winutil::open_folder(&dir).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn restart_explorer() -> Result<(), String> {
    winutil::restart_explorer().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn elevate() -> Result<(), String> {
    winutil::elevate()
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    winutil::open_url(&url)
}

fn kind_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Shell => "Shell 菜单项",
        ItemKind::ShellEx => "ShellEx 处理器",
        ItemKind::Rule => "系统策略",
        ItemKind::FileLink => "文件/快捷方式",
        ItemKind::NewItem => "ShellNew 项",
        ItemKind::OpenWith => "打开方式程序",
        ItemKind::WinX => "WinX 项",
        ItemKind::WinXGroup => "WinX 分组",
        ItemKind::Jump => "菜单分析结果",
        ItemKind::Packaged => "打包应用菜单",
    }
}
