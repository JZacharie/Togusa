use std::env;
use std::net::SocketAddr;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub base_url: String,
    pub github_owner: String,
    pub github_api_base: String,
    pub github_token: Option<String>,
    pub amaraki_url: String,
    pub amaraki_api_key: Option<String>,
    pub amaraki_auth_user: String,
    pub amaraki_auth_password: String,
    pub moshi_url: String,
    pub data_dir: String,
    pub cache_ttl: Duration,
    pub http_timeout: Duration,
    pub log_format: LogFormat,
    pub rum_enabled: bool,
    pub rum_client_token: Option<String>,
    pub rum_site: String,
    pub rum_organization: String,
    pub rum_application_id: String,
    pub rum_service: String,
    pub rum_env: String,
    pub rum_api_version: String,
    pub rum_insecure_http: bool,
    pub homoji_target_repo: String,
    pub homoji_base_branch: String,
    pub homoji_asset_dir: String,
    pub homoji_catalog_path: Option<String>,
    pub openobserve_url: Option<String>,
    pub openobserve_org: String,
    pub openobserve_auth_header: Option<String>,
    pub harnesses_config_path: Option<String>,
    pub deepsic_api_key: Option<String>,
    pub mistral_api_key: Option<String>,
    pub github_oauth_enabled: bool,
    pub github_oauth_client_id: Option<String>,
    pub github_oauth_client_secret: Option<String>,
    pub github_oauth_redirect_uri: Option<String>,
    pub github_oauth_base_url: String,
    pub github_oauth_allowed_emails: Vec<String>,
    pub github_issue_target_repo: Option<String>,
    pub github_issue_creation_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Json,
    Pretty,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let host = env_or("HOST", "0.0.0.0");
        let port = env::var("PORT")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(|v| v.parse::<u16>().map_err(|e| format!("Invalid PORT '{v}': {e}")))
            .transpose()?
            .unwrap_or(8080);

        let cache_ttl_secs = env::var("CACHE_TTL_SECS")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(|v| {
                v.parse::<u64>()
                    .map_err(|e| format!("Invalid CACHE_TTL_SECS '{v}': {e}"))
            })
            .transpose()?
            .unwrap_or(10);

        let http_timeout_secs = env::var("HTTP_TIMEOUT_SECS")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(|v| {
                v.parse::<u64>()
                    .map_err(|e| format!("Invalid HTTP_TIMEOUT_SECS '{v}': {e}"))
            })
            .transpose()?
            .unwrap_or(15);

        let log_format = match env_or("LOG_FORMAT", "json").to_lowercase().as_str() {
            "pretty" | "text" => LogFormat::Pretty,
            _ => LogFormat::Json,
        };

        let rum_client_token = env_opt("RUM_CLIENT_TOKEN");
        let rum_enabled = env::var("RUM_ENABLED")
            .ok()
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(rum_client_token.is_some());
        let rum_insecure_http = env::var("RUM_INSECURE_HTTP")
            .ok()
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);

        let github_owner = env_or("GITHUB_OWNER", "JZacharie");
        let default_homoji_repo = format!("{github_owner}/Togusa");
        let homoji_target_repo = env_or("HOMOJI_TARGET_REPO", &default_homoji_repo);
        let homoji_base_branch = env_or("HOMOJI_BASE_BRANCH", "main");
        let homoji_asset_dir = env_or("HOMOJI_ASSET_DIR", "assets/homoji")
            .trim_matches('/')
            .to_string();
        let homoji_catalog_path = env_opt("HOMOJI_CATALOG_PATH");
        let openobserve_url = env_opt("OPENOBSERVE_URL").map(|u| trim_trailing_slash(&u));
        let openobserve_org = env_or("OPENOBSERVE_ORG", "default");
        let harnesses_config_path = env_opt("HARNESSES_CONFIG_PATH");
        let deepsic_api_key = env_opt("DEEPSIC_API_KEY");
        let mistral_api_key = env_opt("MISTRAL_API_KEY");
        let base_url = trim_trailing_slash(&env_or("BASE_URL", "https://togusa.p.zacharie.org"));
        let github_oauth_client_id = env_opt("GITHUB_OAUTH_CLIENT_ID");
        let github_oauth_client_secret = env_opt("GITHUB_OAUTH_CLIENT_SECRET");
        let github_oauth_enabled = env::var("GITHUB_OAUTH_ENABLED")
            .ok()
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(github_oauth_client_id.is_some() && github_oauth_client_secret.is_some());
        let github_oauth_redirect_uri = env_opt("GITHUB_OAUTH_REDIRECT_URI")
            .or_else(|| Some(format!("{base_url}/api/auth/github/callback")));
        let github_oauth_base_url = trim_trailing_slash(&env_or(
            "GITHUB_OAUTH_BASE_URL",
            "https://github.com",
        ));
        let github_oauth_allowed_emails = env::var("GITHUB_OAUTH_ALLOWED_EMAILS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let github_issue_target_repo = env_opt("GITHUB_ISSUE_TARGET_REPO");
        let github_issue_creation_enabled = env::var("GITHUB_ISSUE_CREATION_ENABLED")
            .ok()
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(github_issue_target_repo.is_some());
        let openobserve_auth_header = env_opt("OPENOBSERVE_AUTH_HEADER").or_else(|| {
            let user = env_opt("OPENOBSERVE_USER")?;
            let pass = env_opt("OPENOBSERVE_PASSWORD")?;
            use base64::Engine as _;
            let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}"));
            Some(format!("Basic {encoded}"))
        });

        Ok(Self {
            host,
            port,
            base_url,
            github_owner,
            github_api_base: trim_trailing_slash(&env_or(
                "GITHUB_API_BASE",
                "https://api.github.com",
            )),
            github_token: env_opt("GITHUB_TOKEN"),
            amaraki_url: trim_trailing_slash(&env_or(
                "AMARAKI_URL",
                "http://amaraki.amaraki.svc.cluster.local",
            )),
            amaraki_api_key: env_opt("AMARAKI_API_KEY"),
            amaraki_auth_user: env_or("AMARAKI_AUTH_USER", "admin"),
            amaraki_auth_password: env::var("AMARAKI_AUTH_PASSWORD")
                .unwrap_or_default()
                .trim()
                .to_string(),
            moshi_url: trim_trailing_slash(&env_or(
                "MOSHI_URL",
                "http://moshi.moshi.svc.cluster.local:8998",
            )),
            data_dir: env_or("DATA_DIR", "/data"),
            cache_ttl: Duration::from_secs(cache_ttl_secs),
            http_timeout: Duration::from_secs(http_timeout_secs),
            log_format,
            rum_enabled,
            rum_client_token,
            rum_site: env_or("RUM_SITE", "o2-openobserve.p.zacharie.org"),
            rum_organization: env_or("RUM_ORGANIZATION_IDENTIFIER", "default"),
            rum_application_id: env_or("RUM_APPLICATION_ID", "togusa-web"),
            rum_service: env_or("RUM_SERVICE", "togusa"),
            rum_env: env_or("RUM_ENV", "production"),
            rum_api_version: env_or("RUM_API_VERSION", "v1"),
            rum_insecure_http,
            homoji_target_repo,
            homoji_base_branch,
            homoji_asset_dir,
            homoji_catalog_path,
            openobserve_url,
            openobserve_org,
            openobserve_auth_header,
            harnesses_config_path,
            deepsic_api_key,
            mistral_api_key,
            github_oauth_enabled,
            github_oauth_client_id,
            github_oauth_client_secret,
            github_oauth_redirect_uri,
            github_oauth_base_url,
            github_oauth_allowed_emails,
            github_issue_target_repo,
            github_issue_creation_enabled,
        })
    }

    pub fn bind_addr(&self) -> Result<SocketAddr, String> {
        format!("{}:{}", self.host, self.port)
            .parse()
            .map_err(|e| format!("Invalid bind address '{}:{}': {e}", self.host, self.port))
    }

    pub fn has_server_token(&self) -> bool {
        self.github_token.is_some()
    }

    pub fn has_amaraki_key(&self) -> bool {
        self.amaraki_api_key.is_some()
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn env_opt(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn trim_trailing_slash(s: &str) -> String {
    s.trim_end_matches('/').to_string()
}
