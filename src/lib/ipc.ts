import { invoke } from "@tauri-apps/api/core";

export interface UiSettings {
  has_api_key: boolean;
  hotkey_key: string;
  hotkey_mode: string;
  audio_device: string;
  custom_vocabulary: string;
  custom_system_prompt: string;
  capture_window_context: boolean;
  onboarded: boolean;
  autostart: boolean;
  restore_clipboard: boolean;
}

export interface UiSettingsUpdate {
  api_key?: string;
  hotkey_key?: string;
  hotkey_mode?: string;
  audio_device?: string;
  custom_vocabulary?: string;
  custom_system_prompt?: string;
  capture_window_context?: boolean;
  onboarded?: boolean;
  autostart?: boolean;
  restore_clipboard?: boolean;
}

export interface HistoryItem {
  id: string;
  timestamp: string;
  raw: string;
  restructured: string;
  duration_ms: number;
  error: string | null;
}

export type Phase =
  | "idle"
  | "recording"
  | "transcribing"
  | "postprocessing"
  | "injecting"
  | "error";

export interface PhaseEvent {
  phase: Phase;
  message: string | null;
}

export const ipc = {
  getSettings: () => invoke<UiSettings>("get_settings"),
  updateSettings: (u: UiSettingsUpdate) =>
    invoke<UiSettings>("update_settings", { update: u }),
  listAudioDevices: () => invoke<string[]>("list_audio_devices"),
  listHistory: () => invoke<HistoryItem[]>("list_history"),
  clearHistory: () => invoke<void>("clear_history"),
  showMain: () => invoke<void>("show_main_window"),
  hideMain: () => invoke<void>("hide_main_window"),
  openSettingsDir: () => invoke<void>("open_settings_dir"),
  quit: () => invoke<void>("quit_app"),
};
