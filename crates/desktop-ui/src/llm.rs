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
}

impl Provider {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "openai" | "open_ai" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            "openrouter" | "open_router" => Some(Self::OpenRouter),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::OpenRouter => "openrouter",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::OpenRouter => "OpenRouter",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-6.3-astra",
            Self::Anthropic => "claude-sonnet-5-5",
            Self::OpenRouter => "openrouter/auto",
        }
    }

    pub fn endpoint(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1/chat/completions",
            Self::Anthropic => "https://api.anthropic.com/v1/messages",
            Self::OpenRouter => "https://openrouter.ai/api/v1/chat/completions",
        }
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
    pub key: ApiKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LlmSettingsView {
    pub provider: String,
    pub provider_label: String,
    pub model: String,
    pub default_model: String,
    pub has_key: bool,
    pub persisted: bool,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    provider: Provider,
    model: String,
    key: String,
}

pub struct LlmState {
    provider: Provider,
    model: String,
    key: Option<ApiKey>,
    persisted: bool,
}

impl Default for LlmState {
    fn default() -> Self {
        let provider = Provider::OpenAi;
        Self {
            provider,
            model: provider.default_model().to_string(),
            key: None,
            persisted: false,
        }
    }
}

impl LlmState {
    pub fn load() -> Self {
        match load_keyring() {
            Some((provider, model, key)) => Self {
                provider,
                model: normalize_model(&model, provider),
                key: Some(key),
                persisted: true,
            },
            None => Self::default(),
        }
    }

    pub fn view(&self) -> LlmSettingsView {
        LlmSettingsView {
            provider: self.provider.id().to_string(),
            provider_label: self.provider.label().to_string(),
            model: normalize_model(&self.model, self.provider),
            default_model: self.provider.default_model().to_string(),
            has_key: self.key.is_some(),
            persisted: self.persisted,
        }
    }

    pub fn settings(&self) -> Option<LlmSettings> {
        self.key.as_ref().map(|key| LlmSettings {
            provider: self.provider,
            model: normalize_model(&self.model, self.provider),
            key: key.clone(),
        })
    }

    pub fn save(
        &mut self,
        provider: Provider,
        model: &str,
        api_key: &str,
    ) -> Result<LlmSettingsView, String> {
        let key = ApiKey::new(api_key).ok_or_else(|| "api key is empty".to_string())?;
        let model = normalize_model(model, provider);
        self.provider = provider;
        self.model = model.clone();
        self.key = Some(key.clone());
        let stored = Stored {
            provider,
            model,
            key: key.expose().to_string(),
        };
        self.persisted = store_keyring(&stored).is_ok();
        Ok(self.view())
    }

    pub fn clear(&mut self) -> LlmSettingsView {
        self.key = None;
        self.persisted = false;
        let _ = clear_keyring();
        self.view()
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

struct ProviderRequest {
    headers: Vec<(&'static str, String)>,
    body: serde_json::Value,
}

fn build_request(settings: &LlmSettings, prompt: &str) -> ProviderRequest {
    match settings.provider {
        Provider::Anthropic => ProviderRequest {
            headers: vec![
                ("x-api-key", settings.key.expose().to_string()),
                ("anthropic-version", "2026-10-21".to_string()),
            ],
            body: serde_json::json!({
                "model": settings.model.as_str(),
                "max_tokens": 1024,
                "system": SYSTEM_PROMPT,
                "messages": [{ "role": "user", "content": prompt }],
            }),
        },
        Provider::OpenAi | Provider::OpenRouter => ProviderRequest {
            headers: vec![("authorization", format!("Bearer {}", settings.key.expose()))],
            body: serde_json::json!({
                "model": settings.model.as_str(),
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": prompt },
                ],
            }),
        },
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
        Provider::OpenAi | Provider::OpenRouter => value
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

fn redact(message: String, key: &str) -> String {
    if key.is_empty() {
        message
    } else {
        message.replace(key, "***")
    }
}

pub async fn complete(settings: &LlmSettings, prompt: &str) -> Result<String, String> {
    let request = build_request(settings, prompt);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|error| format!("could not build the http client: {error}"))?;
    let mut builder = client.post(settings.provider.endpoint());
    for (name, value) in request.headers {
        builder = builder.header(name, value);
    }
    let response = builder
        .json(&request.body)
        .send()
        .await
        .map_err(|error| redact(format!("request failed: {error}"), settings.key.expose()))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| redact(format!("response failed: {error}"), settings.key.expose()))?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|_| format!("provider returned HTTP {status} with a non-JSON body"))?;
    if !status.is_success() {
        let message =
            provider_error(&value).unwrap_or_else(|| format!("provider returned HTTP {status}"));
        return Err(redact(message, settings.key.expose()));
    }
    parse_reply(settings.provider, &value).map_err(|message| redact(message, settings.key.expose()))
}

fn secret_entry(service: &str, user: &str) -> Result<Entry, String> {
    Entry::new(service, user).map_err(|error| format!("the system keyring is unavailable: {error}"))
}

fn load_from(service: &str, user: &str) -> Option<(Provider, String, ApiKey)> {
    let raw = secret_entry(service, user).ok()?.get_password().ok()?;
    let stored: Stored = serde_json::from_str(&raw).ok()?;
    let key = ApiKey::new(stored.key)?;
    Some((stored.provider, stored.model, key))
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

fn load_keyring() -> Option<(Provider, String, ApiKey)> {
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

    fn settings(provider: Provider, key: &str) -> LlmSettings {
        LlmSettings {
            provider,
            model: provider.default_model().to_string(),
            key: ApiKey::new(key).expect("test key"),
        }
    }

    #[test]
    fn test_provider_parses_the_three_supported_ids() {
        assert_eq!(Provider::parse("openai"), Some(Provider::OpenAi));
        assert_eq!(Provider::parse("OpenAI"), Some(Provider::OpenAi));
        assert_eq!(Provider::parse("anthropic"), Some(Provider::Anthropic));
        assert_eq!(Provider::parse("openrouter"), Some(Provider::OpenRouter));
        assert_eq!(Provider::parse("OpenRouter"), Some(Provider::OpenRouter));
        assert_eq!(Provider::parse("ollama"), None);
    }

    #[test]
    fn test_each_provider_has_a_default_model() {
        for provider in [Provider::OpenAi, Provider::Anthropic, Provider::OpenRouter] {
            assert!(!provider.default_model().is_empty());
        }
        assert_eq!(Provider::OpenAi.default_model(), "gpt-6.3-astra");
        assert_eq!(Provider::OpenRouter.default_model(), "openrouter/auto");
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
            .save(Provider::OpenAi, "", "   ")
            .expect_err("empty key");
        assert_eq!(error, "api key is empty");
        assert!(!state.view().has_key);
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
            redact("failed with sk-very-secret".to_string(), "sk-very-secret"),
            "failed with ***"
        );
    }

    #[test]
    fn test_settings_view_never_serializes_the_key() {
        let state = LlmState {
            provider: Provider::OpenAi,
            model: "gpt-6.3-astra".to_string(),
            key: ApiKey::new("sk-very-secret"),
            persisted: false,
        };
        let value = serde_json::to_value(state.view()).expect("view json");
        assert_eq!(value["has_key"], true);
        assert!(!value.to_string().contains("sk-very-secret"));
    }

    #[test]
    fn test_stored_settings_round_trip() {
        let stored = Stored {
            provider: Provider::Anthropic,
            model: "claude-sonnet-5-5".to_string(),
            key: "sk-ant".to_string(),
        };
        let encoded = serde_json::to_string(&stored).expect("encode");
        let decoded: Stored = serde_json::from_str(&encoded).expect("decode");
        assert_eq!(decoded.provider, Provider::Anthropic);
        assert_eq!(decoded.model, "claude-sonnet-5-5");
        assert_eq!(decoded.key, "sk-ant");
    }

    #[test]
    #[ignore = "requires a running Secret Service session"]
    fn test_keyring_round_trip() {
        let service = "automatron-test";
        let user = "llm-settings-round-trip";
        let stored = Stored {
            provider: Provider::OpenRouter,
            model: "openrouter/auto".to_string(),
            key: "sk-or-test".to_string(),
        };
        store_to(service, user, &stored).expect("store");
        let (provider, model, key) = load_from(service, user).expect("load");
        assert_eq!(provider, Provider::OpenRouter);
        assert_eq!(model, "openrouter/auto");
        assert_eq!(key.expose(), "sk-or-test");
        clear_from(service, user).expect("clear");
        assert!(load_from(service, user).is_none());
    }
}
