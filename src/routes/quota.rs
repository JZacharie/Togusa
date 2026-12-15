use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Query, State},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct QuotaQuery {
    pub refresh: Option<String>,
}

fn build_unavailable_payload(error_message: &str) -> Value {
    json!({
        "available": false,
        "accounts": [],
        "limits": { "quota_5h_tokens": 0, "quota_24h_tokens": 0 },
        "checked_at": Utc::now().to_rfc3339(),
        "error": error_message,
    })
}

pub async fn antigravity_quota(
    State(state): State<AppState>,
    Query(query): Query<QuotaQuery>,
) -> Result<Json<Value>, AppError> {
    let force_refresh = query.refresh.as_deref() == Some("1");
    if !force_refresh
        && let Some(cached) = state.quota_cache.get("antigravity").await
    {
        return Ok(Json(cached));
    }

    match state.amaraki.get_json("/api/quota/antigravity").await {
        Ok(payload) => {
            let is_degraded = payload.get("available").and_then(Value::as_bool) == Some(false)
                || payload.get("telemetry_available").and_then(Value::as_bool) == Some(false);
            if !is_degraded {
                state
                    .quota_cache
                    .insert("antigravity".to_string(), payload.clone())
                    .await;
            }
            Ok(Json(payload))
        }
        Err(AppError::Upstream { status, message, .. }) => Ok(Json(build_unavailable_payload(
            &format!("Amaraki HTTP {}: {}", status.as_u16(), message),
        ))),
        Err(e) => Ok(Json(build_unavailable_payload(&e.to_string()))),
    }
}
