use crate::domain::amaraki::{AmarakiTriggerPayload, LaunchIssueRequest};
use crate::domain::pr::{ApproveRequest, MergeRequest, PullRequestDetails, PullRequestListResponse};
use crate::error::AppError;
use crate::state::{AppState, CacheLookup};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize, Default)]
pub struct ListQuery {
    pub owner: Option<String>,
    pub refresh: Option<u8>,
}

fn header_token(headers: &HeaderMap) -> Option<&str> {
    headers.get("x-github-token").and_then(|v| v.to_str().ok())
}

pub async fn list_prs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<PullRequestListResponse>, AppError> {
    let owner = query
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&state.config.github_owner)
        .to_string();

    let custom_token = header_token(&headers).map(str::trim).filter(|s| !s.is_empty());
    let bypass_cache = query.refresh.unwrap_or(0) > 0 || custom_token.is_some();

    if !bypass_cache {
        match state.pr_cache.lookup(&owner).await {
            CacheLookup::Fresh((total_count, prs)) => {
                return Ok(Json(PullRequestListResponse {
                    total_count,
                    prs,
                    owner,
                    has_server_token: state.config.has_server_token(),
                    cached: true,
                }));
            }
            CacheLookup::Stale((total_count, prs)) => {
                if state.pr_cache.try_start_refresh(&owner).await {
                    let bg_state = state.clone();
                    let bg_owner = owner.clone();
                    tokio::spawn(async move {
                        let token = bg_state.resolve_token(None);
                        if let Ok(fresh) = bg_state.github.list_open_prs(token, &bg_owner).await {
                            bg_state.pr_cache.insert(bg_owner.clone(), fresh).await;
                        }
                        bg_state.pr_cache.finish_refresh(&bg_owner).await;
                    });
                }
                return Ok(Json(PullRequestListResponse {
                    total_count,
                    prs,
                    owner,
                    has_server_token: state.config.has_server_token(),
                    cached: true,
                }));
            }
            CacheLookup::Miss => {}
        }
    }

    let token = state.resolve_token(custom_token);
    let (total_count, prs) = state.github.list_open_prs(token, &owner).await?;

    if custom_token.is_none() {
        state
            .pr_cache
            .insert(owner.clone(), (total_count, prs.clone()))
            .await;
    }

    Ok(Json(PullRequestListResponse {
        total_count,
        prs,
        owner,
        has_server_token: state.config.has_server_token(),
        cached: false,
    }))
}

pub async fn get_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
) -> Result<Json<PullRequestDetails>, AppError> {
    let token = state.resolve_token(header_token(&headers));
    let details = state
        .github
        .get_pr_details(token, &owner, &repo, number)
        .await?;
    Ok(Json(details))
}

fn require_token<'a>(state: &'a AppState, headers: &'a HeaderMap) -> Result<&'a str, AppError> {
    state.resolve_token(header_token(headers)).ok_or_else(|| {
        AppError::Unauthorized(
            "Aucun token GitHub configuré (ni GITHUB_TOKEN sur jo3, ni token personnel dans Réglages)."
                .to_string(),
        )
    })
}

pub async fn approve_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
    body: Option<Json<ApproveRequest>>,
) -> Result<Json<Value>, AppError> {
    let token = require_token(&state, &headers)?;
    let comment = body.and_then(|Json(b)| b.comment);
    let result = state
        .github
        .approve_pr(token, &owner, &repo, number, comment.as_deref())
        .await?;
    Ok(Json(result))
}

pub async fn merge_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
    body: Option<Json<MergeRequest>>,
) -> Result<Json<Value>, AppError> {
    let token = require_token(&state, &headers)?;
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let result = state
        .github
        .merge_pr(token, &owner, &repo, number, req.normalized_method())
        .await?;
    state.pr_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn close_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
) -> Result<Json<Value>, AppError> {
    let token = require_token(&state, &headers)?;
    let result = state.github.close_pr(token, &owner, &repo, number).await?;
    state.pr_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn launch_pr_fix(
    State(state): State<AppState>,
    Path((owner, repo, number)): Path<(String, String, u64)>,
    body: Option<Json<LaunchIssueRequest>>,
) -> Result<Json<Value>, AppError> {
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let agent = req.resolved_pr_agent();
    let title = req
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("PR #{number}"));

    let instruction = format!(
        "Contrôle et corrige exclusivement la Pull Request {owner}/{repo}#{number} (« {title} »). \
         Inspecte le diff, les fichiers modifiés, les commentaires et les checks CI (gh pr view, gh pr diff, gh pr checks, gh run view --log-failed). \
         Corrige tout problème de code, fichier parasite commis par erreur, erreur de syntaxe/test/lint ou échec CI, \
         pousse les corrections sur la branche de la PR, et vérifie que les checks CI repassent. \
         Ne traite aucune autre PR dans ce run et ne merge pas la PR."
    );

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: agent.to_string(),
            instruction,
            context: json!({
                "source": "togusa",
                "repo": format!("{owner}/{repo}"),
                "pr_number": number,
                "pr_url": format!("https://github.com/{owner}/{repo}/pull/{number}"),
            }),
        })
        .await?;

    state.pr_cache.invalidate_all().await;
    Ok(Json(result))
}
