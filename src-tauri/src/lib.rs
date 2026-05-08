//! Whisper-win — Windows port of the macOS Whisper dictation app.
//!
//! Pipeline: hold Right Ctrl → record mic → Groq Whisper transcribes → Groq
//! Llama-4 Scout restructures into a clean prompt → paste at cursor via
//! clipboard-swap. Tauri 2 + Svelte 5 frontend, Rust backend.

mod audio;
mod commands;
mod context;
mod history;
mod hotkey;
mod injector;
mod postprocess;
mod settings;
mod state;
mod system_prompt;
mod transcription;

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    Manager,
};

use crate::hotkey::{spawn_listener, HotkeyConfigHandle, HotkeyKey, HotkeyMode};
use crate::settings::SettingsHandle;
use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,whisper_win_lib=info".into()),
        )
        .init();

    let initial_settings = settings::load();
    let settings_handle = SettingsHandle::new(initial_settings.clone());
    let state = Arc::new(AppState::new(settings_handle.clone()));

    let hotkey_cfg = HotkeyConfigHandle::new(
        HotkeyKey::parse(&initial_settings.hotkey.key),
        HotkeyMode::parse(&initial_settings.hotkey.mode),
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .manage(Arc::clone(&state))
        .manage(hotkey_cfg.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::list_audio_devices,
            commands::list_history,
            commands::clear_history,
            commands::show_main_window,
            commands::hide_main_window,
            commands::open_settings_dir,
            commands::quit_app,
        ])
        .setup(move |app| {
            let handle = app.handle();
            state.install(handle.clone(), tokio::runtime::Handle::current());

            // Tray menu.
            let show_item = MenuItem::with_id(handle, "show", "Open Whisper", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(handle, "settings_dir", "Open settings folder", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(handle, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(handle, &[&show_item, &settings_item, &quit_item])?;

            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(handle.default_window_icon().cloned().unwrap_or_else(|| {
                    // Fallback: 1x1 transparent pixel so build never fails for missing icon.
                    tauri::image::Image::new_owned(vec![0, 0, 0, 0], 1, 1)
                }))
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "settings_dir" => {
                        let _ = commands::open_settings_dir();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { .. } = event {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(handle)?;

            // First-run: show the main window if not onboarded yet.
            if !state.settings.read().onboarded {
                if let Some(win) = handle.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }

            // Spawn the global hotkey listener with closures bound to AppState.
            let start_state = Arc::clone(&state);
            let stop_state = Arc::clone(&state);
            spawn_listener(
                hotkey_cfg.clone(),
                move || start_state.begin_recording(),
                move || stop_state.end_recording(),
            );

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Close-to-tray for the main window.
                if window.label() == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
