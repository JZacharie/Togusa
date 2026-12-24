use crate::domain::amaraki::{AmarakiTriggerPayload, LaunchIssueRequest};
use crate::domain::pr::{
    ApproveRequest, MergeRequest, PullRequestDetails, PullRequestListResponse,
    UatApprovalRecord, UatApprovalRequest, evaluate_review_policy, evaluate_sit_checks,
    is_agent_actor, parse_pr_id,
};
use crate::error::AppError;
use crate::state::{AppState, CacheLookup};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use chrono::Utc;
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

fn oidc_user_header(headers: &HeaderMap) -> Option<&str> {
    for name in [
        "x-oidc-user",
        "x-auth-request-user",
        "x-forwarded-user",
        "x-auth-request-email",
    ] {
        if let Some(val) = headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(val);
        }
    }
    None
}

async fn handle_uat_approve(
    state: AppState,
    headers: HeaderMap,
    owner: String,
    repo: String,
    number: u64,
    req: UatApprovalRequest,
) -> Result<Json<Value>, AppError> {
    let header_actor = headers
        .get("x-actor-type")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    let has_agent_header = headers
        .get("x-agent-name")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    if has_agent_header
        || header_actor.is_some_and(|k| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "agent" | "bot" | "automation" | "ai"
            )
        })
    {
        return Err(AppError::Forbidden(
            "Un agent ne peut pas s'auto-approuver sur le Gate UAT Pré-Prod (session OIDC humaine requise)."
                .to_string(),
        ));
    }

    let approved_by = oidc_user_header(&headers)
        .map(ToString::to_string)
        .unwrap_or_else(|| req.approved_by.trim().to_string());

    if approved_by.is_empty() {
        return Err(AppError::BadRequest(
            "Le champ approved_by est obligatoire pour signer le Gate UAT Pré-Prod.".to_string(),
        ));
    }

    if is_agent_actor(&approved_by, req.actor_type.as_deref()) {
        return Err(AppError::Forbidden(
            "Approbation UAT refusée : identité agent/bot détectée (approbation humaine requise)."
                .to_string(),
        ));
    }

    let token = state.resolve_token(header_token(&headers));
    let details = state
        .github
        .get_pr_details(token, &owner, &repo, number)
        .await?;

    let sit_status = evaluate_sit_checks(&details.checks);
    let canonical_id = format!("{owner}/{repo}#{number}");

    if !sit_status.all_passed {
        let message = if sit_status.total_checks == 0 {
            format!(
                "Gate UAT Pré-Prod bloqué pour {canonical_id} : aucun check SIT déterministe n'est présent."
            )
        } else if !sit_status.failing_checks.is_empty() {
            format!(
                "Gate UAT Pré-Prod bloqué pour {canonical_id} : checks SIT en échec ({}).",
                sit_status.failing_checks.join(", ")
            )
        } else {
            format!(
                "Gate UAT Pré-Prod bloqué pour {canonical_id} : checks SIT en attente ({}).",
                sit_status.pending_checks.join(", ")
            )
        };
        return Err(AppError::Upstream {
            status: StatusCode::CONFLICT,
            message,
            details: Some(json!({
                "pr_id": canonical_id,
                "sit_status": sit_status,
            })),
        });
    }

    let review_policy = evaluate_review_policy(&details);
    let timestamp = req
        .timestamp
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let record = UatApprovalRecord {
        pr_id: canonical_id.clone(),
        approved_by,
        ux_notes: req.ux_notes.trim().to_string(),
        timestamp,
        review_policy,
        sit_passed: true,
        checks_count: sit_status.total_checks,
    };

    state
        .uat_approvals
        .write()
        .await
        .insert(canonical_id, record.clone());

    Ok(Json(json!({
        "ok": true,
        "approval": record,
        "sit_status": sit_status,
    })))
}

pub async fn uat_approve_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(pr_id): Path<String>,
    Json(req): Json<UatApprovalRequest>,
) -> Result<Json<Value>, AppError> {
    let (owner, repo, number) = parse_pr_id(&pr_id).ok_or_else(|| {
        AppError::BadRequest(format!(
            "Format pr_id invalide '{pr_id}' (attendu : owner/repo#number ou owner--repo--number)."
        ))
    })?;
    handle_uat_approve(state, headers, owner, repo, number, req).await
}

pub async fn uat_approve_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
    Json(req): Json<UatApprovalRequest>,
) -> Result<Json<Value>, AppError> {
    handle_uat_approve(state, headers, owner, repo, number, req).await
}

pub async fn get_uat_status(
    State(state): State<AppState>,
    Path((owner, repo, number)): Path<(String, String, u64)>,
) -> Result<Json<Value>, AppError> {
    let canonical_id = format!("{owner}/{repo}#{number}");
    let approval = state.uat_approvals.read().await.get(&canonical_id).cloned();
    Ok(Json(json!({
        "pr_id": canonical_id,
        "approved": approval.is_some(),
        "approval": approval,
    })))
}
