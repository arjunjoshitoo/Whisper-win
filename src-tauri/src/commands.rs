//! Tauri commands exposed to the Svelte frontend.

use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use crate::audio;
use crate::history::HistoryItem;
use crate::hotkey::{HotkeyConfigHandle, HotkeyKey, HotkeyMode};
use crate::settings::{self, encrypt_api_key_in_place, Settings};
use crate::state::AppState;

/// Settings as exposed to the UI. The API key field is plaintext or empty;
/// it is never sent to the UI from disk — only when the user types a new one.
#[derive(serde::Serialize)]
pub struct UiSettings {
    pub has_api_key: bool,
    pub hotkey_key: String,
    pub hotkey_mode: String,
    pub audio_device: String,
    pub custom_vocabulary: String,
    pub custom_system_prompt: String,
    pub capture_window_context: bool,
    pub onboarded: bool,
    pub autostart: bool,
    pub restore_clipboard: bool,
}

impl From<Settings> for UiSettings {
    fn from(s: Settings) -> Self {
        Self {
            has_api_key: !s.groq_api_key.is_empty(),
            hotkey_key: s.hotkey.key,
            hotkey_mode: s.hotkey.mode,
            audio_device: s.audio_device,
            custom_vocabulary: s.custom_vocabulary,
            custom_system_prompt: s.custom_system_prompt,
            capture_window_context: s.capture_window_context,
            onboarded: s.onboarded,
            autostart: s.autostart,
            restore_clipboard: s.restore_clipboard,
        }
    }
}

#[derive(serde::Deserialize)]
pub struct UiSettingsUpdate {
    pub api_key: Option<String>,
    pub hotkey_key: Option<String>,
    pub hotkey_mode: Option<String>,
    pub audio_device: Option<String>,
    pub custom_vocabulary: Option<String>,
    pub custom_system_prompt: Option<String>,
    pub capture_window_context: Option<bool>,
    pub onboarded: Option<bool>,
    pub autostart: Option<bool>,
    pub restore_clipboard: Option<bool>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> UiSettings {
    state.settings.read().into()
}

#[tauri::command]
pub fn update_settings(
    update: UiSettingsUpdate,
    state: State<'_, Arc<AppState>>,
    hotkey_handle: State<'_, HotkeyConfigHandle>,
) -> Result<UiSettings, String> {
    state
        .settings
        .write(|s| {
            if let Some(k) = update.api_key {
                let _ = encrypt_api_key_in_place(s, &k);
            }
            if let Some(v) = update.hotkey_key {
                s.hotkey.key = v;
            }
            if let Some(v) = update.hotkey_mode {
                s.hotkey.mode = v;
            }
            if let Some(v) = update.audio_device {
                s.audio_device = v;
            }
            if let Some(v) = update.custom_vocabulary {
                s.custom_vocabulary = v;
            }
            if let Some(v) = update.custom_system_prompt {
                s.custom_system_prompt = v;
            }
            if let Some(v) = update.capture_window_context {
                s.capture_window_context = v;
            }
            if let Some(v) = update.onboarded {
                s.onboarded = v;
            }
            if let Some(v) = update.autostart {
                s.autostart = v;
            }
            if let Some(v) = update.restore_clipboard {
                s.restore_clipboard = v;
            }
        })
        .map_err(|e| e.to_string())?;

    // Push hotkey changes to the live listener.
    let s = state.settings.read();
    hotkey_handle.set(HotkeyKey::parse(&s.hotkey.key), HotkeyMode::parse(&s.hotkey.mode));

    Ok(s.into())
}

#[tauri::command]
pub fn list_audio_devices() -> Vec<String> {
    audio::list_input_devices().unwrap_or_default()
}

#[tauri::command]
pub fn list_history(state: State<'_, Arc<AppState>>) -> Vec<HistoryItem> {
    state.history.list()
}

#[tauri::command]
pub fn clear_history(state: State<'_, Arc<AppState>>) {
    state.history.clear();
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[tauri::command]
pub fn hide_main_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn open_settings_dir() -> Result<(), String> {
    let dir = settings::settings_dir().map_err(|e| e.to_string())?;
    opener::open(dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

// `opener` crate is provided by tauri-plugin-opener; reuse the system's open
mod opener {
    pub fn open(p: std::path::PathBuf) -> Result<(), String> {
        #[cfg(windows)]
        {
            use std::process::Command;
            Command::new("explorer")
                .arg(p)
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        #[cfg(target_os = "macos")]
        {
            use std::process::Command;
            Command::new("open")
                .arg(p)
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            use std::process::Command;
            Command::new("xdg-open")
                .arg(p)
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }
}
