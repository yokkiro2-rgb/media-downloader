mod commands;
mod database;
mod dependencies;
mod downloader;
mod media_engine;
mod metadata;
mod model;
mod presets;
mod process;
mod queue;
mod results;
mod settings;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows_drag;
#[cfg(windows)]
mod windows_drop;

use queue::Queue;
use std::sync::Arc;
use tauri::{
    AppHandle, Manager, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .register_asynchronous_uri_scheme_protocol("result-media", results::serve)
        .setup(|app| {
            let engine = dependencies::layout(
                &std::env::current_exe()?,
                &app.path().resource_dir()?,
                &app.path().app_local_data_dir()?,
            )?;
            let downloads = app
                .path()
                .download_dir()
                .or_else(|_| app.path().document_dir())?;
            app.manage(Queue::new(engine, downloads, app.handle().clone())?);
            #[cfg(windows)]
            if let Some(main) = app.get_webview_window("main") {
                windows_drop::install(&main)?;
            }
            let show = MenuItem::with_id(app, "show", "Открыть", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::with_id("media")
                .tooltip("Media Downloader")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
                && window
                    .state::<Arc<Queue>>()
                    .settings()
                    .is_ok_and(|s| s.tray)
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    window
                        .state::<Arc<Queue>>()
                        .log(format!("Не удалось свернуть окно: {error}"));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::subscribe,
            commands::inspect,
            commands::enqueue,
            commands::cancel,
            commands::retry,
            commands::history,
            commands::save_settings,
            commands::appearance,
            commands::save_appearance,
            commands::save_preset,
            commands::delete_preset,
            commands::open_result,
            commands::result_details,
            commands::result_waveform,
            commands::save_result_tags,
            commands::drag_result,
            commands::open_logs,
            commands::technical_logs,
            commands::engine_status,
            commands::engine_check,
            commands::engine_update,
            commands::engine_rollback,
            commands::import_paths,
            commands::hide_main
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить Media Downloader");
    app.run(|_, _| {});
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window
            .show()
            .and_then(|_| window.unminimize())
            .and_then(|_| window.set_focus());
    }
}
