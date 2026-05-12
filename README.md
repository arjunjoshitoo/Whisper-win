# Whisper for Windows

Lightweight voice-to-text utility. Hold a hotkey to dictate — Whisper transcribes through Groq's Whisper API, cleans the output with a Groq LLM, then pastes the result at your cursor in any app.

Built with Tauri 2 + Svelte 5 + Rust. Final installer is ~10–15 MB.

## Installation

### 1. Prerequisites

Install these once:

- **Rust** (1.77+) — <https://www.rust-lang.org/tools/install>
- **Node.js** (18+) — <https://nodejs.org/>
- **Visual Studio C++ Build Tools** (Windows only) — <https://visualstudio.microsoft.com/visual-cpp-build-tools/>
- **WebView2** — preinstalled on Windows 11; Tauri auto-installs on Windows 10

### 2. Clone the repo

```bash
git clone https://github.com/arjunjoshitoo/Whisper-win.git
cd Whisper-win
```

### 3. Install dependencies

```bash
npm install
```

### 4. Run in development

```bash
npm run tauri:dev
```

### 5. Build a release installer

```bash
npm run tauri:build
```

The MSI / NSIS installers will be in `src-tauri/target/release/bundle/`.

## First-run setup

1. Launch Whisper.
2. Paste your Groq API key (free at <https://console.groq.com/keys>).
3. Pick a hotkey, save, and the window closes to the tray.
4. Hold the hotkey, dictate, release — the cleaned text is pasted at your cursor.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, the development loop, and pull-request expectations.

## Reporting issues

Bug reports and feature requests go in [GitHub Issues](https://github.com/arjunjoshitoo/Whisper-win/issues). When filing a bug, please include your Windows version, the steps to reproduce, and any relevant log output.

## License

License is to be determined. Until one is published, this code is offered for personal evaluation only — please do not redistribute.
