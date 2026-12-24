use crate::domain::harnesses::RecordQuotaUsageRequest;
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

/// Unified quota overview combining Antigravity, KiroKli token quota, and Puncode free LLM models.
pub async fn quota_overview(
    State(state): State<AppState>,
    Query(query): Query<QuotaQuery>,
) -> Result<Json<Value>, AppError> {
    let Json(antigravity) = antigravity_quota(State(state.clone()), Query(query)).await?;

    let free_llms = {
        let guard = state.free_llm_quotas.read().await;
        guard.iter().map(|entry| entry.to_view()).collect::<Vec<_>>()
    };

    let kirokli = {
        let guard = state.kirokli_quota.read().await;
        guard.to_view()
    };

    let secrets = {
        let store = state.secret_store.read().await;
        store.list_statuses()
    };

    Ok(Json(json!({
        "checked_at": Utc::now().to_rfc3339(),
        "antigravity": antigravity,
        "kirokli": kirokli,
        "free_llms": free_llms,
        "secrets": secrets,
    })))
}

/// Record token / request usage for `free-llm` (puncode) or `kirokli` quota providers.
pub async fn record_quota_usage(
    State(state): State<AppState>,
    Json(req): Json<RecordQuotaUsageRequest>,
) -> Result<Json<Value>, AppError> {
    match req.provider_type.trim().to_lowercase().as_str() {
        "free-llm" | "puncode" => {
            let model_id = req
                .model_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::BadRequest(
                        "model_id est obligatoire pour provider_type=free-llm.".to_string(),
                    )
                })?;

            let mut guard = state.free_llm_quotas.write().await;
            let entry = guard
                .iter_mut()
                .find(|m| m.id == model_id || m.model == model_id)
                .ok_or_else(|| {
                    AppError::NotFound(format!("Modèle LLM gratuit inconnu : '{model_id}'."))
                })?;

            entry.used_tokens_24h = entry.used_tokens_24h.saturating_add(req.tokens);
            entry.used_requests_24h = entry.used_requests_24h.saturating_add(req.requests.max(1));
            let view = entry.to_view();
            Ok(Json(json!({
                "ok": true,
                "provider_type": "free-llm",
                "quota": view,
            })))
        }
        "kirokli" => {
            let mut guard = state.kirokli_quota.write().await;
            guard.used_tokens_5h = guard.used_tokens_5h.saturating_add(req.tokens);
            guard.used_tokens_24h = guard.used_tokens_24h.saturating_add(req.tokens);
            let reqs = req.requests.max(1);
            guard.calls_5h = guard.calls_5h.saturating_add(reqs);
            guard.calls_24h = guard.calls_24h.saturating_add(reqs);
            let view = guard.to_view();
            Ok(Json(json!({
                "ok": true,
                "provider_type": "kirokli",
                "quota": view,
            })))
        }
        other => Err(AppError::BadRequest(format!(
            "provider_type invalide '{other}'. Valeurs attendues : free-llm, kirokli."
        ))),
    }
}
