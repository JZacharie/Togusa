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
