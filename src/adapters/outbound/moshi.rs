use crate::application::ports::{BoxFuture, MoshiPort};
use crate::error::AppError;
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use std::time::Duration;
use urlencoding::encode;

const BMAD_LLM_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone)]
pub struct MoshiHttpClient {
    http: Client,
    base_url: String,
    api_key: Option<String>,
}

impl MoshiHttpClient {
    pub fn new(http: Client, base_url: String, api_key: Option<String>) -> Self {
        Self {
            http,
            base_url,
            api_key,
        }
    }

    async fn parse_moshi_response(
        resp: reqwest::Response,
        context_label: &str,
    ) -> Result<Value, AppError> {
        let status = resp.status();
        let raw = resp.text().await.unwrap_or_default();
        let payload: Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| json!({ "detail": raw }));

        if !status.is_success() {
            let msg = payload
                .get("error")
                .or_else(|| payload.get("detail"))
                .or_else(|| payload.get("message"))
                .and_then(Value::as_str)
                .unwrap_or(context_label);
            return Err(AppError::Upstream {
                status: if status == StatusCode::BAD_REQUEST
                    || status == StatusCode::PAYLOAD_TOO_LARGE
                    || status == StatusCode::UNSUPPORTED_MEDIA_TYPE
                {
                    status
                } else {
                    StatusCode::BAD_GATEWAY
                },
                message: format!("{context_label} ({}): {msg}", status.as_u16()),
                details: Some(payload),
            });
        }

        Ok(payload)
    }

    async fn post_bmad_json(&self, path: &str, body: Value, label: &str) -> Result<Value, AppError> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.post(&url).timeout(BMAD_LLM_TIMEOUT).json(&body);
        if let Some(ref key) = self.api_key {
            req = req.bearer_auth(key);
        }

        let resp = req.send().await.map_err(|_| AppError::Upstream {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: format!("Service {label} indisponible"),
            details: None,
        })?;

        Self::parse_moshi_response(resp, label).await
    }
}

impl MoshiPort for MoshiHttpClient {
    fn transcribe<'a>(
        &'a self,
        audio: &'a [u8],
        content_type: &'a str,
        language: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(async move {
            let url = format!("{}/api/stt?language={}", self.base_url, encode(language));
            let mut req = self
                .http
                .post(&url)
                .header(header::CONTENT_TYPE, content_type)
                .body(audio.to_vec());
            if let Some(ref key) = self.api_key {
                req = req.bearer_auth(key);
            }

            let resp = req.send().await.map_err(|_| AppError::Upstream {
                status: StatusCode::SERVICE_UNAVAILABLE,
                message: "Service Moshi STT indisponible".to_string(),
                details: None,
            })?;

            let payload = Self::parse_moshi_response(resp, "Erreur Moshi STT").await?;

            let text = payload
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let out_lang = payload
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or(language);

            Ok(json!({
                "ok": true,
                "text": text,
                "language": out_lang,
                "duration_ms": payload.get("duration_ms").cloned().unwrap_or(Value::Null),
            }))
        })
    }

    fn bmad_repos(&self, refresh: bool) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(async move {
            let url = if refresh {
                format!("{}/api/issues/repos?refresh=1", self.base_url)
            } else {
                format!("{}/api/issues/repos", self.base_url)
            };
            let mut req = self.http.get(&url).header(header::ACCEPT, "application/json");
            if let Some(ref key) = self.api_key {
                req = req.bearer_auth(key);
            }

            let resp = req.send().await.map_err(|_| AppError::Upstream {
                status: StatusCode::SERVICE_UNAVAILABLE,
                message: "Service Moshi BMAD indisponible".to_string(),
                details: None,
            })?;

            Self::parse_moshi_response(resp, "Erreur Moshi BMAD repos").await
        })
    }

    fn bmad_interview(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(async move {
            self.post_bmad_json("/api/issues/interview", payload, "Erreur Moshi BMAD interview")
                .await
        })
    }

    fn bmad_draft(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(async move {
            self.post_bmad_json("/api/issues/draft", payload, "Erreur Moshi BMAD draft")
                .await
        })
    }

    fn bmad_create(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(async move {
            self.post_bmad_json("/api/issues/create", payload, "Erreur Moshi BMAD create")
                .await
        })
    }

    fn bmad_upload<'a>(
        &'a self,
        endpoint: &'a str,
        body: &'a [u8],
        content_type: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(async move {
            let url = format!("{}{}", self.base_url, endpoint);
            let mut req = self
                .http
                .post(&url)
                .timeout(BMAD_LLM_TIMEOUT)
                .header(header::CONTENT_TYPE, content_type)
                .body(body.to_vec());
            if let Some(ref key) = self.api_key {
                req = req.bearer_auth(key);
            }

            let resp = req.send().await.map_err(|_| AppError::Upstream {
                status: StatusCode::SERVICE_UNAVAILABLE,
                message: "Service Moshi BMAD upload indisponible".to_string(),
                details: None,
            })?;

            Self::parse_moshi_response(resp, "Erreur Moshi BMAD upload").await
        })
    }
}
