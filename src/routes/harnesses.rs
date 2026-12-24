use crate::domain::amaraki::AmarakiTriggerPayload;
use crate::domain::harnesses::{
    HarnessDefinition, LaunchAgentRequest, UpdateSecretRequest, validate_harness,
};
use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::{Value, json};

pub async fn list_harnesses(State(state): State<AppState>) -> Json<Value> {
    let harnesses = state.harnesses.read().await;
    Json(json!({
        "source": state.harnesses_source,
        "total": harnesses.len(),
        "harnesses": *harnesses,
    }))
}

pub async fn upsert_harness(
    State(state): State<AppState>,
    Json(mut harness): Json<HarnessDefinition>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    harness.name = harness.name.trim().to_lowercase();
    harness.repo_url = harness.repo_url.trim().to_string();
    harness.entrypoint = harness.entrypoint.trim().to_string();
    if harness.display_name.trim().is_empty() {
        harness.display_name = harness.name.clone();
    }
    if harness.agent_id.trim().is_empty() {
        harness.agent_id = format!("{}-agent", harness.name);
    }

    validate_harness(&harness).map_err(AppError::BadRequest)?;

    let mut guard = state.harnesses.write().await;
    if let Some(existing) = guard.iter_mut().find(|h| h.name == harness.name) {
        *existing = harness.clone();
    } else {
        guard.push(harness.clone());
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "harness": harness,
            "total": guard.len(),
        })),
    ))
}

pub async fn list_secrets(State(state): State<AppState>) -> Json<Value> {
    let store = state.secret_store.read().await;
    let secrets = store.list_statuses();
    Json(json!({
        "total": secrets.len(),
        "secrets": secrets,
    }))
}

pub async fn update_secret(
    State(state): State<AppState>,
    Path(env_var): Path<String>,
    Json(req): Json<UpdateSecretRequest>,
) -> Result<Json<Value>, AppError> {
    let mut store = state.secret_store.write().await;
    let status = store
        .set_secret(&env_var, &req.value)
        .map_err(AppError::BadRequest)?;
    Ok(Json(json!({
        "ok": true,
        "secret": status,
    })))
}

pub async fn launch_agent_with_harness(
    State(state): State<AppState>,
    Json(req): Json<LaunchAgentRequest>,
) -> Result<Json<Value>, AppError> {
    let instruction = req.instruction.trim();
    if instruction.is_empty() {
        return Err(AppError::BadRequest(
            "L'instruction pour l'agent est obligatoire.".to_string(),
        ));
    }

    let harness_name = req.harness.trim().to_lowercase();
    let harness = {
        let guard = state.harnesses.read().await;
        guard
            .iter()
            .find(|h| h.name == harness_name && h.enabled)
            .cloned()
    }
    .ok_or_else(|| {
        AppError::BadRequest(format!(
            "Harness inconnu ou désactivé : '{}'.",
            req.harness
        ))
    })?;

    let selected_model = req
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| harness.default_model.clone());

    let free_model_exists = {
        let free_llms = state.free_llm_quotas.read().await;
        free_llms.iter().any(|m| m.id == selected_model || m.model == selected_model)
    };
    let is_kirokli_model = selected_model.starts_with("kirokli/");

    let secret_refs = {
        let store = state.secret_store.read().await;
        store.agent_secret_refs()
    };

    let resolved_entrypoint = harness
        .entrypoint
        .replace("{{repo_url}}", &harness.repo_url)
        .replace("{{model}}", &selected_model);

    let agent_id = if harness.agent_id.trim().is_empty() {
        format!("{}-agent", harness.name)
    } else {
        harness.agent_id.clone()
    };

    let repo = req
        .repo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: agent_id.clone(),
            instruction: instruction.to_string(),
            context: json!({
                "source": "togusa",
                "action": "launch_harness_agent",
                "harness": {
                    "name": harness.name,
                    "repo_url": harness.repo_url,
                    "entrypoint": resolved_entrypoint,
                },
                "llm": {
                    "model": selected_model,
                    "provider_type": if is_kirokli_model { "kirokli" } else if free_model_exists { "free-llm" } else { "custom" },
                },
                "repo": repo,
                "secret_refs": secret_refs,
            }),
        })
        .await?;

    Ok(Json(json!({
        "ok": true,
        "agent_selected": agent_id,
        "harness": harness.name,
        "model": selected_model,
        "entrypoint": resolved_entrypoint,
        "secret_refs": secret_refs,
        "amaraki": result,
    })))
}
