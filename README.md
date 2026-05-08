# Whisper for Windows

Lightweight voice-to-text utility for Windows. Hold a hotkey to dictate;
Whisper transcribes through Groq's Whisper API, cleans the output with a
Groq LLM, then pastes the result at the cursor.

Tauri 2 + Svelte 5 + Rust. Bundle target ≈ 10-15 MB.

## Features

- **Push-to-talk or toggle hotkey** (default: hold Right Ctrl). Configurable
  to Left Ctrl, Right Alt, Left Alt, or F9.
- **Groq Whisper (whisper-large-v3)** for transcription.
- **Groq Llama-4 Scout** post-processing: cleans filler words, fixes grammar,
  translates non-English (incl. Hinglish) to English, preserves technical
  terms and names.
- **Clipboard-swap paste injection** — works in any app that accepts
  Ctrl+V (Electron, native, browsers, terminals). Restores your previous
  clipboard contents after pasting.
- **Foreground-window context** sent to the LLM so it can correct
  domain-specific terms (toggleable in Settings).
- **API key encrypted at rest** with Windows DPAPI (`CryptProtectData`),
  bound to your Windows account.
- **Run in tray** — main window closes to tray, autostart at login optional.
- **Recording overlay** — small floating indicator while recording /
  transcribing / pasting.

## Project layout

```
whisper-win/
├── src/                 # Svelte 5 frontend (Setup, Settings, History, Overlay)
├── src-tauri/
│   ├── src/
│   │   ├── audio.rs           # cpal capture → 16 kHz mono WAV
│   │   ├── transcription.rs   # Groq Whisper API client
│   │   ├── postprocess.rs     # Groq LLM client (system prompt in system_prompt.rs)
│   │   ├── system_prompt.rs   # default LLM cleanup prompt
│   │   ├── hotkey.rs          # rdev-based global keyboard hook (hold + toggle)
│   │   ├── injector.rs        # clipboard-swap + Ctrl+V via enigo
│   │   ├── context.rs         # Win32 foreground-window capture
│   │   ├── settings.rs        # JSON settings + DPAPI for API keys
│   │   ├── history.rs         # in-memory pipeline-run log
│   │   ├── state.rs           # central state machine, dictation pipeline
│   │   ├── commands.rs        # Tauri commands exposed to the frontend
│   │   ├── lib.rs / main.rs   # Tauri setup, tray, autostart, single-instance
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── icons/
└── package.json
```

## Prerequisites

- **Rust** 1.77+ (`rustup default stable`)
- **Node.js** 18+ and **npm** (or bun)
- On **Windows** for actual builds: Visual Studio C++ Build Tools + WebView2
  (preinstalled on Windows 11; auto-installed by Tauri's installer on 10).

## Development

```bash
# install JS deps
npm install

# run in dev mode (Vite + Tauri)
npm run tauri:dev
```

To produce a release MSI / NSIS installer:

```bash
npm run tauri:build
# outputs in src-tauri/target/release/bundle/{msi,nsis}
```

## First-run setup

1. Launch Whisper. The Setup screen asks for a Groq API key (free at
   <https://console.groq.com/keys>) and the desired hotkey + mode.
2. Save. The window closes to the tray.
3. Hold your hotkey, dictate, release. The cleaned text is pasted at the
   cursor in the active app.

## Settings file location

`%APPDATA%\Whisper\settings.json` (on Windows). API keys are stored as
DPAPI ciphertext in the same file.

## Where this came from

This is a Windows port of the macOS app at
`../Downloads/Whisper/` (Swift / SwiftUI / AVFoundation). The pipeline,
default prompts, and clipboard-swap technique are the same; the platform
APIs are different:

| macOS | Windows |
|---|---|
| `CGEventTap` | `rdev` low-level keyboard hook |
| AVAudioEngine + CoreAudio | `cpal` |
| `NSPasteboard` + `CGEvent` Cmd+V | `arboard` + `enigo` Ctrl+V |
| `AXUIElement` for window context | Win32 `GetForegroundWindow` + `GetModuleBaseNameW` |
| Keychain → JSON file | DPAPI-encrypted JSON |
| `MenuBarExtra` (SwiftUI) | Tauri tray |

## Notes / known limitations

- The default hotkey is **Right Ctrl** because Windows keyboards don't
  expose Fn as a software key (it's intercepted by firmware). Pick a
  modifier you don't otherwise use.
- The app needs microphone permission. Windows may prompt the first time
  you start a recording.
- `enigo` synthesizes a Ctrl+V via `SendInput`; some elevated-as-admin
  apps may not accept synthetic input from a non-elevated source.
- Selected-text capture from arbitrary apps (UI Automation) is not yet
  implemented — only the foreground window's title and process name are
  captured. UIA support can be added in `context.rs` when needed.

## Verifying the build

```bash
# Rust typecheck (host = macOS or Windows)
cd src-tauri && cargo check

# Cross-target check (requires mingw on macOS):
#   brew install mingw-w64
#   rustup target add x86_64-pc-windows-gnu
CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++ \
AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar \
  cargo check --target x86_64-pc-windows-gnu

# Frontend typecheck + build
npm run check
npm run build
```
