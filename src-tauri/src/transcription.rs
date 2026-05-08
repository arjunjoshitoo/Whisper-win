//! Groq Whisper transcription client.
//!
//! POSTs a multipart/form-data request to Groq's OpenAI-compatible
//! `audio/transcriptions` endpoint. Returns the raw text. We use whisper-large-v3
//! to match the macOS app's behavior.

use anyhow::{anyhow, Context, Result};
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://api.groq.com/openai/v1";
const MODEL: &str = "whisper-large-v3";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(45);

pub struct TranscriptionService {
    client: Client,
    api_key: String,
    base_url: String,
}

impl TranscriptionService {
    pub fn new(api_key: String) -> Result<Self> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent("Whisper-win/0.1")
            .build()
            .context("building reqwest client")?;
        Ok(Self {
            client,
            api_key,
            base_url: DEFAULT_BASE_URL.to_string(),
        })
    }

    pub async fn transcribe_wav(&self, wav_bytes: Vec<u8>) -> Result<String> {
        if self.api_key.is_empty() {
            return Err(anyhow!("Groq API key is not set"));
        }
        let url = format!("{}/audio/transcriptions", self.base_url);

        let part = Part::bytes(wav_bytes)
            .file_name("recording.wav")
            .mime_str("audio/wav")
            .context("setting wav mime")?;

        let form = Form::new()
            .part("file", part)
            .text("model", MODEL)
            .text("response_format", "json")
            .text("temperature", "0");

        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .await
            .context("sending transcription request")?;

        let status = resp.status();
        let body = resp.text().await.context("reading transcription response")?;
        if !status.is_success() {
            return Err(anyhow!(
                "transcription request failed: {} — {}",
                status,
                truncate(&body, 500)
            ));
        }

        let parsed: TranscriptionResponse = serde_json::from_str(&body)
            .with_context(|| format!("parsing transcription response: {}", truncate(&body, 200)))?;
        Ok(parsed.text.trim().to_string())
    }
}

#[derive(serde::Deserialize)]
struct TranscriptionResponse {
    text: String,
}

fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        format!("{}…", &s[..n])
    }
}
