use keyring::v1::Entry;
use serde::{Deserialize, Serialize};

const KEYRING_SERVICE: &str = "automatron";
const KEYRING_USER: &str = "planner";
const SYSTEM_PROMPT: &str =
    "You are Automatron, a concise desktop automation assistant. Answer in plain text.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    OpenAi,
    Anthropic,
    OpenRouter,
    OpenAiCompatible,
}

impl Provider {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "openai" | "open_ai" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            "openrouter" | "open_router" => Some(Self::OpenRouter),
            "openai_compatible" | "openaicompatible" | "openai-compatible" => {
                Some(Self::OpenAiCompatible)
            }
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::OpenRouter => "openrouter",
            Self::OpenAiCompatible => "openai_compatible",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::OpenRouter => "OpenRouter",
            Self::OpenAiCompatible => "OpenAI-compatible",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-6.3-astra",
            Self::Anthropic => "claude-sonnet-5-5",
            Self::OpenRouter => "openrouter/auto",
            Self::OpenAiCompatible => "",
        }
    }

    pub fn endpoint(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1/chat/completions",
            Self::Anthropic => "https://api.anthropic.com/v1/messages",
            Self::OpenRouter => "https://openrouter.ai/api/v1/chat/completions",
            Self::OpenAiCompatible => "",
        }
    }

    pub fn needs_model(self) -> bool {
        matches!(self, Self::OpenAiCompatible)
    }

    pub fn needs_base_url(self) -> bool {
        matches!(self, Self::OpenAiCompatible)
    }

    pub fn needs_key(self) -> bool {
        !matches!(self, Self::OpenAiCompatible)
    }
}

#[derive(Clone)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(Self(trimmed.to_string()))
        }
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ApiKey(***)")
    }
}

#[derive(Clone, Debug)]
pub struct LlmSettings {
    pub provider: Provider,
    pub model: String,
    pub key: Option<ApiKey>,
    pub base_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LlmSettingsView {
    pub provider: String,
    pub provider_label: String,
    pub model: String,
    pub default_model: String,
    pub base_url: String,
    pub has_key: bool,
    pub configured: bool,
    pub persisted: bool,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    provider: Provider,
    model: String,
    key: String,
    #[serde(default)]
    base_url: String,
}

pub struct LlmState {
    provider: Provider,
    model: String,
    key: Option<ApiKey>,
    base_url: String,
    persisted: bool,
}

impl Default for LlmState {
    fn default() -> Self {
        let provider = Provider::OpenAi;
        Self {
            provider,
            model: provider.default_model().to_string(),
            key: None,
            base_url: String::new(),
            persisted: false,
        }
    }
}

impl LlmState {
    pub fn load() -> Self {
        match load_keyring() {
            Some(stored) => Self {
                model: normalize_model(&stored.model, stored.provider),
                provider: stored.provider,
                key: ApiKey::new(&stored.key),
                base_url: normalize_base_url(&stored.base_url),
                persisted: true,
            },
            None => Self::default(),
        }
    }

    pub fn view(&self) -> LlmSettingsView {
        let configured = self.is_configured();
        LlmSettingsView {
            provider: self.provider.id().to_string(),
            provider_label: self.provider.label().to_string(),
            model: normalize_model(&self.model, self.provider),
            default_model: self.provider.default_model().to_string(),
            base_url: self.base_url.clone(),
            has_key: self.key.is_some()
                || (self.provider == Provider::OpenAiCompatible && configured),
            configured,
            persisted: self.persisted,
        }
    }

    pub fn settings(&self) -> Option<LlmSettings> {
        if !self.is_configured() {
            return None;
        }
        Some(LlmSettings {
            provider: self.provider,
            model: normalize_model(&self.model, self.provider),
            key: self.key.clone(),
            base_url: self.base_url.clone(),
        })
    }

    pub fn save(
        &mut self,
        provider: Provider,
        model: &str,
        api_key: &str,
        base_url: &str,
    ) -> Result<LlmSettingsView, String> {
        let entered = ApiKey::new(api_key);
        let base_url = normalize_base_url(base_url);
        let model = normalize_model(model, provider);
        let key = if let Some(value) = entered {
            Some(value)
        } else if provider.needs_key() && self.provider == provider {
            self.key.clone()
        } else {
            None
        };
        if provider.needs_key() && key.is_none() {
            return Err("api key is empty".to_string());
        }
        if provider.needs_base_url() && base_url.is_empty() {
            return Err("base url is required for an OpenAI-compatible provider".to_string());
        }
        if provider.needs_model() && model.is_empty() {
            return Err("model is required for an OpenAI-compatible provider".to_string());
        }
        self.provider = provider;
        self.model = model.clone();
        self.key = key.clone();
        self.base_url = base_url.clone();
        let stored = Stored {
            provider,
            model,
            key: key
                .as_ref()
                .map(ApiKey::expose)
                .unwrap_or_default()
                .to_string(),
            base_url,
        };
        self.persisted = store_keyring(&stored).is_ok();
        Ok(self.view())
    }

    pub fn clear(&mut self) -> Result<LlmSettingsView, String> {
        clear_keyring()?;
        self.key = None;
        self.base_url.clear();
        self.persisted = false;
        Ok(self.view())
    }

    fn is_configured(&self) -> bool {
        let key_ok = !self.provider.needs_key() || self.key.is_some();
        let base_ok = !self.provider.needs_base_url() || !self.base_url.trim().is_empty();
        let model_ok =
            !self.provider.needs_model() || !normalize_model(&self.model, self.provider).is_empty();
        key_ok && base_ok && model_ok
    }
}

fn normalize_model(model: &str, provider: Provider) -> String {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        provider.default_model().to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_base_url(value: &str) -> String {
    value.trim().trim_end_matches('/').to_string()
}

fn chat_completions_url(base_url: &str) -> String {
    let base = normalize_base_url(base_url);
    let lower = base.to_ascii_lowercase();
    let marker = "/chat/completions";
    if let Some(index) = lower.rfind(marker) {
        let tail = &lower[index + marker.len()..];
        if tail.is_empty() || tail.starts_with('?') || tail.starts_with('#') {
            return base;
        }
    }
    format!("{base}/chat/completions")
}

fn endpoint_for(settings: &LlmSettings) -> String {
    match settings.provider {
        Provider::OpenAiCompatible => chat_completions_url(&settings.base_url),
        _ => settings.provider.endpoint().to_string(),
    }
}

struct ProviderRequest {
    headers: Vec<(&'static str, String)>,
    body: serde_json::Value,
}

fn build_request(settings: &LlmSettings, prompt: &str) -> ProviderRequest {
    match settings.provider {
        Provider::Anthropic => ProviderRequest {
            headers: vec![
                (
                    "x-api-key",
                    settings
                        .key
                        .as_ref()
                        .map(ApiKey::expose)
                        .unwrap_or_default()
                        .to_string(),
                ),
                ("anthropic-version", "2026-10-21".to_string()),
            ],
            body: serde_json::json!({
                "model": settings.model.as_str(),
                "max_tokens": 1024,
                "system": SYSTEM_PROMPT,
                "messages": [{ "role": "user", "content": prompt }],
            }),
        },
        Provider::OpenAi | Provider::OpenRouter | Provider::OpenAiCompatible => {
            let mut headers = Vec::new();
            if let Some(key) = &settings.key {
                headers.push(("authorization", format!("Bearer {}", key.expose())));
            }
            ProviderRequest {
                headers,
                body: serde_json::json!({
                    "model": settings.model.as_str(),
                    "messages": [
                        { "role": "system", "content": SYSTEM_PROMPT },
                        { "role": "user", "content": prompt },
                    ],
                }),
            }
        }
    }
}

fn provider_error(value: &serde_json::Value) -> Option<String> {
    value
        .pointer("/error/message")
        .and_then(|message| message.as_str())
        .map(str::to_string)
        .or_else(|| {
            value
                .pointer("/error")
                .and_then(|error| error.as_str())
                .map(str::to_string)
        })
}

pub fn parse_reply(provider: Provider, value: &serde_json::Value) -> Result<String, String> {
    if let Some(message) = provider_error(value) {
        return Err(message);
    }
    let text = match provider {
        Provider::Anthropic => value
            .get("content")
            .and_then(|content| content.as_array())
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|block| block.get("text").and_then(|text| text.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default(),
        Provider::OpenAi | Provider::OpenRouter | Provider::OpenAiCompatible => value
            .pointer("/choices/0/message/content")
            .and_then(|content| content.as_str())
            .unwrap_or_default()
            .to_string(),
    };
    if text.trim().is_empty() {
        Err("provider returned an empty reply".to_string())
    } else {
        Ok(text.trim().to_string())
    }
}

fn redact(message: String, key: Option<&str>) -> String {
    match key {
        Some(value) if !value.is_empty() => message.replace(value, "***"),
        _ => message,
    }
}

pub async fn complete(settings: &LlmSettings, prompt: &str) -> Result<String, String> {
    let request = build_request(settings, prompt);
    let key = settings.key.as_ref().map(ApiKey::expose);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|error| format!("could not build the http client: {error}"))?;
    let mut builder = client.post(endpoint_for(settings));
    for (name, value) in request.headers {
        builder = builder.header(name, value);
    }
    let response = builder
        .json(&request.body)
        .send()
        .await
        .map_err(|error| redact(format!("request failed: {error}"), key))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| redact(format!("response failed: {error}"), key))?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| format!("provider returned HTTP {status} with a non-JSON body"))?;
    if !status.is_success() {
        let message =
            provider_error(&value).unwrap_or_else(|| format!("provider returned HTTP {status}"));
        return Err(redact(message, key));
    }
    parse_reply(settings.provider, &value).map_err(|message| redact(message, key))
}

fn secret_entry(service: &str, user: &str) -> Result<Entry, String> {
    Entry::new(service, user).map_err(|error| format!("the system keyring is unavailable: {error}"))
}

fn load_from(service: &str, user: &str) -> Option<Stored> {
    let raw = secret_entry(service, user).ok()?.get_password().ok()?;
    serde_json::from_str(&raw).ok()
}

fn store_to(service: &str, user: &str, stored: &Stored) -> Result<(), String> {
    let payload = serde_json::to_string(stored).map_err(|error| error.to_string())?;
    secret_entry(service, user)?
        .set_password(&payload)
        .map_err(|error| format!("the system keyring refused the key: {error}"))
}

fn clear_from(service: &str, user: &str) -> Result<(), String> {
    match secret_entry(service, user)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::v1::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("the system keyring refused the clear: {error}")),
    }
}

fn load_keyring() -> Option<Stored> {
    load_from(KEYRING_SERVICE, KEYRING_USER)
}

fn store_keyring(stored: &Stored) -> Result<(), String> {
    store_to(KEYRING_SERVICE, KEYRING_USER, stored)
}

fn clear_keyring() -> Result<(), String> {
    clear_from(KEYRING_SERVICE, KEYRING_USER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;

    fn settings(provider: Provider, key: &str) -> LlmSettings {
        LlmSettings {
            provider,
            model: provider.default_model().to_string(),
            key: ApiKey::new(key),
            base_url: String::new(),
        }
    }

    fn read_request(stream: &mut TcpStream) -> String {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 1024];
        let header_end = loop {
            let read = stream.read(&mut chunk).expect("read");
            assert!(read > 0, "request ended early");
            buffer.extend_from_slice(&chunk[..read]);
            if let Some(index) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
                break index + 4;
            }
        };
        let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
        let length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        while buffer.len() < header_end + length {
            let read = stream.read(&mut chunk).expect("read body");
            assert!(read > 0, "request body ended early");
            buffer.extend_from_slice(&chunk[..read]);
        }
        String::from_utf8_lossy(&buffer[..header_end + length]).to_string()
    }

    fn spawn_provider(
        status: &'static str,
        body: &'static str,
    ) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("address");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            sender
                .send(read_request(&mut stream))
                .expect("send request");
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(response.as_bytes())
                .expect("write response");
            stream.flush().expect("flush");
        });
        (format!("http://{address}/v1"), receiver)
    }

    fn request_body(request: &str) -> serde_json::Value {
        let (_, body) = request.split_once("\r\n\r\n").expect("body");
        serde_json::from_str(body).expect("json body")
    }

    #[test]
    fn test_ac4_openai_compatible_calls_a_local_endpoint_without_a_key() {
        let (base_url, requests) = spawn_provider(
            "200 OK",
            r#"{"choices":[{"message":{"role":"assistant","content":"local reply"}}]}"#,
        );
        let settings = LlmSettings {
            provider: Provider::OpenAiCompatible,
            model: "llama3".to_string(),
            key: None,
            base_url,
        };
        let reply = tauri::async_runtime::block_on(complete(&settings, "hello local"))
            .expect("provider reply");
        let request = requests.recv().expect("request");
        assert_eq!(reply, "local reply");
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
        assert!(!request.to_ascii_lowercase().contains("authorization:"));
        let body = request_body(&request);
        assert_eq!(body["model"], "llama3");
        assert_eq!(body["messages"][1]["content"], "hello local");
    }

    #[test]
    fn test_ac4_openai_compatible_sends_the_key_on_the_wire() {
        let (base_url, requests) = spawn_provider(
            "200 OK",
            r#"{"choices":[{"message":{"role":"assistant","content":"authenticated reply"}}]}"#,
        );
        let settings = LlmSettings {
            provider: Provider::OpenAiCompatible,
            model: "hosted-model".to_string(),
            key: ApiKey::new("sk-hosted-secret"),
            base_url,
        };
        let reply = tauri::async_runtime::block_on(complete(&settings, "hello hosted"))
            .expect("provider reply");
        let request = requests.recv().expect("request");
        assert_eq!(reply, "authenticated reply");
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer sk-hosted-secret"));
    }

    #[test]
    fn test_ac4_provider_http_error_is_redacted() {
        let (base_url, requests) = spawn_provider(
            "401 Unauthorized",
            r#"{"error":{"message":"rejected key sk-live-secret"}}"#,
        );
        let settings = LlmSettings {
            provider: Provider::OpenAiCompatible,
            model: "hosted-model".to_string(),
            key: ApiKey::new("sk-live-secret"),
            base_url,
        };
        let error = tauri::async_runtime::block_on(complete(&settings, "hello"))
            .expect_err("provider error");
        let request = requests.recv().expect("request");
        assert_eq!(error, "rejected key ***");
        assert!(request.contains("/v1/chat/completions"));
    }

    #[test]
    fn test_ac1_provider_parses_openai_compatible() {
        assert_eq!(Provider::parse("openai"), Some(Provider::OpenAi));
        assert_eq!(Provider::parse("OpenAI"), Some(Provider::OpenAi));
        assert_eq!(Provider::parse("anthropic"), Some(Provider::Anthropic));
        assert_eq!(Provider::parse("openrouter"), Some(Provider::OpenRouter));
        assert_eq!(Provider::parse("OpenRouter"), Some(Provider::OpenRouter));
        assert_eq!(
            Provider::parse("openai_compatible"),
            Some(Provider::OpenAiCompatible)
        );
        assert_eq!(
            Provider::parse("openai-compatible"),
            Some(Provider::OpenAiCompatible)
        );
        assert_eq!(Provider::OpenAiCompatible.label(), "OpenAI-compatible");
        assert_eq!(Provider::parse("ollama"), None);
    }

    #[test]
    fn test_each_provider_has_a_default_model() {
        for provider in [Provider::OpenAi, Provider::Anthropic, Provider::OpenRouter] {
            assert!(!provider.default_model().is_empty());
        }
        assert_eq!(Provider::OpenAi.default_model(), "gpt-6.3-astra");
        assert_eq!(Provider::OpenRouter.default_model(), "openrouter/auto");
        assert_eq!(Provider::OpenAiCompatible.default_model(), "");
    }

    #[test]
    fn test_blank_model_falls_back_to_the_provider_default() {
        assert_eq!(
            normalize_model("", Provider::Anthropic),
            "claude-sonnet-5-5"
        );
        assert_eq!(normalize_model("   ", Provider::OpenAi), "gpt-6.3-astra");
        assert_eq!(
            normalize_model(" custom-model ", Provider::OpenAi),
            "custom-model"
        );
    }

    #[test]
    fn test_empty_key_is_rejected_before_storage() {
        let mut state = LlmState::default();
        let error = state
            .save(Provider::OpenAi, "", "   ", "")
            .expect_err("empty key");
        assert_eq!(error, "api key is empty");
        assert!(!state.view().has_key);
        assert!(!state.view().configured);
    }

    #[test]
    fn test_ac2_openai_compatible_requires_base_url_and_model() {
        let mut state = LlmState::default();
        let missing_url = state
            .save(Provider::OpenAiCompatible, "llama3", "", "")
            .expect_err("missing base url");
        assert_eq!(
            missing_url,
            "base url is required for an OpenAI-compatible provider"
        );
        let missing_model = state
            .save(
                Provider::OpenAiCompatible,
                "",
                "",
                "http://localhost:11434/v1",
            )
            .expect_err("missing model");
        assert_eq!(
            missing_model,
            "model is required for an OpenAI-compatible provider"
        );
        assert!(!state.view().configured);
    }

    #[test]
    fn test_ac2_openai_compatible_allows_empty_key() {
        let mut state = LlmState::default();
        let view = state
            .save(
                Provider::OpenAiCompatible,
                "llama3",
                "",
                "http://localhost:11434/v1/",
            )
            .expect("save");
        assert!(view.configured);
        assert!(view.has_key);
        assert_eq!(view.base_url, "http://localhost:11434/v1");
        assert_eq!(view.model, "llama3");
    }

    #[test]
    fn test_ac2_existing_key_can_update_model_without_reentry() {
        let mut state = LlmState::default();
        state
            .save(Provider::OpenAi, "gpt-6.3-astra", "sk-openai", "")
            .expect("save");
        let view = state
            .save(Provider::OpenAi, "gpt-4.1-mini", "", "")
            .expect("update");
        assert_eq!(view.model, "gpt-4.1-mini");
        assert!(view.has_key);
        assert_eq!(
            state
                .settings()
                .expect("settings")
                .key
                .as_ref()
                .map(ApiKey::expose),
            Some("sk-openai")
        );
    }

    #[test]
    fn test_ac4_openai_compatible_base_url_is_case_insensitive() {
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1/Chat/Completions/"),
            "http://localhost:11434/v1/Chat/Completions"
        );
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1/chat/completions?api-version=1"),
            "http://localhost:11434/v1/chat/completions?api-version=1"
        );
    }

    #[test]
    fn test_openai_request_uses_the_chat_completions_shape() {
        let request = build_request(&settings(Provider::OpenAi, "sk-openai"), "hello");
        assert_eq!(request.headers.len(), 1);
        assert_eq!(request.headers[0].0, "authorization");
        assert_eq!(request.headers[0].1, "Bearer sk-openai");
        assert_eq!(request.body["model"], "gpt-6.3-astra");
        assert_eq!(request.body["messages"][0]["role"], "system");
        assert_eq!(request.body["messages"][1]["role"], "user");
        assert_eq!(request.body["messages"][1]["content"], "hello");
    }

    #[test]
    fn test_openrouter_uses_the_openai_shape() {
        let request = build_request(&settings(Provider::OpenRouter, "sk-or"), "hello");
        assert_eq!(request.body["model"], "openrouter/auto");
        assert_eq!(request.headers[0].1, "Bearer sk-or");
        assert_eq!(
            Provider::OpenRouter.endpoint(),
            "https://openrouter.ai/api/v1/chat/completions"
        );
    }

    #[test]
    fn test_ac4_openai_compatible_builds_chat_completions_url() {
        let request = build_request(
            &LlmSettings {
                provider: Provider::OpenAiCompatible,
                model: "llama3".to_string(),
                key: None,
                base_url: "http://localhost:11434/v1".to_string(),
            },
            "hello",
        );
        assert!(request.headers.is_empty());
        assert_eq!(request.body["model"], "llama3");
        assert_eq!(
            endpoint_for(&LlmSettings {
                provider: Provider::OpenAiCompatible,
                model: "llama3".to_string(),
                key: None,
                base_url: "http://localhost:11434/v1".to_string(),
            }),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("http://localhost:11434/v1/chat/completions/"),
            "http://localhost:11434/v1/chat/completions"
        );
    }

    #[test]
    fn test_ac4_openai_compatible_sends_auth_only_when_key_present() {
        let request = build_request(
            &LlmSettings {
                provider: Provider::OpenAiCompatible,
                model: "groq-model".to_string(),
                key: ApiKey::new("sk-groq"),
                base_url: "https://api.groq.com/openai/v1".to_string(),
            },
            "hello",
        );
        assert_eq!(request.headers.len(), 1);
        assert_eq!(request.headers[0].1, "Bearer sk-groq");
    }

    #[test]
    fn test_anthropic_request_uses_the_messages_api_shape() {
        let request = build_request(&settings(Provider::Anthropic, "sk-ant"), "hello");
        assert_eq!(request.headers[0].0, "x-api-key");
        assert_eq!(request.headers[0].1, "sk-ant");
        assert_eq!(request.headers[1].0, "anthropic-version");
        assert_eq!(request.body["model"], "claude-sonnet-5-5");
        assert!(request.body["system"].is_string());
        assert_eq!(request.body["messages"].as_array().map(Vec::len), Some(1));
        assert_eq!(request.body["messages"][0]["content"], "hello");
    }

    #[test]
    fn test_openai_reply_is_read_from_the_first_choice() {
        let reply =
            json!({ "choices": [{ "message": { "role": "assistant", "content": "hi there" } }] });
        assert_eq!(
            parse_reply(Provider::OpenAi, &reply).expect("reply"),
            "hi there"
        );
    }

    #[test]
    fn test_anthropic_reply_joins_text_blocks() {
        let reply = json!({ "content": [
            { "type": "text", "text": "hello " },
            { "type": "tool_use", "id": "tool-1" },
            { "type": "text", "text": "world" }
        ] });
        assert_eq!(
            parse_reply(Provider::Anthropic, &reply).expect("reply"),
            "hello world"
        );
    }

    #[test]
    fn test_provider_error_is_a_typed_failure() {
        let reply = json!({ "error": { "message": "invalid api key" } });
        assert_eq!(
            parse_reply(Provider::OpenAi, &reply).expect_err("error"),
            "invalid api key"
        );
    }

    #[test]
    fn test_empty_reply_is_an_error() {
        let reply = json!({ "choices": [{ "message": { "content": "  " } }] });
        assert_eq!(
            parse_reply(Provider::OpenAi, &reply).expect_err("empty"),
            "provider returned an empty reply"
        );
    }

    #[test]
    fn test_key_is_masked_in_debug_and_errors() {
        let settings = settings(Provider::OpenAi, "sk-very-secret");
        let debug = format!("{settings:?}");
        assert!(!debug.contains("sk-very-secret"));
        assert!(debug.contains("***"));
        assert_eq!(
            redact(
                "failed with sk-very-secret".to_string(),
                Some("sk-very-secret")
            ),
            "failed with ***"
        );
        assert_eq!(redact("plain".to_string(), None), "plain");
    }

    #[test]
    fn test_ac3_settings_view_never_serializes_the_key() {
        let state = LlmState {
            provider: Provider::OpenAiCompatible,
            model: "llama3".to_string(),
            key: ApiKey::new("sk-very-secret"),
            base_url: "http://localhost:11434/v1".to_string(),
            persisted: false,
        };
        let value = serde_json::to_value(state.view()).expect("view json");
        assert_eq!(value["has_key"], true);
        assert_eq!(value["configured"], true);
        assert_eq!(value["base_url"], "http://localhost:11434/v1");
        assert!(!value.to_string().contains("sk-very-secret"));
    }

    #[test]
    fn test_ac3_stored_settings_round_trip() {
        let stored = Stored {
            provider: Provider::OpenAiCompatible,
            model: "llama3".to_string(),
            key: String::new(),
            base_url: "http://localhost:11434/v1".to_string(),
        };
        let encoded = serde_json::to_string(&stored).expect("encode");
        let decoded: Stored = serde_json::from_str(&encoded).expect("decode");
        assert_eq!(decoded.provider, Provider::OpenAiCompatible);
        assert_eq!(decoded.model, "llama3");
        assert_eq!(decoded.key, "");
        assert_eq!(decoded.base_url, "http://localhost:11434/v1");

        let old = json!({"provider":"anthropic","model":"claude-sonnet-5-5","key":"sk-ant"});
        let decoded_old: Stored = serde_json::from_value(old).expect("old decode");
        assert_eq!(decoded_old.base_url, "");
    }

    #[test]
    fn test_ac4_openai_compatible_reply_uses_openai_shape() {
        let reply = json!({"choices":[{"message":{"role":"assistant","content":"hello"}}]});
        assert_eq!(
            parse_reply(Provider::OpenAiCompatible, &reply).expect("reply"),
            "hello"
        );
    }

    #[test]
    #[ignore = "requires a running Secret Service session"]
    fn test_keyring_round_trip() {
        let service = "automatron-test";
        let user = "llm-settings-round-trip";
        let stored = Stored {
            provider: Provider::OpenAiCompatible,
            model: "llama3".to_string(),
            key: String::new(),
            base_url: "http://localhost:11434/v1".to_string(),
        };
        store_to(service, user, &stored).expect("store");
        let loaded = load_from(service, user).expect("load");
        assert_eq!(loaded.provider, Provider::OpenAiCompatible);
        assert_eq!(loaded.model, "llama3");
        assert_eq!(loaded.key, "");
        assert_eq!(loaded.base_url, "http://localhost:11434/v1");
        clear_from(service, user).expect("clear");
        assert!(load_from(service, user).is_none());
    }
}
