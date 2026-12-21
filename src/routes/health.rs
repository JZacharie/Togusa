use crate::state::AppState;
use axum::{Json, extract::State};
use serde_json::{Value, json};

pub async fn healthz(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "service": "togusa",
        "version": env!("CARGO_PKG_VERSION"),
        "owner": state.config.github_owner,
        "hasServerToken": state.config.has_server_token(),
        "hasAmarakiKey": state.config.has_amaraki_key(),
    }))
}

pub async fn readyz(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "ready": true,
        "service": "togusa",
        "version": env!("CARGO_PKG_VERSION"),
        "owner": state.config.github_owner,
    }))
}

pub async fn rum_config(State(state): State<AppState>) -> Json<Value> {
    let enabled = state.config.rum_enabled && state.config.rum_client_token.is_some();
    Json(json!({
        "enabled": enabled,
        "clientToken": state.config.rum_client_token,
        "site": state.config.rum_site,
        "organizationIdentifier": state.config.rum_organization,
        "applicationId": state.config.rum_application_id,
        "service": state.config.rum_service,
        "env": state.config.rum_env,
        "version": env!("CARGO_PKG_VERSION"),
        "apiVersion": state.config.rum_api_version,
        "insecureHTTP": state.config.rum_insecure_http,
    }))
}
