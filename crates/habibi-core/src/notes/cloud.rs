//! Optional cloud notes, with the user's own API key. Off by default.
//!
//! Nothing is sent unless the user has seen exactly what will be sent and to
//! which service, and approved it, either this time (a token for that exact
//! request) or for good ("don't ask again for this service"). The check is
//! made here, right before the request, not only in the interface.
//!
//! Request formats follow the official documentation (checked 14 Dec 2026):
//! - Anthropic Messages API: <https://platform.claude.com/docs/en/api/overview>
//!   (headers: `Authorization: Bearer`, `anthropic-version`, `content-type`),
//!   <https://platform.claude.com/docs/en/api/messages> (body), and
//!   <https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons>
//!   (`max_tokens` and `model_context_window_exceeded` mean the answer was
//!   truncated; `refusal` that it was declined). Sampling parameters are left
//!   out: API version 2026-10-21 rejects them.
//! - OpenAI chat completions: <https://developers.openai.com/api/reference/resources/chat>
//!   (`Authorization: Bearer`, `max_completion_tokens` instead of the
//!   deprecated `max_tokens`, `finish_reason` "length" = truncated,
//!   "content_filter" = withheld). Temperature is left at the service default.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::Finish;
use super::backend::{BackendError, GenOutput, GenRequest, NotesBackend, Stopper};
use crate::models::CancelFlag;

pub const ANTHROPIC_VERSION: &str = "2026-10-21";
pub const ANTHROPIC_BASE: &str = "https://api.anthropic.com";
/// A Sonnet-class model by default: the user pays for their own key. Editable.
pub const ANTHROPIC_DEFAULT_MODEL: &str = "claude-sonnet-5-5";
pub const OPENAI_BASE: &str = "https://api.openai.com/v1";
pub const CLOUD_MAX_TOKENS: u32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Anthropic's Messages API.
    Anthropic,
    /// Any service with an OpenAI-compatible chat-completions endpoint.
    Openai,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudConfig {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
}

impl CloudConfig {
    pub fn anthropic() -> Self {
        Self {
            provider: Provider::Anthropic,
            base_url: ANTHROPIC_BASE.into(),
            model: ANTHROPIC_DEFAULT_MODEL.into(),
        }
    }

    fn base(&self) -> &str {
        self.base_url.trim().trim_end_matches('/')
    }

    /// The host requests go to.
    pub fn host(&self) -> String {
        reqwest::Url::parse(self.base())
            .ok()
            .and_then(|u| {
                u.host_str().map(|h| match u.port() {
                    Some(p) => format!("{h}:{p}"),
                    None => h.to_string(),
                })
            })
            .unwrap_or_default()
    }

    /// What consent and the stored key are kept under: the provider and host,
    /// so pointing the app at another endpoint asks again.
    pub fn service_id(&self) -> String {
        let p = match self.provider {
            Provider::Anthropic => "anthropic",
            Provider::Openai => "openai",
        };
        format!("{p}:{}", self.host())
    }

    /// How the service is named to the user.
    pub fn service_name(&self) -> String {
        match self.provider {
            Provider::Anthropic => format!("Anthropic ({})", self.host()),
            Provider::Openai => format!("OpenAI-compatible service at {}", self.host()),
        }
    }

    pub fn endpoint(&self) -> String {
        match self.provider {
            // Accept the base address with or without "/v1".
            Provider::Anthropic => format!("{}/v1/messages", self.base().trim_end_matches("/v1")),
            Provider::Openai => format!("{}/chat/completions", self.base()),
        }
    }

    /// https only, except for a service on this Mac.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("Enter the model name to use.".into());
        }
        let url = reqwest::Url::parse(self.base())
            .map_err(|_| "The service address isn't a valid URL.".to_string())?;
        let local = matches!(
            url.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
        );
        match url.scheme() {
            "https" => Ok(()),
            "http" if local => Ok(()),
            _ => Err("The service address must start with https:// (http:// is allowed only for a service on this Mac).".into()),
        }
    }
}

/// The exact request body, as sent.
pub fn body(config: &CloudConfig, req: &GenRequest) -> String {
    let v = match config.provider {
        Provider::Anthropic => serde_json::json!({
            "model": config.model.trim(),
            "max_tokens": req.max_tokens,
            "system": req.system,
            "messages": [{"role": "user", "content": req.user}],
        }),
        Provider::Openai => serde_json::json!({
            "model": config.model.trim(),
            "max_completion_tokens": req.max_tokens,
            "messages": [
                {"role": "system", "content": req.system},
                {"role": "user", "content": req.user},
            ],
        }),
    };
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// The approval token for one exact request to one service.
pub fn consent_token(config: &CloudConfig, body: &str) -> String {
    let mut h = Sha256::new();
    h.update(config.service_id().as_bytes());
    h.update([0]);
    h.update(config.endpoint().as_bytes());
    h.update([0]);
    h.update(body.as_bytes());
    hex::encode(h.finalize())
}

/// What the user is shown before anything is sent.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub service_id: String,
    pub service_name: String,
    pub url: String,
    pub model: String,
    /// The request body, exactly as it will be sent (the API key travels in a
    /// header and is not shown).
    pub body: String,
    pub bytes: usize,
    pub token: String,
}

pub fn preview(config: &CloudConfig, req: &GenRequest) -> Preview {
    let body = body(config, req);
    Preview {
        service_id: config.service_id(),
        service_name: config.service_name(),
        url: config.endpoint(),
        model: config.model.trim().to_string(),
        bytes: body.len(),
        token: consent_token(config, &body),
        body,
    }
}

/// The user's approval for this run.
#[derive(Debug, Clone, Default)]
pub struct Consent {
    /// The token from the preview the user approved.
    pub token: Option<String>,
    /// The user ticked "don't ask again" for this service earlier.
    pub trusted: bool,
}

impl Consent {
    /// The consent that applies to `config`: the approved preview's token, and
    /// whether the user trusts this exact service (`trusted` is the settings list).
    pub fn for_service(config: &CloudConfig, trusted: &[String], token: Option<String>) -> Self {
        Self::for_meeting(config, trusted, token, false)
    }

    /// As `for_service`, for one meeting. If the user told that meeting's
    /// participants nothing would be uploaded (`told_no_upload`), "don't ask
    /// again" does not apply: every send needs its own approval.
    pub fn for_meeting(
        config: &CloudConfig,
        trusted: &[String],
        token: Option<String>,
        told_no_upload: bool,
    ) -> Self {
        Self {
            token,
            trusted: !told_no_upload && trusted.contains(&config.service_id()),
        }
    }
}

/// A cloud service as a notes backend.
pub struct CloudBackend {
    config: CloudConfig,
    key: String,
    consent: Consent,
    cancel: CancelFlag,
    client: reqwest::Client,
}

impl CloudBackend {
    pub fn new(config: CloudConfig, key: String, consent: Consent) -> Result<Self, String> {
        config.validate()?;
        if key.trim().is_empty() {
            return Err(
                "No API key is saved for this service. Add one in Settings → Meeting notes.".into(),
            );
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            config,
            key: key.trim().to_string(),
            consent,
            cancel: CancelFlag::default(),
            client,
        })
    }

    async fn send(&self, body: String) -> Result<GenOutput, BackendError> {
        let mut r = self
            .client
            .post(self.config.endpoint())
            .header("content-type", "application/json")
            .bearer_auth(&self.key);
        if self.config.provider == Provider::Anthropic {
            r = r.header("anthropic-version", ANTHROPIC_VERSION);
        }
        let resp = r.body(body).send().await.map_err(|e| {
            BackendError::Failed(format!(
                "Could not reach {}: {}",
                self.config.service_name(),
                e.without_url()
            ))
        })?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| {
            BackendError::Failed(format!(
                "The answer from {} was interrupted: {}",
                self.config.service_name(),
                e.without_url()
            ))
        })?;
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
        if !status.is_success() {
            let detail = v
                .pointer("/error/message")
                .and_then(|m| m.as_str())
                .unwrap_or("no details");
            return Err(BackendError::Failed(format!(
                "{} returned HTTP {}: {}",
                self.config.service_name(),
                status.as_u16(),
                detail
            )));
        }
        Ok(parse_response(self.config.provider, &v))
    }
}

/// The answer text and how it ended, from a provider's response JSON.
pub fn parse_response(provider: Provider, v: &serde_json::Value) -> GenOutput {
    match provider {
        Provider::Anthropic => {
            let text = v
                .get("content")
                .and_then(|c| c.as_array())
                .map(|blocks| {
                    blocks
                        .iter()
                        .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                        .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                        .collect::<Vec<_>>()
                        .join("")
                })
                .unwrap_or_default();
            let finish = match v.get("stop_reason").and_then(|s| s.as_str()) {
                Some("max_tokens" | "model_context_window_exceeded") => Finish::Length,
                Some("refusal") => Finish::Refused,
                _ => Finish::Stop,
            };
            GenOutput { text, finish }
        }
        Provider::Openai => {
            let choice = v.pointer("/choices/0");
            let text = choice
                .and_then(|c| c.pointer("/message/content"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            let finish = match choice
                .and_then(|c| c.get("finish_reason"))
                .and_then(|f| f.as_str())
            {
                Some("length") => Finish::Length,
                Some("content_filter") => Finish::Filtered,
                _ => Finish::Stop,
            };
            GenOutput { text, finish }
        }
    }
}

impl NotesBackend for CloudBackend {
    fn name(&self) -> String {
        match self.config.provider {
            Provider::Anthropic => format!("Anthropic ({})", self.config.model.trim()),
            Provider::Openai => format!("{} ({})", self.config.host(), self.config.model.trim()),
        }
    }

    fn on_device(&self) -> bool {
        false
    }

    fn chunk_budget(&self) -> usize {
        // Cloud models take a whole meeting at once: one request, which is
        // exactly the one the user approved.
        usize::MAX
    }

    fn generate(
        &mut self,
        req: &GenRequest,
        _progress: &dyn Fn(u32),
    ) -> Result<GenOutput, BackendError> {
        let body = body(&self.config, req);
        let approved = self.consent.trusted
            || self.consent.token.as_deref() == Some(consent_token(&self.config, &body).as_str());
        if !approved {
            return Err(BackendError::Failed(format!(
                "Nothing was sent: this request to {} hasn't been approved.",
                self.config.service_name()
            )));
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| BackendError::Failed(e.to_string()))?;
        let cancel = self.cancel.clone();
        rt.block_on(async {
            tokio::select! {
                r = self.send(body) => r,
                _ = async {
                    while !cancel.is_cancelled() {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                } => Err(BackendError::Cancelled),
            }
        })
    }

    fn stopper(&self) -> Stopper {
        let c = self.cancel.clone();
        Box::new(move || c.cancel())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_ids_and_urls() {
        let a = CloudConfig::anthropic();
        assert_eq!(a.service_id(), "anthropic:api.anthropic.com");
        assert_eq!(a.endpoint(), "https://api.anthropic.com/v1/messages");
        let a1 = CloudConfig {
            base_url: "https://api.anthropic.com/v1/".into(),
            ..a.clone()
        };
        assert_eq!(a1.endpoint(), "https://api.anthropic.com/v1/messages");
        let o = CloudConfig {
            provider: Provider::Openai,
            base_url: "https://api.openai.com/v1/".into(),
            model: "gpt".into(),
        };
        assert_eq!(o.endpoint(), "https://api.openai.com/v1/chat/completions");
        assert!(o.validate().is_ok());
        let local = CloudConfig {
            base_url: "http://127.0.0.1:8080/v1".into(),
            ..o.clone()
        };
        assert!(local.validate().is_ok());
        assert_eq!(local.service_id(), "openai:127.0.0.1:8080");
        let plain = CloudConfig {
            base_url: "http://example.com/v1".into(),
            ..o
        };
        assert!(plain.validate().is_err());
    }

    #[test]
    fn reads_stop_reasons() {
        let v = serde_json::json!({"content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "{}"}], "stop_reason": "max_tokens"});
        let out = parse_response(Provider::Anthropic, &v);
        assert_eq!(out.text, "{}");
        assert_eq!(out.finish, Finish::Length);
        let v = serde_json::json!({"content": [], "stop_reason": "refusal"});
        assert_eq!(
            parse_response(Provider::Anthropic, &v).finish,
            Finish::Refused
        );
        let v = serde_json::json!({"choices": [{"message": {"content": "x"}, "finish_reason": "content_filter"}]});
        assert_eq!(
            parse_response(Provider::Openai, &v).finish,
            Finish::Filtered
        );
    }
}
