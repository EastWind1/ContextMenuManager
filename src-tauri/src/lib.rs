mod api;
mod config;
mod icons;
mod packaged;
mod registry;
mod scan;
mod scenes;
mod winutil;

pub fn run() {
    tauri::Builder::default()
        .manage(api::AppState::default())
        .invoke_handler(tauri::generate_handler![
            api::get_meta,
            api::get_status,
            api::get_settings,
            api::save_settings,
            api::set_always_on_top,
            api::scan_scene,
            api::search_all,
            api::resolve_icons,
            api::backup_registry,
            api::open_path,
            api::toggle_item,
            api::delete_item,
            api::set_name,
            api::set_command,
            api::set_icon,
            api::add_shell,
            api::add_shellex,
            api::add_new,
            api::add_open_with,
            api::open_regedit,
            api::open_file_location,
            api::open_regedit_path,
            api::open_send_to,
            api::open_winx,
            api::open_config_dir,
            api::restart_explorer,
            api::elevate,
            api::open_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running ContextMenuManagerRS");
}
