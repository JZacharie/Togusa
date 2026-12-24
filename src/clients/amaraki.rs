use crate::domain::amaraki::AmarakiTriggerPayload;
use crate::error::AppError;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use reqwest::Client;
use serde_json::{Map, Value, json};

#[derive(Clone)]
pub struct AmarakiClient {
    http: Client,
    base_url: String,
    auth_header: String,
}

impl AmarakiClient {
    pub fn new(
        http: Client,
        base_url: String,
        api_key: Option<String>,
        auth_user: String,
        auth_password: String,
    ) -> Self {
        let auth_header = match api_key {
            Some(key) if !key.is_empty() => format!("Bearer {key}"),
            _ => {
                let encoded = STANDARD.encode(format!("{auth_user}:{auth_password}"));
                format!("Basic {encoded}")
            }
        };
        Self {
            http,
            base_url,
            auth_header,
        }
    }

    pub async fn trigger(&self, payload: AmarakiTriggerPayload) -> Result<Value, AppError> {
        let url = format!("{}/api/v1/trigger", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("Authorization", &self.auth_header)
            .json(&payload)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "message": text }));

        if !status.is_success() {
            let message = parsed
                .get("error")
                .or_else(|| parsed.get("message"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Amaraki API {}", status.as_u16()));
            return Err(AppError::Upstream {
                status,
                message,
                details: Some(parsed),
            });
        }

        let mut out = match parsed {
            Value::Object(map) => map,
            other => {
                let mut m = Map::new();
                m.insert("result".to_string(), other);
                m
            }
        };
        out.insert("ok".to_string(), Value::Bool(true));
        Ok(Value::Object(out))
    }

    pub async fn get_json(&self, path: &str) -> Result<Value, AppError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .get(&url)
            .header("Accept", "application/json")
            .header("Authorization", &self.auth_header)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));

        if !status.is_success() {
            let message = parsed
                .get("error")
                .or_else(|| parsed.get("message"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Amaraki API {}", status.as_u16()));
            return Err(AppError::Upstream {
                status,
                message,
                details: Some(parsed),
            });
        }

        Ok(parsed)
    }

    pub async fn post_json(&self, path: &str, body: Value) -> Result<Value, AppError> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .header("Accept", "application/json")
            .header("Authorization", &self.auth_header)
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "message": text }));

        if !status.is_success() {
            let message = parsed
                .get("error")
                .or_else(|| parsed.get("message"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Amaraki API {}", status.as_u16()));
            return Err(AppError::Upstream {
                status,
                message,
                details: Some(parsed),
            });
        }

        Ok(parsed)
    }

    pub async fn create_contract(&self, payload: Value) -> Result<Value, AppError> {
        self.post_json("/api/contracts", payload).await
    }

    pub async fn get_avatar(&self, name: &str) -> Option<(String, Vec<u8>)> {
        let url = format!(
            "{}/agents/avatars/{}",
            self.base_url,
            urlencoding::encode(name)
        );
        let resp = self
            .http
            .get(&url)
            .header("Authorization", &self.auth_header)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/png")
            .to_string();
        let bytes = resp.bytes().await.ok()?;
        if bytes.is_empty() {
            return None;
        }
        Some((ct, bytes.to_vec()))
    }
}
