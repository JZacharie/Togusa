use crate::error::AppError;
use crate::state::{AppState, CacheLookup};
use axum::{
    Json,
    extract::{Query, State},
    http::HeaderMap,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct PipelinesQuery {
    pub owner: Option<String>,
    pub refresh: Option<String>,
}

pub async fn list_pipelines(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PipelinesQuery>,
) -> Result<Json<Value>, AppError> {
    let owner = query
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&state.config.github_owner)
        .to_string();
    let force_refresh = query.refresh.as_deref() == Some("1");
    let header_token = headers
        .get("x-github-token")
        .and_then(|v| v.to_str().ok());
    let token = state.resolve_token(header_token);

    if !force_refresh && header_token.is_none() {
        match state.pipelines_cache.lookup(&owner).await {
            CacheLookup::Fresh(cached) => return Ok(Json(cached)),
            CacheLookup::Stale(cached) => {
                if state.pipelines_cache.try_start_refresh(&owner).await {
                    let bg_state = state.clone();
                    let bg_owner = owner.clone();
                    tokio::spawn(async move {
                        let token = bg_state.resolve_token(None);
                        if let Ok(fresh) = bg_state.github.list_pipelines(token, &bg_owner).await {
                            bg_state.pipelines_cache.insert(bg_owner.clone(), fresh).await;
                        }
                        bg_state.pipelines_cache.finish_refresh(&bg_owner).await;
                    });
                }
                return Ok(Json(cached));
            }
            CacheLookup::Miss => {}
        }
    }

    let result = state.github.list_pipelines(token, &owner).await?;
    if header_token.is_none() {
        state.pipelines_cache.insert(owner, result.clone()).await;
    }

    Ok(Json(result))
}
