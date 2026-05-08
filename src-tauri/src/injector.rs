//! Clipboard-swap text injection.
//!
//! 1. Snapshot the user's current clipboard text (best-effort).
//! 2. Write the new text into the clipboard.
//! 3. Simulate Ctrl+V to paste at the cursor position.
//! 4. After ~150 ms, restore the original clipboard text if requested.
//!
//! This mirrors the macOS app's strategy. It works "everywhere" — including
//! Electron apps — because it relies only on the standard system clipboard
//! and a synthetic key event, not on accessibility-API tree introspection.

use anyhow::{anyhow, Context, Result};
use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};
use std::time::Duration;

const PASTE_SETTLE_MS: u64 = 150;

pub struct Injector;

impl Injector {
    pub async fn paste_text(text: &str, restore_clipboard: bool) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }

        // Snapshot whatever is currently on the clipboard (text only).
        let previous = if restore_clipboard {
            arboard::Clipboard::new()
                .ok()
                .and_then(|mut c| c.get_text().ok())
        } else {
            None
        };

        // Write the new payload.
        {
            let mut clip = arboard::Clipboard::new().context("opening clipboard")?;
            clip.set_text(text.to_string())
                .context("writing payload to clipboard")?;
        }

        // Tiny pause so destination apps see the new clipboard.
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Simulate Ctrl+V on a blocking thread (enigo isn't async).
        tokio::task::spawn_blocking(send_paste_keystroke)
            .await
            .context("paste task panicked")??;

        // Settle, then restore clipboard if we had something.
        tokio::time::sleep(Duration::from_millis(PASTE_SETTLE_MS)).await;
        if let Some(prev) = previous {
            if let Ok(mut clip) = arboard::Clipboard::new() {
                let _ = clip.set_text(prev);
            }
        }
        Ok(())
    }
}

fn send_paste_keystroke() -> Result<()> {
    let mut enigo = Enigo::new(&EnigoSettings::default())
        .map_err(|e| anyhow!("init enigo: {e:?}"))?;

    // macOS uses Cmd+V; Windows / Linux use Ctrl+V.
    #[cfg(target_os = "macos")]
    let modifier = Key::Meta;
    #[cfg(not(target_os = "macos"))]
    let modifier = Key::Control;

    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| anyhow!("press modifier: {e:?}"))?;
    enigo
        .key(Key::Unicode('v'), Direction::Click)
        .map_err(|e| anyhow!("click v: {e:?}"))?;
    enigo
        .key(modifier, Direction::Release)
        .map_err(|e| anyhow!("release modifier: {e:?}"))?;
    Ok(())
}
