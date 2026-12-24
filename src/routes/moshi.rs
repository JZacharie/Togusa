use crate::domain::amaraki::BmadLaunchRequest;
use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, header},
};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_STT_AUDIO_BYTES: usize = 15 * 1024 * 1024;
const MAX_UPLOAD_BYTES: usize = 20 * 1024 * 1024;

#[derive(Deserialize)]
pub struct SttQuery {
    pub language: Option<String>,
}

#[derive(Deserialize)]
pub struct BmadReposQuery {
    pub refresh: Option<String>,
}

pub async fn stt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SttQuery>,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    if body.is_empty() {
        return Err(AppError::BadRequest("Audio vide ou manquant.".to_string()));
    }
    if body.len() > MAX_STT_AUDIO_BYTES {
        return Err(AppError::BadRequest(
            "Fichier audio trop volumineux (max 15 Mo).".to_string(),
        ));
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("audio/webm");

    let language = query
        .language
        .as_deref()
        .or_else(|| {
            headers
                .get("x-audio-language")
                .and_then(|v| v.to_str().ok())
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("fr");

    let result = state.moshi.transcribe(&body, content_type, language).await?;
    Ok(Json(result))
}

pub async fn bmad_repos(
    State(state): State<AppState>,
    Query(query): Query<BmadReposQuery>,
) -> Result<Json<Value>, AppError> {
    let refresh = matches!(
        query.refresh.as_deref(),
        Some("1" | "true" | "yes")
    );
    let result = state.moshi.bmad_repos(refresh).await?;
    Ok(Json(result))
}

pub async fn bmad_interview(
    State(state): State<AppState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let has_history = payload
        .get("history")
        .and_then(Value::as_array)
        .is_some_and(|arr| !arr.is_empty());
    if !has_history {
        return Err(AppError::BadRequest(
            "L'historique de l'interview BMAD est obligatoire.".to_string(),
        ));
    }

    let result = state.moshi.bmad_interview(payload).await?;
    Ok(Json(result))
}

pub async fn bmad_draft(
    State(state): State<AppState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let has_history = payload
        .get("history")
        .and_then(Value::as_array)
        .is_some_and(|arr| !arr.is_empty());
    if !has_history {
        return Err(AppError::BadRequest(
            "L'historique de l'interview BMAD est obligatoire pour la synthèse.".to_string(),
        ));
    }

    let result = state.moshi.bmad_draft(payload).await?;
    Ok(Json(result))
}

pub async fn bmad_create(
    State(state): State<AppState>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let repo = payload
        .get("repo")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let title = payload
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let body = payload
        .get("body")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");

    if repo.is_empty() || title.is_empty() || body.is_empty() {
        return Err(AppError::BadRequest(
            "Les champs repo, title et body sont obligatoires.".to_string(),
        ));
    }

    let result = state.moshi.bmad_create(payload).await?;
    state.issue_cache.invalidate_all().await;
    Ok(Json(result))
}

async fn forward_bmad_upload(
    state: &AppState,
    headers: &HeaderMap,
    body: Bytes,
    endpoint: &str,
) -> Result<Json<Value>, AppError> {
    if body.is_empty() {
        return Err(AppError::BadRequest("Fichier manquant ou vide.".to_string()));
    }
    if body.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::BadRequest(
            "Fichier trop volumineux (max 20 Mo).".to_string(),
        ));
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("En-tête Content-Type multipart requis.".to_string()))?;

    let result = state.moshi.bmad_upload(endpoint, &body, content_type).await?;
    Ok(Json(result))
}

pub async fn bmad_attachments(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    forward_bmad_upload(&state, &headers, body, "/api/issues/attachments").await
}

pub async fn bmad_images(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    forward_bmad_upload(&state, &headers, body, "/api/issues/images").await
}

pub async fn bmad_launch(
    State(state): State<AppState>,
    Path(interview_id): Path<String>,
    Json(req): Json<BmadLaunchRequest>,
) -> Result<Json<Value>, AppError> {
    let contract = req
        .into_contract(&interview_id)
        .map_err(AppError::BadRequest)?;
    let payload = serde_json::to_value(&contract)
        .map_err(|e| AppError::Internal(format!("Sérialisation du contrat impossible: {e}")))?;
    let amaraki_response = state.amaraki.create_contract(payload).await?;
    Ok(Json(json!({
        "ok": true,
        "interview_id": contract.interview_id,
        "mission_id": contract.mission_id,
        "contract": contract,
        "amaraki_response": amaraki_response,
    })))
}
