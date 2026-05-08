//! Groq LLM post-processing client. Takes the raw Whisper transcript plus
//! optional context (foreground app, window title, custom vocabulary) and
//! restructures it into a polished prompt using the same system prompt as
//! the macOS app.

use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::system_prompt::DEFAULT_SYSTEM_PROMPT;

const DEFAULT_BASE_URL: &str = "https://api.groq.com/openai/v1";
const MODEL: &str = "meta-llama/llama-4-scout-17b-16e-instruct";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

pub struct PostProcessor {
    client: Client,
    api_key: String,
    base_url: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PromptContext {
    pub app_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone)]
pub struct PostProcessResult {
    pub restructured: String,
}

impl PostProcessor {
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

    pub async fn process(
        &self,
        transcript: &str,
        context: &PromptContext,
        custom_vocabulary: &str,
        custom_system_prompt: &str,
    ) -> Result<PostProcessResult> {
        if self.api_key.is_empty() {
            return Err(anyhow!("Groq API key is not set"));
        }
        let trimmed = transcript.trim();
        if trimmed.is_empty() {
            return Ok(PostProcessResult { restructured: String::new() });
        }

        let system_prompt = if custom_system_prompt.trim().is_empty() {
            DEFAULT_SYSTEM_PROMPT.to_string()
        } else {
            custom_system_prompt.to_string()
        };

        let user_prompt = build_user_prompt(trimmed, context, custom_vocabulary);

        let body = ChatRequest {
            model: MODEL,
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: &system_prompt,
                },
                ChatMessage {
                    role: "user",
                    content: &user_prompt,
                },
            ],
            temperature: 0.2,
            max_tokens: 2048,
        };

        let url = format!("{}/chat/completions", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .context("sending chat request")?;
        let status = resp.status();
        let text = resp.text().await.context("reading chat response")?;
        if !status.is_success() {
            return Err(anyhow!("post-process failed {}: {}", status, truncate(&text, 500)));
        }

        let parsed: ChatResponse = serde_json::from_str(&text)
            .with_context(|| format!("parsing chat response: {}", truncate(&text, 200)))?;
        let content = parsed
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        let mut cleaned = content.trim().to_string();
        // Strip surrounding quotes if the model added them.
        if cleaned.starts_with('"') && cleaned.ends_with('"') && cleaned.len() >= 2 {
            cleaned = cleaned[1..cleaned.len() - 1].to_string();
        }
        // The system prompt instructs the model to return literal "EMPTY" for
        // no-content. Convert to empty string so the injector skips paste.
        if cleaned.trim() == "EMPTY" {
            cleaned.clear();
        }

        Ok(PostProcessResult { restructured: cleaned })
    }
}

fn build_user_prompt(transcript: &str, ctx: &PromptContext, vocab: &str) -> String {
    let mut s = String::new();

    // Optional CONTEXT block.
    let mut ctx_lines: Vec<String> = Vec::new();
    if !ctx.app_name.trim().is_empty() {
        ctx_lines.push(format!("Foreground app: {}", ctx.app_name.trim()));
    }
    if !ctx.window_title.trim().is_empty() {
        ctx_lines.push(format!("Window title: {}", ctx.window_title.trim()));
    }
    if !ctx_lines.is_empty() {
        s.push_str("CONTEXT:\n");
        for l in &ctx_lines {
            s.push_str(l);
            s.push('\n');
        }
        s.push('\n');
    }

    let vocab_terms: Vec<&str> = vocab
        .split(|c: char| c == ',' || c == '\n')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    if !vocab_terms.is_empty() {
        s.push_str("CUSTOM_VOCABULARY: ");
        s.push_str(&vocab_terms.join(", "));
        s.push_str("\n\n");
    }

    s.push_str("RAW_TRANSCRIPTION:\n");
    s.push_str(transcript);
    s
}

fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        format!("{}…", &s[..n])
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    temperature: f32,
    max_tokens: u32,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize)]
struct ChoiceMessage {
    content: String,
}
