//! Persistent app settings stored as JSON in the user's app-data dir.
//!
//! API keys are stored on disk in a per-user encrypted form: on Windows we
//! wrap them with DPAPI (CryptProtectData / CryptUnprotectData) so the
//! ciphertext is bound to the current Windows user account. On other OSes
//! (only relevant when developing on macOS/Linux) we fall back to plaintext.

use anyhow::{Context, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

const APP_DIR_NAME: &str = "Whisper";
const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Groq API key, encrypted-at-rest on Windows via DPAPI. Stored as
    /// base64 ciphertext when the `groq_api_key_encrypted` flag is true.
    pub groq_api_key: String,

    /// Whether `groq_api_key` is DPAPI ciphertext (true) or plaintext (false).
    #[serde(default)]
    pub groq_api_key_encrypted: bool,

    /// Hotkey configuration.
    pub hotkey: HotkeyConfig,

    /// Optional input device name. Empty = system default.
    #[serde(default)]
    pub audio_device: String,

    /// Custom vocabulary, comma-separated.
    #[serde(default)]
    pub custom_vocabulary: String,

    /// Optional override for the LLM system prompt. Empty = use default.
    #[serde(default)]
    pub custom_system_prompt: String,

    /// Whether to capture foreground-window context (title, app name).
    #[serde(default = "default_true")]
    pub capture_window_context: bool,

    /// Whether the user has completed first-run setup.
    #[serde(default)]
    pub onboarded: bool,

    /// Launch at login.
    #[serde(default)]
    pub autostart: bool,

    /// Restore the user's clipboard after the paste-swap. Default on.
    #[serde(default = "default_true")]
    pub restore_clipboard: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    /// One of: "right_ctrl", "left_ctrl", "right_alt", "left_alt", "f9".
    pub key: String,
    /// "hold" or "toggle".
    pub mode: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            groq_api_key: String::new(),
            groq_api_key_encrypted: false,
            hotkey: HotkeyConfig {
                key: "right_ctrl".to_string(),
                mode: "hold".to_string(),
            },
            audio_device: String::new(),
            custom_vocabulary: String::new(),
            custom_system_prompt: String::new(),
            capture_window_context: true,
            onboarded: false,
            autostart: false,
            restore_clipboard: true,
        }
    }
}

pub fn settings_dir() -> Result<PathBuf> {
    let base = dirs::data_dir().context("could not resolve user data dir")?;
    let dir = base.join(APP_DIR_NAME);
    std::fs::create_dir_all(&dir).context("creating settings dir")?;
    Ok(dir)
}

pub fn settings_path() -> Result<PathBuf> {
    Ok(settings_dir()?.join(SETTINGS_FILE))
}

pub fn load() -> Settings {
    match try_load() {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "failed to load settings, using defaults");
            Settings::default()
        }
    }
}

fn try_load() -> Result<Settings> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(Settings::default());
    }
    let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let settings: Settings = serde_json::from_slice(&bytes).context("parsing settings.json")?;
    Ok(settings)
}

pub fn save(settings: &Settings) -> Result<()> {
    let path = settings_path()?;
    let json = serde_json::to_vec_pretty(settings)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &json).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).context("atomically replacing settings.json")?;
    Ok(())
}

/// Returns the API key in plaintext, decrypting if it was stored encrypted.
pub fn decrypt_api_key(settings: &Settings) -> Result<String> {
    if settings.groq_api_key.is_empty() {
        return Ok(String::new());
    }
    if !settings.groq_api_key_encrypted {
        return Ok(settings.groq_api_key.clone());
    }
    crypto::decrypt(&settings.groq_api_key)
}

/// Mutates `settings` so that `groq_api_key` holds DPAPI ciphertext.
pub fn encrypt_api_key_in_place(settings: &mut Settings, plaintext: &str) -> Result<()> {
    if plaintext.is_empty() {
        settings.groq_api_key = String::new();
        settings.groq_api_key_encrypted = false;
        return Ok(());
    }
    match crypto::encrypt(plaintext) {
        Ok(blob) => {
            settings.groq_api_key = blob;
            settings.groq_api_key_encrypted = true;
        }
        Err(e) => {
            // Fall back to plaintext if DPAPI is unavailable (e.g. dev on macOS)
            tracing::warn!(error = %e, "DPAPI encryption failed, storing plaintext");
            settings.groq_api_key = plaintext.to_string();
            settings.groq_api_key_encrypted = false;
        }
    }
    Ok(())
}

#[derive(Clone)]
pub struct SettingsHandle(Arc<RwLock<Settings>>);

impl SettingsHandle {
    pub fn new(initial: Settings) -> Self {
        Self(Arc::new(RwLock::new(initial)))
    }
    pub fn read(&self) -> Settings {
        self.0.read().clone()
    }
    pub fn write<F: FnOnce(&mut Settings)>(&self, f: F) -> Result<()> {
        let mut guard = self.0.write();
        f(&mut guard);
        save(&guard)
    }
}

// --- Crypto ----------------------------------------------------------------

#[cfg(windows)]
mod crypto {
    use anyhow::{anyhow, Result};
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };

    fn b64_encode(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
        let chunks = bytes.chunks_exact(3);
        let rem = chunks.remainder().to_vec();
        for c in chunks {
            let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
            out.push(TABLE[(n & 0x3f) as usize] as char);
        }
        match rem.len() {
            1 => {
                let n = (rem[0] as u32) << 16;
                out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
                out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
                out.push('=');
                out.push('=');
            }
            2 => {
                let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
                out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
                out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
                out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
                out.push('=');
            }
            _ => {}
        }
        out
    }

    fn b64_decode(s: &str) -> Result<Vec<u8>> {
        let mut buf: Vec<u8> = Vec::with_capacity(s.len() * 3 / 4);
        let mut acc: u32 = 0;
        let mut bits: u32 = 0;
        for c in s.bytes() {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' | b'\n' | b'\r' | b' ' => continue,
                _ => return Err(anyhow!("invalid base64")),
            };
            acc = (acc << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                buf.push(((acc >> bits) & 0xff) as u8);
            }
        }
        Ok(buf)
    }

    pub fn encrypt(plaintext: &str) -> Result<String> {
        unsafe {
            let mut input = plaintext.as_bytes().to_vec();
            let in_blob = CRYPT_INTEGER_BLOB {
                cbData: input.len() as u32,
                pbData: input.as_mut_ptr(),
            };
            let mut out_blob = CRYPT_INTEGER_BLOB::default();
            let res = CryptProtectData(
                &in_blob,
                None,
                None,
                None,
                None,
                0,
                &mut out_blob,
            );
            res.map_err(|e| anyhow!("CryptProtectData failed: {e:?}"))?;
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let encoded = b64_encode(slice);
            let _ = LocalFree(windows::Win32::Foundation::HLOCAL(out_blob.pbData as _));
            Ok(encoded)
        }
    }

    pub fn decrypt(ciphertext_b64: &str) -> Result<String> {
        let mut ct = b64_decode(ciphertext_b64)?;
        unsafe {
            let in_blob = CRYPT_INTEGER_BLOB {
                cbData: ct.len() as u32,
                pbData: ct.as_mut_ptr(),
            };
            let mut out_blob = CRYPT_INTEGER_BLOB::default();
            let res = CryptUnprotectData(
                &in_blob,
                None,
                None,
                None,
                None,
                0,
                &mut out_blob,
            );
            res.map_err(|e| anyhow!("CryptUnprotectData failed: {e:?}"))?;
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let s = String::from_utf8(slice.to_vec())?;
            let _ = LocalFree(windows::Win32::Foundation::HLOCAL(out_blob.pbData as _));
            Ok(s)
        }
    }
}

#[cfg(not(windows))]
mod crypto {
    use anyhow::Result;
    pub fn encrypt(plaintext: &str) -> Result<String> {
        Ok(plaintext.to_string())
    }
    pub fn decrypt(ciphertext: &str) -> Result<String> {
        Ok(ciphertext.to_string())
    }
}
