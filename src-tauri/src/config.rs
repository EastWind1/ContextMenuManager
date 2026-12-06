use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::winutil;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub dark: bool,
    pub show_file_path: bool,
    pub hide_disabled: bool,
    pub merge_desktop_background: bool,
    #[serde(rename = "scan32Bit")]
    pub scan_32bit: bool,
    pub hide_sys_store_items: bool,
    pub confirm_delete: bool,
    pub always_on_top: bool,
    pub graphics_only: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            show_file_path: true,
            hide_disabled: false,
            // The important compatibility fix: the desktop scene also reads
            // Directory\Background, where many display drivers register.
            merge_desktop_background: true,
            scan_32bit: true,
            hide_sys_store_items: true,
            confirm_delete: true,
            always_on_top: false,
            graphics_only: false,
        }
    }
}

impl Settings {
    pub fn config_file() -> PathBuf {
        winutil::config_dir().join("config.ini")
    }

    pub fn load() -> Self {
        let mut settings = Self::default();
        let Ok(text) = std::fs::read_to_string(Self::config_file()) else {
            return settings;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            let on = value == "1" || value.eq_ignore_ascii_case("true");
            match key.trim() {
                "dark" => settings.dark = on,
                "show_file_path" => settings.show_file_path = on,
                "hide_disabled" => settings.hide_disabled = on,
                "merge_desktop_background" => settings.merge_desktop_background = on,
                "scan_32bit" => settings.scan_32bit = on,
                "hide_sys_store_items" => settings.hide_sys_store_items = on,
                "confirm_delete" => settings.confirm_delete = on,
                "always_on_top" => settings.always_on_top = on,
                "graphics_only" => settings.graphics_only = on,
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(winutil::config_dir())?;
        let text = format!(
            "# ContextMenuManager RS configuration\n\
             dark={}\n\
             show_file_path={}\n\
             hide_disabled={}\n\
             merge_desktop_background={}\n\
             scan_32bit={}\n\
             hide_sys_store_items={}\n\
             confirm_delete={}\n\
             always_on_top={}\n\
             graphics_only={}\n",
            self.dark as u8,
            self.show_file_path as u8,
            self.hide_disabled as u8,
            self.merge_desktop_background as u8,
            self.scan_32bit as u8,
            self.hide_sys_store_items as u8,
            self.confirm_delete as u8,
            self.always_on_top as u8,
            self.graphics_only as u8,
        );
        std::fs::write(Self::config_file(), text)
    }
}
