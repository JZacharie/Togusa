use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

pub const SESSION_COOKIE_NAME: &str = "togusa_session";
pub const OAUTH_STATE_TTL: Duration = Duration::from_secs(600);
pub const SESSION_TTL: Duration = Duration::from_secs(86_400);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub login: String,
    pub name: String,
    pub avatar_url: String,
    pub email: String,
    pub authenticated_at: String,
}

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub user: AuthUser,
    pub github_access_token: Option<String>,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
struct OAuthStateEntry {
    created_at: Instant,
}

#[derive(Debug, Default)]
pub struct AuthStore {
    states: RwLock<HashMap<String, OAuthStateEntry>>,
    sessions: RwLock<HashMap<String, AuthSession>>,
}

impl AuthStore {
    pub async fn create_state(&self) -> String {
        let token = generate_secure_token();
        let now = Instant::now();
        let mut guard = self.states.write().await;
        guard.retain(|_, v| now.duration_since(v.created_at) < OAUTH_STATE_TTL);
        guard.insert(token.clone(), OAuthStateEntry { created_at: now });
        token
    }

    pub async fn consume_state(&self, state: &str) -> bool {
        let trimmed = state.trim();
        if trimmed.is_empty() {
            return false;
        }
        let now = Instant::now();
        let mut guard = self.states.write().await;
        guard.retain(|_, v| now.duration_since(v.created_at) < OAUTH_STATE_TTL);
        guard.remove(trimmed).is_some()
    }

    pub async fn create_session(&self, user: AuthUser, github_access_token: Option<String>) -> String {
        let token = generate_secure_token();
        let now = Instant::now();
        let expires_at = now + SESSION_TTL;
        let mut guard = self.sessions.write().await;
        guard.retain(|_, v| v.expires_at > now);
        guard.insert(
            token.clone(),
            AuthSession {
                user,
                github_access_token,
                expires_at,
            },
        );
        token
    }

    pub async fn get_session(&self, token: &str) -> Option<AuthSession> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return None;
        }
        let now = Instant::now();
        let guard = self.sessions.read().await;
        let session = guard.get(trimmed)?;
        if session.expires_at > now {
            Some(session.clone())
        } else {
            None
        }
    }

    pub async fn delete_session(&self, token: &str) -> bool {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return false;
        }
        let mut guard = self.sessions.write().await;
        guard.remove(trimmed).is_some()
    }
}

#[derive(Debug, Default)]
pub struct AuthMetrics {
    pub login_success: AtomicU64,
    pub login_denied: AtomicU64,
    pub login_error: AtomicU64,
    pub logout_total: AtomicU64,
    pub issue_create_success: AtomicU64,
    pub issue_create_error: AtomicU64,
    pub issue_create_unauthorized: AtomicU64,
}

impl AuthMetrics {
    pub fn inc_login_success(&self) {
        self.login_success.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_login_denied(&self) {
        self.login_denied.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_login_error(&self) {
        self.login_error.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_logout(&self) {
        self.logout_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_issue_create_success(&self) {
        self.issue_create_success.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_issue_create_error(&self) {
        self.issue_create_error.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_issue_create_unauthorized(&self) {
        self.issue_create_unauthorized.fetch_add(1, Ordering::Relaxed);
    }

    pub fn render_prometheus(&self) -> String {
        format!(
            "# HELP togusa_oauth_login_total Total GitHub OAuth login attempts by status.\n\
             # TYPE togusa_oauth_login_total counter\n\
             togusa_oauth_login_total{{status=\"success\"}} {}\n\
             togusa_oauth_login_total{{status=\"denied\"}} {}\n\
             togusa_oauth_login_total{{status=\"error\"}} {}\n\
             # HELP togusa_oauth_logout_total Total GitHub OAuth logouts.\n\
             # TYPE togusa_oauth_logout_total counter\n\
             togusa_oauth_logout_total {}\n\
             # HELP togusa_issue_create_total Total GitHub issue creation requests by status.\n\
             # TYPE togusa_issue_create_total counter\n\
             togusa_issue_create_total{{status=\"success\"}} {}\n\
             togusa_issue_create_total{{status=\"error\"}} {}\n\
             togusa_issue_create_total{{status=\"unauthorized\"}} {}\n",
            self.login_success.load(Ordering::Relaxed),
            self.login_denied.load(Ordering::Relaxed),
            self.login_error.load(Ordering::Relaxed),
            self.logout_total.load(Ordering::Relaxed),
            self.issue_create_success.load(Ordering::Relaxed),
            self.issue_create_error.load(Ordering::Relaxed),
            self.issue_create_unauthorized.load(Ordering::Relaxed),
        )
    }
}

/// Checks if any verified candidate email matches the configured allowlist (case-insensitive).
/// If the allowlist is empty, returns the first non-empty candidate email.
pub fn match_allowed_email(allowlist: &[String], verified_emails: &[String]) -> Option<String> {
    let normalized_candidates: Vec<String> = verified_emails
        .iter()
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    if allowlist.is_empty() {
        return normalized_candidates.into_iter().next();
    }

    normalized_candidates.into_iter().find(|candidate| {
        allowlist
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(candidate))
    })
}

pub fn parse_cookie_value(cookie_header: &str, name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == name
        {
            let val = v.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub fn build_auth_user(login: String, name: Option<String>, avatar_url: Option<String>, email: String) -> AuthUser {
    let resolved_name = name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| login.clone());
    AuthUser {
        login,
        name: resolved_name,
        avatar_url: avatar_url.unwrap_or_default(),
        email,
        authenticated_at: Utc::now().to_rfc3339(),
    }
}

pub fn generate_secure_token() -> String {
    let mut bytes = [0u8; 32];
    #[cfg(unix)]
    {
        use std::io::Read as _;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom")
            && f.read_exact(&mut bytes).is_ok()
        {
            return hex_encode(&bytes);
        }
    }

    static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = FALLBACK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = Utc::now().timestamp_nanos_opt().unwrap_or_default() as u64;
    let pid = std::process::id() as u64;
    bytes[0..8].copy_from_slice(&nanos.to_le_bytes());
    bytes[8..16].copy_from_slice(&seq.to_le_bytes());
    bytes[16..24].copy_from_slice(&pid.to_le_bytes());
    bytes[24..32].copy_from_slice(&(nanos ^ seq.rotate_left(17) ^ pid.rotate_left(31)).to_le_bytes());
    hex_encode(&bytes)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_allowed_email_respects_case_and_allowlist() {
        let allow = vec!["hoaruc@hotmail.com".to_string()];
        assert_eq!(
            match_allowed_email(&allow, &["Hoaruc@Hotmail.com".to_string()]),
            Some("hoaruc@hotmail.com".to_string())
        );
        assert_eq!(
            match_allowed_email(&allow, &["other@example.com".to_string()]),
            None
        );
        assert_eq!(
            match_allowed_email(&[], &["dev@example.com".to_string()]),
            Some("dev@example.com".to_string())
        );
    }

    #[test]
    fn parse_cookie_value_extracts_named_cookie() {
        let header = "foo=bar; togusa_session=abc123; theme=dark";
        assert_eq!(
            parse_cookie_value(header, SESSION_COOKIE_NAME),
            Some("abc123".to_string())
        );
        assert_eq!(parse_cookie_value(header, "missing"), None);
    }

    #[tokio::test]
    async fn auth_store_state_and_session_lifecycle() {
        let store = AuthStore::default();
        let st = store.create_state().await;
        assert!(store.consume_state(&st).await);
        assert!(!store.consume_state(&st).await);

        let user = build_auth_user(
            "choarau".into(),
            Some("Cedric Hoarau".into()),
            None,
            "hoaruc@hotmail.com".into(),
        );
        let sid = store.create_session(user.clone(), Some("gho_tok".into())).await;
        let fetched = store.get_session(&sid).await;
        assert!(fetched.is_some());
        assert_eq!(fetched.unwrap().user.email, "hoaruc@hotmail.com");
        assert!(store.delete_session(&sid).await);
        assert!(store.get_session(&sid).await.is_none());
    }

    #[test]
    fn metrics_render_contains_expected_counters() {
        let m = AuthMetrics::default();
        m.inc_login_success();
        m.inc_login_denied();
        m.inc_issue_create_success();
        let out = m.render_prometheus();
        assert!(out.contains("togusa_oauth_login_total{status=\"success\"} 1"));
        assert!(out.contains("togusa_oauth_login_total{status=\"denied\"} 1"));
        assert!(out.contains("togusa_issue_create_total{status=\"success\"} 1"));
    }
}
