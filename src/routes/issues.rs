use crate::domain::amaraki::{AmarakiTriggerPayload, LaunchIssueRequest};
use crate::domain::issue::{
    CreateIssueRequest, CreatedIssueResponse, IssueDetails, IssueListResponse, parse_repo_slug,
    validate_create_issue_request,
};
use crate::error::AppError;
use crate::routes::auth::current_session;
use crate::routes::prs::ListQuery;
use crate::state::{AppState, CacheLookup};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use serde_json::{Value, json};

fn header_token(headers: &HeaderMap) -> Option<&str> {
    headers.get("x-github-token").and_then(|v| v.to_str().ok())
}

pub async fn list_issues(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<IssueListResponse>, AppError> {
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
        match state.issue_cache.lookup(&owner).await {
            CacheLookup::Fresh((total_count, issues)) => {
                return Ok(Json(IssueListResponse {
                    total_count,
                    issues,
                    owner,
                    has_amaraki_key: state.config.has_amaraki_key(),
                    cached: true,
                }));
            }
            CacheLookup::Stale((total_count, issues)) => {
                if state.issue_cache.try_start_refresh(&owner).await {
                    let bg_state = state.clone();
                    let bg_owner = owner.clone();
                    tokio::spawn(async move {
                        let token = bg_state.resolve_token(None);
                        if let Ok(fresh) = bg_state.github.list_open_issues(token, &bg_owner).await {
                            bg_state.issue_cache.insert(bg_owner.clone(), fresh).await;
                        }
                        bg_state.issue_cache.finish_refresh(&bg_owner).await;
                    });
                }
                return Ok(Json(IssueListResponse {
                    total_count,
                    issues,
                    owner,
                    has_amaraki_key: state.config.has_amaraki_key(),
                    cached: true,
                }));
            }
            CacheLookup::Miss => {}
        }
    }

    let token = state.resolve_token(custom_token);
    let (total_count, issues) = state.github.list_open_issues(token, &owner).await?;

    if custom_token.is_none() {
        state
            .issue_cache
            .insert(owner.clone(), (total_count, issues.clone()))
            .await;
    }

    Ok(Json(IssueListResponse {
        total_count,
        issues,
        owner,
        has_amaraki_key: state.config.has_amaraki_key(),
        cached: false,
    }))
}

pub async fn get_issue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
) -> Result<Json<IssueDetails>, AppError> {
    let token = state.resolve_token(header_token(&headers));
    let details = state
        .github
        .get_issue_details(token, &owner, &repo, number)
        .await?;
    Ok(Json(details))
}

pub async fn create_issue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateIssueRequest>,
) -> Result<(StatusCode, Json<CreatedIssueResponse>), AppError> {
    let session = current_session(&state, &headers).await.map(|(_, s)| s);
    if state.config.github_oauth_enabled && session.is_none() {
        state.auth_metrics.inc_issue_create_unauthorized();
        tracing::warn!(
            audit = true,
            action = "issue.create",
            status = "unauthorized",
            "Rejected unauthenticated issue creation attempt"
        );
        return Err(AppError::Unauthorized(
            "Connexion GitHub requise pour créer une issue.".to_string(),
        ));
    }

    let actor = session
        .as_ref()
        .map(|s| s.user.login.clone())
        .unwrap_or_else(|| "togusa-user".to_string());

    let validated = validate_create_issue_request(&req).map_err(|msg| {
        state.auth_metrics.inc_issue_create_error();
        AppError::BadRequest(msg)
    })?;

    let target_slug = if let Some(ref fixed) = state.config.github_issue_target_repo {
        fixed.as_str()
    } else if let Some(ref requested) = req.repo {
        requested.as_str()
    } else {
        state.auth_metrics.inc_issue_create_error();
        return Err(AppError::BadRequest(
            "Aucun dépôt cible configuré pour la création d'issues.".to_string(),
        ));
    };

    let (owner, repo) = parse_repo_slug(target_slug).map_err(|msg| {
        state.auth_metrics.inc_issue_create_error();
        AppError::BadRequest(msg)
    })?;

    let token = state
        .resolve_token(header_token(&headers))
        .or_else(|| {
            session
                .as_ref()
                .and_then(|s| s.github_access_token.as_deref())
        });
    let Some(token) = token else {
        state.auth_metrics.inc_issue_create_unauthorized();
        tracing::warn!(
            audit = true,
            action = "issue.create",
            status = "unauthorized",
            actor = %actor,
            target_repo = %format!("{owner}/{repo}"),
            "Missing GitHub token for issue creation"
        );
        return Err(AppError::Unauthorized(
            "Authentification GitHub requise : configurez GITHUB_TOKEN ou connectez-vous via GitHub OAuth."
                .to_string(),
        ));
    };

    let created = state
        .github
        .create_issue(token, &owner, &repo, &validated, &actor)
        .await
        .map_err(|err| {
            state.auth_metrics.inc_issue_create_error();
            tracing::error!(
                audit = true,
                action = "issue.create",
                status = "error",
                actor = %actor,
                target_repo = %format!("{owner}/{repo}"),
                error = %err,
                "GitHub issue creation failed"
            );
            err
        })?;

    state.auth_metrics.inc_issue_create_success();
    tracing::info!(
        audit = true,
        action = "issue.create",
        status = "success",
        actor = %actor,
        target_repo = %created.repo,
        issue_number = created.number,
        "GitHub issue created from Togusa"
    );

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn launch_issue(
    State(state): State<AppState>,
    Path((owner, repo, number)): Path<(String, String, u64)>,
    body: Option<Json<LaunchIssueRequest>>,
) -> Result<Json<Value>, AppError> {
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let agent = req.resolved_agent();
    let title = req
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("Issue #{number}"));

    let instruction = format!(
        "Traite exclusivement l'issue {owner}/{repo}#{number} (« {title} »). \
         Passe son label à status/in-progress, implémente la solution complète, exécute tous les tests locaux, \
         valide en QA (namespace amaraki-qa) si applicable puis nettoie QA, et ouvre une PR vers main avec \"Closes #{number}\". \
         Ne traite aucune autre issue dans ce run et ne merge pas la PR."
    );

    let harness = req
        .harness
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let model = req
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let secret_refs = {
        let store = state.secret_store.read().await;
        store.agent_secret_refs()
    };

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: agent.to_string(),
            instruction,
            context: json!({
                "source": "togusa",
                "repo": format!("{owner}/{repo}"),
                "issue_number": number,
                "issue_url": format!("https://github.com/{owner}/{repo}/issues/{number}"),
                "harness": harness,
                "model": model,
                "secret_refs": secret_refs,
            }),
        })
        .await?;

    state.issue_cache.invalidate_all().await;
    Ok(Json(result))
}
