use crate::domain::homoji::{
    CreateHomojiPrRequest, HomojiAuditEntry, HomojiCatalogResponse, HomojiPrCreationParams,
    HomojiPrRecord, MAX_AUDIT_ENTRIES, MAX_TRACKED_PRS, PrStatusInfo, build_asset_manifest,
    build_branch_name, build_pr_body, catalog_categories, filter_catalog, parse_target_repo,
    validate_description, validate_homoji_id, validate_reviewers,
};
use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize, Default)]
pub struct CatalogQuery {
    pub q: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ListPrsQuery {
    pub refresh: Option<u8>,
}

fn header_token(headers: &HeaderMap) -> Option<&str> {
    headers.get("x-github-token").and_then(|v| v.to_str().ok())
}

fn resolve_actor(headers: &HeaderMap) -> String {
    for name in ["x-forwarded-user", "x-auth-request-user", "x-togusa-user"] {
        if let Some(val) = headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return val.chars().take(64).collect();
        }
    }
    "togusa-user".to_string()
}

async fn record_audit(state: &AppState, entry: HomojiAuditEntry) {
    tracing::info!(
        audit = true,
        action = %entry.action,
        actor = %entry.actor,
        homoji_id = %entry.homoji_id,
        target_repo = %entry.target_repo,
        pr_number = ?entry.pr_number,
        status = %entry.status,
        error = ?entry.error_message,
        "homoji audit event"
    );
    let mut guard = state.homoji_audit.write().await;
    guard.insert(0, entry);
    if guard.len() > MAX_AUDIT_ENTRIES {
        guard.truncate(MAX_AUDIT_ENTRIES);
    }
}

pub async fn get_catalog(
    State(state): State<AppState>,
    Query(query): Query<CatalogQuery>,
) -> Json<HomojiCatalogResponse> {
    let all = state.homoji_catalog.as_slice();
    let categories = catalog_categories(all);
    let items = filter_catalog(all, query.q.as_deref(), query.category.as_deref());
    Json(HomojiCatalogResponse {
        total: items.len(),
        categories,
        default_target_repo: state.config.homoji_target_repo.clone(),
        base_branch: state.config.homoji_base_branch.clone(),
        items,
    })
}

pub async fn create_homoji_pr(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateHomojiPrRequest>,
) -> Result<(StatusCode, Json<HomojiPrRecord>), AppError> {
    let actor = resolve_actor(&headers);
    let raw_id = req.homoji_id.clone();

    let token = match state.resolve_token(header_token(&headers)) {
        Some(tok) => tok,
        None => {
            state.homoji_metrics.inc_failed();
            record_audit(
                &state,
                HomojiAuditEntry {
                    timestamp: Utc::now().to_rfc3339(),
                    action: "homoji_pr.create".to_string(),
                    actor,
                    homoji_id: raw_id,
                    target_repo: req
                        .target_repo
                        .clone()
                        .unwrap_or_else(|| state.config.homoji_target_repo.clone()),
                    pr_number: None,
                    pr_url: None,
                    status: "unauthorized".to_string(),
                    error_message: Some("Missing GitHub token".to_string()),
                },
            )
            .await;
            return Err(AppError::Unauthorized(
                "Authentification GitHub requise : configurez GITHUB_TOKEN sur le serveur ou un PAT dans Réglages."
                    .to_string(),
            ));
        }
    };

    let homoji_id = validate_homoji_id(&req.homoji_id).map_err(AppError::BadRequest)?;
    let description =
        validate_description(req.description.as_deref()).map_err(AppError::BadRequest)?;
    let reviewers = validate_reviewers(&req.reviewers).map_err(AppError::BadRequest)?;
    let (owner, repo) = parse_target_repo(
        req.target_repo.as_deref(),
        &state.config.homoji_target_repo,
        &state.config.github_owner,
    )
    .map_err(AppError::BadRequest)?;
    let target_repo = format!("{owner}/{repo}");

    let asset = state
        .homoji_catalog
        .iter()
        .find(|item| item.id == homoji_id)
        .ok_or_else(|| {
            AppError::NotFound(format!("Homoji '{homoji_id}' introuvable dans le catalogue."))
        })?;

    let branch_name = build_branch_name(&asset.id);
    let asset_dir = state.config.homoji_asset_dir.trim_matches('/');
    let asset_path = if asset_dir.is_empty() {
        format!("{}.json", asset.id)
    } else {
        format!("{asset_dir}/{}.json", asset.id)
    };

    let asset_content = build_asset_manifest(asset, description.as_deref(), &actor)
        .map_err(|e| AppError::Internal(format!("Erreur de sérialisation homoji : {e}")))?;
    let commit_message = format!("feat(homoji): add/update {} ({})", asset.name, asset.shortcode);
    let pr_title = format!("{} feat(homoji): add {}", asset.glyph, asset.name);
    let pr_body = build_pr_body(asset, description.as_deref(), &asset_path, &actor);

    let params = HomojiPrCreationParams {
        base_branch: state.config.homoji_base_branch.clone(),
        branch_name: branch_name.clone(),
        asset_path: asset_path.clone(),
        commit_message,
        asset_content,
        pr_title,
        pr_body,
        reviewers: reviewers.clone(),
    };

    let created = match state
        .github
        .create_homoji_pr(token, &owner, &repo, params)
        .await
    {
        Ok(info) => info,
        Err(err) => {
            state.homoji_metrics.inc_failed();
            record_audit(
                &state,
                HomojiAuditEntry {
                    timestamp: Utc::now().to_rfc3339(),
                    action: "homoji_pr.create".to_string(),
                    actor,
                    homoji_id: asset.id.clone(),
                    target_repo,
                    pr_number: None,
                    pr_url: None,
                    status: "error".to_string(),
                    error_message: Some(err.to_string()),
                },
            )
            .await;
            return Err(err);
        }
    };

    state.homoji_metrics.inc_created();
    if created.reviewer_warning.is_some() {
        state.homoji_metrics.inc_reviewer_warning();
    }

    let now = Utc::now().to_rfc3339();
    let record = HomojiPrRecord {
        pr_number: created.pr_number,
        pr_url: created.pr_url.clone(),
        owner,
        repo,
        branch: branch_name,
        asset_path,
        homoji_id: asset.id.clone(),
        homoji_name: asset.name.clone(),
        homoji_glyph: asset.glyph.clone(),
        homoji_shortcode: asset.shortcode.clone(),
        description,
        reviewers,
        reviewer_warning: created.reviewer_warning,
        status: created.status,
        actor: actor.clone(),
        created_at: now.clone(),
        updated_at: now.clone(),
    };

    {
        let mut prs = state.homoji_prs.write().await;
        prs.insert(0, record.clone());
        if prs.len() > MAX_TRACKED_PRS {
            prs.truncate(MAX_TRACKED_PRS);
        }
    }

    state.pr_cache.invalidate_all().await;

    record_audit(
        &state,
        HomojiAuditEntry {
            timestamp: now,
            action: "homoji_pr.create".to_string(),
            actor,
            homoji_id: asset.id.clone(),
            target_repo,
            pr_number: Some(created.pr_number),
            pr_url: Some(created.pr_url),
            status: "success".to_string(),
            error_message: None,
        },
    )
    .await;

    Ok((StatusCode::CREATED, Json(record)))
}

pub async fn list_homoji_prs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListPrsQuery>,
) -> Json<Value> {
    let refresh = query.refresh.unwrap_or(0) > 0;
    let token = state.resolve_token(header_token(&headers));

    let mut prs = state.homoji_prs.read().await.clone();

    if refresh {
        let mut updated_any = false;
        for record in &mut prs {
            if let Ok(info) = state
                .github
                .get_pr_status(token, &record.owner, &record.repo, record.pr_number)
                .await
                && (record.status != info.status || record.updated_at != info.updated_at)
            {
                record.status = info.status;
                if !info.updated_at.is_empty() {
                    record.updated_at = info.updated_at;
                }
                updated_any = true;
            }
        }
        if updated_any {
            let mut guard = state.homoji_prs.write().await;
            *guard = prs.clone();
        }
    }

    Json(json!({
        "total": prs.len(),
        "prs": prs,
    }))
}

pub async fn get_homoji_pr_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((owner, repo, number)): Path<(String, String, u64)>,
) -> Result<Json<PrStatusInfo>, AppError> {
    let token = state.resolve_token(header_token(&headers));
    let info = state
        .github
        .get_pr_status(token, &owner, &repo, number)
        .await?;

    let mut guard = state.homoji_prs.write().await;
    if let Some(rec) = guard
        .iter_mut()
        .find(|r| r.owner == owner && r.repo == repo && r.pr_number == number)
    {
        rec.status = info.status;
        if !info.updated_at.is_empty() {
            rec.updated_at = info.updated_at.clone();
        }
    }

    Ok(Json(info))
}

pub async fn list_homoji_audit(State(state): State<AppState>) -> Json<Value> {
    let entries = state.homoji_audit.read().await.clone();
    Json(json!({
        "total": entries.len(),
        "entries": entries,
    }))
}

pub async fn metrics(State(state): State<AppState>) -> Response {
    let mut body = state.homoji_metrics.render_prometheus();
    body.push_str(&state.auth_metrics.render_prometheus());
    let mut resp = (StatusCode::OK, body).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    resp
}
