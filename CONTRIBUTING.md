# Contributing to Whisper

Thanks for your interest in improving Whisper. This document covers how to get a dev environment running, what we expect in pull requests, and where to ask questions.

## Development setup

Follow the prerequisites and clone/install steps in the [README](README.md). The short version:

```bash
git clone https://github.com/arjunjoshitoo/Whisper-win.git
cd Whisper-win
npm install
npm run tauri:dev
```

`npm run tauri:dev` boots Vite for the Svelte frontend and runs the Rust shell with hot reload.

## Project layout

```
src/             Svelte 5 frontend (settings UI, overlay)
src-tauri/src/   Rust backend: audio capture, hotkey listener,
                 Groq transcription, post-processing, clipboard injector
src-tauri/icons/ Tray + installer icons
```

The pipeline lives in [src-tauri/src/lib.rs](src-tauri/src/lib.rs) and the modules it pulls in (`audio`, `hotkey`, `transcription`, `postprocess`, `injector`).

## Branching and commits

- Branch off `master` for changes.
- Keep commits focused; one logical change per commit.
- Commit subjects use [Conventional Commits](https://www.conventionalcommits.org/) where it makes sense — e.g. `feat: ...`, `fix(macos): ...`, `docs: ...`. Recent history is a good reference.

## Before opening a pull request

Run these locally and make sure they pass:

```bash
npm run check              # Svelte + TypeScript type-check
cargo check --manifest-path src-tauri/Cargo.toml
```

If your change touches the dictation pipeline (audio capture, hotkey handling, transcription, paste injection), please describe how you tested it end-to-end — e.g. "held Right Ctrl, dictated a short sentence, confirmed pasted output in Notepad and VS Code".

## Pull request expectations

- Describe **what** changed and **why**, not just the diff.
- Link any related issue.
- Keep PRs reasonably small. If you're considering a large refactor, open an issue first to align on the approach.
- Don't commit `dist/`, `src-tauri/target/`, or any API keys / `.env` files.

## Reporting bugs and proposing features

Use [GitHub Issues](https://github.com/arjunjoshitoo/Whisper-win/issues). For bugs, include:

- Windows version
- Steps to reproduce
- What you expected vs. what happened
- Any relevant terminal output (run with `RUST_LOG=whisper_win_lib=debug` for more detail)

For features, describe the use case before the proposed implementation — it makes the discussion much easier.

## Code of conduct

Be respectful and constructive. Disagreement is fine; personal attacks, harassment, or discriminatory language are not.
