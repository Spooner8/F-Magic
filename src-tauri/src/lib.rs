mod commands;
mod config;
mod conversion;
mod file_tools;
mod global_drag_watcher;
mod overlay;
mod platform;
mod settings_window;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, WindowEvent,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![
            commands::list_formats,
            commands::list_actions,
            commands::convert_file,
            commands::run_tool,
            commands::set_menu_active,
            commands::focus_overlay,
            commands::tool_status,
            commands::get_config,
            commands::set_config,
            commands::open_settings,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
        ])
        .on_window_event(|window, event| {
            // Closing the main window should tuck the app into the tray, not
            // quit it outright - the overlay/tray-driven workflow only makes
            // sense if the process keeps running in the background.
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .setup(|app| {
            let menu_active = Arc::new(AtomicBool::new(false));
            app.manage(menu_active.clone());

            if platform::global_overlay_supported() {
                overlay::create(app.handle())?;
                global_drag_watcher::spawn(app.handle().clone(), menu_active);
            } else {
                eprintln!(
                    "system-wide shift-drag overlay not supported on this session; \
                     falling back to the in-window drop zone"
                );
            }

            let show = MenuItem::with_id(app, "show", "Fenster öffnen", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Einstellungen", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &settings, &quit])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "settings" => {
                        let _ = settings_window::open_or_focus(app);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
