//! Global hotkey listener using rdev.
//!
//! rdev hooks into the OS keyboard event stream (low-level keyboard hook on
//! Windows, CGEventTap on macOS, evdev on Linux). It gives us press AND
//! release events for any physical key — necessary for "hold to record"
//! behavior, which `RegisterHotKey`/`tauri-plugin-global-shortcut` cannot
//! provide on Windows.
//!
//! Two modes are supported:
//!   - hold:   record while the chosen key is held down; stop on release.
//!   - toggle: each press flips the recording state; release is ignored.
//!
//! The listener thread is spawned once at app startup and runs for the
//! lifetime of the process. Configuration changes (key, mode) are read
//! through a shared `parking_lot::RwLock<HotkeyConfig>` so the user can
//! change the binding without restarting.

use parking_lot::RwLock;
use rdev::{Event, EventType, Key as RKey};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyMode {
    Hold,
    Toggle,
}

impl HotkeyMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "toggle" => Self::Toggle,
            _ => Self::Hold,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKey {
    RightCtrl,
    LeftCtrl,
    RightAlt,
    LeftAlt,
    F9,
}

impl HotkeyKey {
    pub fn parse(s: &str) -> Self {
        match s {
            "left_ctrl" => Self::LeftCtrl,
            "right_alt" => Self::RightAlt,
            "left_alt" => Self::LeftAlt,
            "f9" => Self::F9,
            _ => Self::RightCtrl,
        }
    }
    fn matches(&self, k: RKey) -> bool {
        match self {
            HotkeyKey::RightCtrl => matches!(k, RKey::ControlRight),
            HotkeyKey::LeftCtrl => matches!(k, RKey::ControlLeft),
            HotkeyKey::RightAlt => matches!(k, RKey::AltGr | RKey::Alt),
            HotkeyKey::LeftAlt => matches!(k, RKey::Alt),
            HotkeyKey::F9 => matches!(k, RKey::F9),
        }
    }
}

#[derive(Clone)]
pub struct HotkeyConfigHandle {
    inner: Arc<RwLock<(HotkeyKey, HotkeyMode)>>,
}

impl HotkeyConfigHandle {
    pub fn new(key: HotkeyKey, mode: HotkeyMode) -> Self {
        Self {
            inner: Arc::new(RwLock::new((key, mode))),
        }
    }
    pub fn set(&self, key: HotkeyKey, mode: HotkeyMode) {
        *self.inner.write() = (key, mode);
    }
    fn snapshot(&self) -> (HotkeyKey, HotkeyMode) {
        *self.inner.read()
    }
}

/// Spawns the rdev listener thread. Safe to call once at startup.
/// `on_start` fires when dictation should begin; `on_stop` when it should end.
pub fn spawn_listener<F, G>(config: HotkeyConfigHandle, on_start: F, on_stop: G)
where
    F: Fn() + Send + Sync + 'static,
    G: Fn() + Send + Sync + 'static,
{
    thread::Builder::new()
        .name("whisper-hotkey".into())
        .spawn(move || {
            let key_down = AtomicBool::new(false);
            let active = AtomicBool::new(false);

            let cb = move |event: Event| {
                let (cfg_key, cfg_mode) = config.snapshot();
                match event.event_type {
                    EventType::KeyPress(k) if cfg_key.matches(k) => {
                        // Suppress synthetic auto-repeat by tracking key_down.
                        if key_down.swap(true, Ordering::Relaxed) {
                            return;
                        }
                        match cfg_mode {
                            HotkeyMode::Hold => {
                                if !active.swap(true, Ordering::Relaxed) {
                                    on_start();
                                }
                            }
                            HotkeyMode::Toggle => {
                                let new = !active.load(Ordering::Relaxed);
                                active.store(new, Ordering::Relaxed);
                                if new {
                                    on_start();
                                } else {
                                    on_stop();
                                }
                            }
                        }
                    }
                    EventType::KeyRelease(k) if cfg_key.matches(k) => {
                        key_down.store(false, Ordering::Relaxed);
                        if matches!(cfg_mode, HotkeyMode::Hold)
                            && active.swap(false, Ordering::Relaxed)
                        {
                            on_stop();
                        }
                    }
                    _ => {}
                }
            };

            if let Err(e) = rdev::listen(cb) {
                tracing::error!(error = ?e, "rdev hotkey listener exited");
            }
        })
        .expect("spawning hotkey thread");
}

