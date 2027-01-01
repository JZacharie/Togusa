use crate::domain::auth::{
    AuthSession, SESSION_COOKIE_NAME, build_auth_user, match_allowed_email, parse_cookie_value,
};
use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use urlencoding::encode;

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenExchangeResponse {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUserProfile {
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUserEmail {
    email: String,
    verified: bool,
    primary: bool,
}

pub async fn current_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Option<(String, AuthSession)> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    let token = parse_cookie_value(cookie_header, SESSION_COOKIE_NAME)?;
    let session = state.auth_store.get_session(&token).await?;
    Some((token, session))
}

pub async fn auth_status(State(state): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let session = current_session(&state, &headers).await.map(|(_, s)| s);
    let user = session.map(|s| s.user);
    Json(json!({
        "oauthEnabled": state.config.github_oauth_enabled,
        "authenticated": user.is_some(),
        "user": user,
        "issueCreationEnabled": state.config.github_issue_creation_enabled,
        "targetIssueRepo": state.config.github_issue_target_repo,
    }))
}

pub async fn github_login(State(state): State<AppState>) -> Result<Redirect, AppError> {
    if !state.config.github_oauth_enabled {
        return Err(AppError::BadRequest(
            "GitHub OAuth n'est pas activé sur cette instance.".to_string(),
        ));
    }
    let client_id = state
        .config
        .github_oauth_client_id
        .as_deref()
        .ok_or_else(|| AppError::Internal("GITHUB_OAUTH_CLIENT_ID manquant.".to_string()))?;
    let redirect_uri = state
        .config
        .github_oauth_redirect_uri
        .as_deref()
        .ok_or_else(|| AppError::Internal("GITHUB_OAUTH_REDIRECT_URI manquant.".to_string()))?;

    let oauth_state = state.auth_store.create_state().await;
    tracing::info!(
        audit = true,
        action = "auth.oauth.login_start",
        "GitHub OAuth login initiated"
    );

    let authorize_url = format!(
        "{}/login/oauth/authorize?client_id={}&redirect_uri={}&scope={}&state={}",
        state.config.github_oauth_base_url,
        encode(client_id),
        encode(redirect_uri),
        encode("read:user user:email"),
        encode(&oauth_state),
    );
    Ok(Redirect::temporary(&authorize_url))
}

pub async fn github_callback(
    State(state): State<AppState>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, AppError> {
    if !state.config.github_oauth_enabled {
        return Err(AppError::BadRequest(
            "GitHub OAuth n'est pas activé sur cette instance.".to_string(),
        ));
    }

    if let Some(err) = query.error {
        state.auth_metrics.inc_login_error();
        let desc = query.error_description.unwrap_or_default();
        tracing::warn!(
            audit = true,
            action = "auth.oauth.callback",
            status = "error",
            oauth_error = %err,
            error_description = %desc,
            "GitHub OAuth callback returned error"
        );
        return Err(AppError::Unauthorized(format!(
            "Authentification GitHub refusée : {err} {desc}"
        )));
    }

    let Some(oauth_state) = query.state.as_deref() else {
        state.auth_metrics.inc_login_error();
        return Err(AppError::BadRequest("Paramètre OAuth 'state' manquant.".to_string()));
    };
    if !state.auth_store.consume_state(oauth_state).await {
        state.auth_metrics.inc_login_error();
        tracing::warn!(
            audit = true,
            action = "auth.oauth.callback",
            status = "error",
            reason = "invalid_or_expired_state",
            "GitHub OAuth CSRF state validation failed"
        );
        return Err(AppError::BadRequest(
            "État OAuth invalide ou expiré. Veuillez réessayer la connexion.".to_string(),
        ));
    }

    let code = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            state.auth_metrics.inc_login_error();
            AppError::BadRequest("Code d'autorisation GitHub manquant.".to_string())
        })?;

    let client_id = state
        .config
        .github_oauth_client_id
        .as_deref()
        .ok_or_else(|| AppError::Internal("GITHUB_OAUTH_CLIENT_ID manquant.".to_string()))?;
    let client_secret = state
        .config
        .github_oauth_client_secret
        .as_deref()
        .ok_or_else(|| AppError::Internal("GITHUB_OAUTH_CLIENT_SECRET manquant.".to_string()))?;
    let redirect_uri = state
        .config
        .github_oauth_redirect_uri
        .as_deref()
        .ok_or_else(|| AppError::Internal("GITHUB_OAUTH_REDIRECT_URI manquant.".to_string()))?;

    let token_url = format!("{}/login/oauth/access_token", state.config.github_oauth_base_url);
    let token_resp = state
        .http
        .post(&token_url)
        .header(header::ACCEPT, "application/json")
        .header(header::USER_AGENT, "togusa/2.0")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("code", code),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .await
        .map_err(|e| {
            state.auth_metrics.inc_login_error();
            AppError::Http(e)
        })?;

    if !token_resp.status().is_success() {
        state.auth_metrics.inc_login_error();
        let status = token_resp.status();
        tracing::warn!(
            audit = true,
            action = "auth.oauth.token_exchange",
            status = "error",
            http_status = status.as_u16(),
            "GitHub OAuth token exchange failed"
        );
        return Err(AppError::Upstream {
            status,
            message: "Échec de l'échange de code OAuth GitHub.".to_string(),
            details: None,
        });
    }

    let token_body: TokenExchangeResponse = token_resp.json().await.map_err(|e| {
        state.auth_metrics.inc_login_error();
        AppError::Internal(format!("Réponse OAuth GitHub invalide : {e}"))
    })?;
    let Some(access_token) = token_body.access_token.filter(|t| !t.trim().is_empty()) else {
        state.auth_metrics.inc_login_error();
        let msg = token_body
            .error_description
            .or(token_body.error)
            .unwrap_or_else(|| "Jeton d'accès absent".to_string());
        return Err(AppError::Unauthorized(format!(
            "Impossible d'obtenir un jeton OAuth GitHub : {msg}"
        )));
    };

    let profile_url = format!("{}/user", state.config.github_api_base);
    let profile: GitHubUserProfile = state
        .http
        .get(&profile_url)
        .bearer_auth(&access_token)
        .header(header::ACCEPT, "application/vnd.github+json")
        .header(header::USER_AGENT, "togusa/2.0")
        .send()
        .await
        .map_err(|e| {
            state.auth_metrics.inc_login_error();
            AppError::Http(e)
        })?
        .error_for_status()
        .map_err(|e| {
            state.auth_metrics.inc_login_error();
            AppError::Upstream {
                status: e.status().unwrap_or(StatusCode::BAD_GATEWAY),
                message: "Impossible de récupérer le profil GitHub.".to_string(),
                details: None,
            }
        })?
        .json()
        .await
        .map_err(|e| {
            state.auth_metrics.inc_login_error();
            AppError::Internal(format!("Profil GitHub invalide : {e}"))
        })?;

    let mut verified_emails: Vec<String> = Vec::new();
    let emails_url = format!("{}/user/emails", state.config.github_api_base);
    if let Ok(resp) = state
        .http
        .get(&emails_url)
        .bearer_auth(&access_token)
        .header(header::ACCEPT, "application/vnd.github+json")
        .header(header::USER_AGENT, "togusa/2.0")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(mut emails) = resp.json::<Vec<GitHubUserEmail>>().await
    {
        emails.sort_by_key(|e| !e.primary);
        for item in emails {
            if item.verified {
                verified_emails.push(item.email);
            }
        }
    }
    if let Some(profile_email) = profile.email.clone().filter(|e| !e.trim().is_empty())
        && !verified_emails
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&profile_email))
    {
        verified_emails.push(profile_email);
    }

    let Some(matched_email) =
        match_allowed_email(&state.config.github_oauth_allowed_emails, &verified_emails)
    else {
        state.auth_metrics.inc_login_denied();
        tracing::warn!(
            audit = true,
            action = "auth.oauth.login",
            status = "denied",
            github_login = %profile.login,
            reason = "email_not_allowlisted",
            "GitHub OAuth login rejected: email not in allowlist"
        );
        return Err(AppError::Forbidden(
            "Votre compte GitHub n'est pas autorisé à accéder à cette instance Togusa.".to_string(),
        ));
    };

    let user = build_auth_user(
        profile.login.clone(),
        profile.name,
        profile.avatar_url,
        matched_email.clone(),
    );
    let session_id = state
        .auth_store
        .create_session(user, Some(access_token))
        .await;

    state.auth_metrics.inc_login_success();
    tracing::info!(
        audit = true,
        action = "auth.oauth.login",
        status = "success",
        github_login = %profile.login,
        email = %matched_email,
        "GitHub OAuth login succeeded"
    );

    let secure_flag = if state.config.base_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={session_id}; HttpOnly; SameSite=Lax; Path=/; Max-Age=86400{secure_flag}"
    );
    let mut resp = Redirect::to("/").into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    Ok(resp)
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some((token, session)) = current_session(&state, &headers).await {
        state.auth_store.delete_session(&token).await;
        state.auth_metrics.inc_logout();
        tracing::info!(
            audit = true,
            action = "auth.oauth.logout",
            status = "success",
            github_login = %session.user.login,
            email = %session.user.email,
            "User logged out"
        );
    }

    let secure_flag = if state.config.base_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!(
        "{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure_flag}"
    );
    let mut resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}
