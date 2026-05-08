//! Central app state and the dictation pipeline coordinator.
//!
//! `AppState` is shared between the hotkey listener (a non-Tauri thread)
//! and Tauri command handlers. It holds the recorder, settings, history,
//! and the broadcast channel used to notify the UI of state transitions.
//!
//! When the hotkey fires `start`, we begin recording. When `stop` fires we
//! finalize the WAV, transcribe, post-process, and inject the result.

use anyhow::{Context, Result};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use tokio::runtime::Handle;
use uuid::Uuid;

use crate::audio::Recorder;
use crate::context;
use crate::history::{History, HistoryItem};
use crate::injector::Injector;
use crate::postprocess::PostProcessor;
use crate::settings::{decrypt_api_key, SettingsHandle};
use crate::transcription::TranscriptionService;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    PostProcessing,
    Injecting,
    Error,
}

#[derive(Clone, Serialize)]
pub struct PhaseEvent {
    pub phase: Phase,
    pub message: Option<String>,
}

pub struct AppState {
    pub settings: SettingsHandle,
    pub recorder: Arc<Recorder>,
    pub history: History,
    pipeline_running: AtomicBool,
    app_handle: Mutex<Option<AppHandle>>,
    /// Tokio runtime handle; set on app setup. The hotkey thread uses this
    /// to dispatch async work from sync callbacks.
    runtime: Mutex<Option<Handle>>,
}

impl AppState {
    pub fn new(settings: SettingsHandle) -> Self {
        Self {
            settings,
            recorder: Arc::new(Recorder::new()),
            history: History::default(),
            pipeline_running: AtomicBool::new(false),
            app_handle: Mutex::new(None),
            runtime: Mutex::new(None),
        }
    }

    pub fn install(self: &Arc<Self>, handle: AppHandle, runtime: Handle) {
        *self.app_handle.lock() = Some(handle);
        *self.runtime.lock() = Some(runtime);
    }

    pub fn emit_phase(&self, phase: Phase, message: Option<String>) {
        if let Some(h) = self.app_handle.lock().clone() {
            let _ = h.emit("phase", PhaseEvent { phase, message });
            update_overlay_visibility(&h, phase);
        }
    }

    /// Begin recording. Safe to call multiple times — second call is a no-op
    /// while a pipeline is in flight.
    pub fn begin_recording(self: &Arc<Self>) {
        if self.recorder.is_recording() || self.pipeline_running.load(Ordering::Relaxed) {
            return;
        }
        let device = self.settings.read().audio_device;
        if let Err(e) = self.recorder.start(&device) {
            tracing::error!(error = %e, "failed to start recording");
            self.emit_phase(Phase::Error, Some(format!("mic error: {e}")));
            return;
        }
        self.emit_phase(Phase::Recording, None);
    }

    /// End recording and run the transcribe → restructure → paste pipeline.
    pub fn end_recording(self: &Arc<Self>) {
        if !self.recorder.is_recording() {
            return;
        }
        if self.pipeline_running.swap(true, Ordering::Relaxed) {
            return; // pipeline already running
        }
        let me = Arc::clone(self);
        let runtime = self.runtime.lock().clone();
        if let Some(rt) = runtime {
            rt.spawn(async move {
                let result = me.run_pipeline().await;
                me.pipeline_running.store(false, Ordering::Relaxed);
                if let Err(e) = result {
                    tracing::error!(error = %e, "pipeline error");
                    me.emit_phase(Phase::Error, Some(e.to_string()));
                } else {
                    me.emit_phase(Phase::Idle, None);
                }
            });
        } else {
            tracing::error!("no runtime handle to dispatch pipeline");
            self.pipeline_running.store(false, Ordering::Relaxed);
        }
    }

    async fn run_pipeline(self: &Arc<Self>) -> Result<()> {
        let started = Instant::now();
        let id = Uuid::new_v4().to_string();

        // 1. Stop recording, get WAV bytes.
        let wav = self.recorder.stop().context("finalizing recording")?;
        if wav.len() < 44 + 1024 {
            tracing::info!("recording too short, skipping pipeline");
            self.history.push(HistoryItem {
                id,
                timestamp: chrono::Utc::now(),
                raw: String::new(),
                restructured: String::new(),
                duration_ms: started.elapsed().as_millis() as u64,
                error: Some("recording too short".into()),
            });
            return Ok(());
        }

        let settings = self.settings.read();
        let api_key = decrypt_api_key(&settings)?;
        if api_key.is_empty() {
            return Err(anyhow::anyhow!(
                "Groq API key is not set — open Settings to add one"
            ));
        }

        // 2. Transcribe.
        self.emit_phase(Phase::Transcribing, None);
        let transcribe = TranscriptionService::new(api_key.clone())?;
        let raw_text = transcribe.transcribe_wav(wav).await?;
        if raw_text.trim().is_empty() {
            self.history.push(HistoryItem {
                id,
                timestamp: chrono::Utc::now(),
                raw: String::new(),
                restructured: String::new(),
                duration_ms: started.elapsed().as_millis() as u64,
                error: Some("empty transcription".into()),
            });
            return Ok(());
        }

        // 3. Post-process.
        self.emit_phase(Phase::PostProcessing, None);
        let ctx_payload = if settings.capture_window_context {
            context::capture()
        } else {
            Default::default()
        };
        let post = PostProcessor::new(api_key)?;
        let result = post
            .process(
                &raw_text,
                &ctx_payload,
                &settings.custom_vocabulary,
                &settings.custom_system_prompt,
            )
            .await?;

        // 4. Inject.
        let to_paste = if result.restructured.is_empty() {
            raw_text.clone()
        } else {
            result.restructured.clone()
        };
        if !to_paste.is_empty() {
            self.emit_phase(Phase::Injecting, None);
            Injector::paste_text(&to_paste, settings.restore_clipboard).await?;
        }

        let elapsed = started.elapsed().as_millis() as u64;
        self.history.push(HistoryItem {
            id,
            timestamp: chrono::Utc::now(),
            raw: raw_text,
            restructured: result.restructured,
            duration_ms: elapsed,
            error: None,
        });
        Ok(())
    }
}

fn update_overlay_visibility(handle: &AppHandle, phase: Phase) {
    if let Some(win) = handle.get_webview_window("overlay") {
        let want_visible = matches!(
            phase,
            Phase::Recording | Phase::Transcribing | Phase::PostProcessing | Phase::Injecting
        );
        if want_visible {
            let _ = win.show();
            let _ = win.set_always_on_top(true);
        } else {
            let _ = win.hide();
        }
    }
}
