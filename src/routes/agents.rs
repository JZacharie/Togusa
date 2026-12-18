use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use urlencoding::encode;

const FALLBACK_AGENT_AVATAR_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="Agent Amaraki"><defs><linearGradient id="agBg" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#0052CC"/><stop offset="100%" stop-color="#4C9AFF"/></linearGradient></defs><rect width="64" height="64" rx="32" fill="url(#agBg)"/><rect x="18" y="22" width="28" height="22" rx="7" fill="#FFFFFF" fill-opacity="0.95"/><path d="M32 13v7" stroke="#FFFFFF" stroke-width="3" stroke-linecap="round"/><circle cx="32" cy="12" r="3" fill="#B3D4FF"/><circle cx="26.5" cy="32" r="3" fill="#0052CC"/><circle cx="37.5" cy="32" r="3" fill="#0052CC"/><path d="M26 38.5h12" stroke="#0052CC" stroke-width="2.5" stroke-linecap="round"/></svg>"##;

#[derive(Deserialize)]
pub struct StopAgentRequest {
    #[serde(default)]
    pub reason: String,
}

#[derive(Deserialize)]
pub struct LogsQuery {
    pub tail: Option<usize>,
}

fn is_valid_id(id: &str, max_len: usize) -> bool {
    !id.is_empty()
        && id.len() <= max_len
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub async fn running_agents(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let mut data = match state.amaraki.get_json("/api/jobs/running").await {
        Ok(val) => val,
        Err(AppError::Upstream { status, message, .. }) => {
            return Ok(Json(json!({
                "status": "degraded",
                "count": 0,
                "jobs": [],
                "error": format!("Amaraki ({}): {}", status.as_u16(), message),
            })));
        }
        Err(e) => {
            return Ok(Json(json!({
                "status": "degraded",
                "count": 0,
                "jobs": [],
                "error": e.to_string(),
            })));
        }
    };

    // Enrich running jobs with cached issue title / url when available.
    if let Some((_, issues)) = state.issue_cache.get(&state.config.github_owner).await {
        crate::application::enrich_running_jobs(&mut data, &issues);
    }

    Ok(Json(data))
}

#[derive(Deserialize)]
pub struct RecentAgentsQuery {
    pub limit: Option<usize>,
}

pub async fn recent_agents(
    State(state): State<AppState>,
    Query(query): Query<RecentAgentsQuery>,
) -> Result<Json<Value>, AppError> {
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let path = format!("/api/jobs/recent?limit={limit}");
    let mut data = match state.amaraki.get_json(&path).await {
        Ok(val) => val,
        Err(AppError::Upstream { status, message, .. }) => {
            return Ok(Json(json!({
                "status": "degraded",
                "count": 0,
                "jobs": [],
                "error": format!("Amaraki ({}): {}", status.as_u16(), message),
            })));
        }
        Err(e) => {
            return Ok(Json(json!({
                "status": "degraded",
                "count": 0,
                "jobs": [],
                "error": e.to_string(),
            })));
        }
    };

    if let Some((_, issues)) = state.issue_cache.get(&state.config.github_owner).await {
        crate::application::enrich_running_jobs(&mut data, &issues);
    }

    Ok(Json(data))
}

pub async fn stop_agent(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
    body: Option<Json<StopAgentRequest>>,
) -> Result<Json<Value>, AppError> {
    if !is_valid_id(&job_id, 128) {
        return Err(AppError::BadRequest("Invalid job_id".to_string()));
    }
    let reason = body
        .map(|b| b.0.reason.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Arrêt manuel depuis le cockpit PR Validator".to_string());

    let path = format!("/api/jobs/{}/stop", encode(&job_id));
    let data = state
        .amaraki
        .post_json(&path, json!({ "reason": reason }))
        .await?;
    Ok(Json(data))
}

pub async fn agent_logs(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
    Query(query): Query<LogsQuery>,
) -> Result<Json<Value>, AppError> {
    if !is_valid_id(&job_id, 128) {
        return Err(AppError::BadRequest("Invalid job_id".to_string()));
    }
    let tail = query.tail.unwrap_or(250).clamp(1, 5000);
    let path = format!("/api/jobs/{}/logs?tail={tail}", encode(&job_id));
    let data = state.amaraki.get_json(&path).await?;
    Ok(Json(data))
}

pub async fn agent_avatar(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Response {
    if is_valid_id(&name, 100)
        && let Some((ct, bytes)) = state.amaraki.get_avatar(&name).await
    {
        let mut headers = HeaderMap::new();
        if let Ok(val) = HeaderValue::from_str(&ct) {
            headers.insert(header::CONTENT_TYPE, val);
        }
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=3600"),
        );
        return (StatusCode::OK, headers, Body::from(bytes)).into_response();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=60"),
    );
    (
        StatusCode::OK,
        headers,
        Body::from(FALLBACK_AGENT_AVATAR_SVG),
    )
        .into_response()
}
