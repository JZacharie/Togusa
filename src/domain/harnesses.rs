use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const DEFAULT_HARNESSES_YAML: &str = include_str!("../../config/harnesses.yaml");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessRegistryConfig {
    #[serde(default)]
    pub harnesses: Vec<HarnessDefinition>,
    #[serde(default)]
    pub secrets: Vec<ApiSecretSpec>,
    #[serde(default)]
    pub quotas: QuotasConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HarnessDefinition {
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    pub repo_url: String,
    pub entrypoint: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub supported_providers: Vec<String>,
    #[serde(default)]
    pub default_model: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiSecretSpec {
    pub env_var: String,
    pub provider: String,
    #[serde(default)]
    pub display_name: String,
    pub vault_path: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiSecretStatus {
    pub env_var: String,
    pub provider: String,
    pub display_name: String,
    pub vault_path: String,
    pub description: String,
    pub configured: bool,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub masked_preview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentSecretRef {
    pub env_var: String,
    pub provider: String,
    pub vault_path: String,
    pub configured: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuotasConfig {
    #[serde(default)]
    pub free_llms: Vec<FreeLlmQuotaEntry>,
    #[serde(default)]
    pub kirokli: Option<KiroKliQuotaEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreeLlmQuotaEntry {
    pub id: String,
    pub provider: String,
    #[serde(default = "default_free_llm_type")]
    pub provider_type: String,
    pub model: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub limit_tokens_24h: u64,
    #[serde(default)]
    pub limit_requests_24h: u64,
    #[serde(default)]
    pub used_tokens_24h: u64,
    #[serde(default)]
    pub used_requests_24h: u64,
}

fn default_free_llm_type() -> String {
    "free-llm".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct FreeLlmQuotaView {
    pub id: String,
    pub provider: String,
    pub provider_type: String,
    pub model: String,
    pub display_name: String,
    pub limit_tokens_24h: u64,
    pub limit_requests_24h: u64,
    pub used_tokens_24h: u64,
    pub used_requests_24h: u64,
    pub usage_percent: f64,
    pub remaining_percent: f64,
    pub status: String,
}

impl FreeLlmQuotaEntry {
    pub fn to_view(&self) -> FreeLlmQuotaView {
        let token_pct = if self.limit_tokens_24h > 0 {
            (self.used_tokens_24h as f64 / self.limit_tokens_24h as f64) * 100.0
        } else {
            0.0
        };
        let req_pct = if self.limit_requests_24h > 0 {
            (self.used_requests_24h as f64 / self.limit_requests_24h as f64) * 100.0
        } else {
            0.0
        };
        let usage_percent = token_pct.max(req_pct).clamp(0.0, 100.0);
        let remaining_percent = (100.0 - usage_percent).clamp(0.0, 100.0);
        let status = status_from_remaining(remaining_percent);

        FreeLlmQuotaView {
            id: self.id.clone(),
            provider: self.provider.clone(),
            provider_type: self.provider_type.clone(),
            model: self.model.clone(),
            display_name: if self.display_name.is_empty() {
                self.model.clone()
            } else {
                self.display_name.clone()
            },
            limit_tokens_24h: self.limit_tokens_24h,
            limit_requests_24h: self.limit_requests_24h,
            used_tokens_24h: self.used_tokens_24h,
            used_requests_24h: self.used_requests_24h,
            usage_percent: round1(usage_percent),
            remaining_percent: round1(remaining_percent),
            status,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiroKliQuotaEntry {
    #[serde(default = "default_kirokli")]
    pub provider: String,
    #[serde(default = "default_kirokli")]
    pub provider_type: String,
    #[serde(default = "default_kirokli_display")]
    pub display_name: String,
    #[serde(default)]
    pub quota_5h_tokens: u64,
    #[serde(default)]
    pub quota_24h_tokens: u64,
    #[serde(default)]
    pub used_tokens_5h: u64,
    #[serde(default)]
    pub used_tokens_24h: u64,
    #[serde(default)]
    pub calls_5h: u64,
    #[serde(default)]
    pub calls_24h: u64,
}

fn default_kirokli() -> String {
    "kirokli".to_string()
}

fn default_kirokli_display() -> String {
    "KiroKli Token Quota".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct KiroKliQuotaView {
    pub provider: String,
    pub provider_type: String,
    pub display_name: String,
    pub quota_5h_tokens: u64,
    pub quota_24h_tokens: u64,
    pub used_tokens_5h: u64,
    pub used_tokens_24h: u64,
    pub calls_5h: u64,
    pub calls_24h: u64,
    pub usage_percent_5h: f64,
    pub usage_percent_24h: f64,
    pub remaining_percent: f64,
    pub status: String,
}

impl KiroKliQuotaEntry {
    pub fn to_view(&self) -> KiroKliQuotaView {
        let pct_5h = if self.quota_5h_tokens > 0 {
            ((self.used_tokens_5h as f64 / self.quota_5h_tokens as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let pct_24h = if self.quota_24h_tokens > 0 {
            ((self.used_tokens_24h as f64 / self.quota_24h_tokens as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let remaining_percent = (100.0 - pct_5h.max(pct_24h)).clamp(0.0, 100.0);
        let status = status_from_remaining(remaining_percent);

        KiroKliQuotaView {
            provider: self.provider.clone(),
            provider_type: self.provider_type.clone(),
            display_name: self.display_name.clone(),
            quota_5h_tokens: self.quota_5h_tokens,
            quota_24h_tokens: self.quota_24h_tokens,
            used_tokens_5h: self.used_tokens_5h,
            used_tokens_24h: self.used_tokens_24h,
            calls_5h: self.calls_5h,
            calls_24h: self.calls_24h,
            usage_percent_5h: round1(pct_5h),
            usage_percent_24h: round1(pct_24h),
            remaining_percent: round1(remaining_percent),
            status,
        }
    }
}

fn status_from_remaining(remaining_percent: f64) -> String {
    if remaining_percent <= 0.0 {
        "EXHAUSTED".to_string()
    } else if remaining_percent <= 15.0 {
        "LOW".to_string()
    } else if remaining_percent <= 45.0 {
        "WARNING".to_string()
    } else {
        "OK".to_string()
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[derive(Debug, Clone)]
struct StoredSecret {
    value: String,
    source: String,
    updated_at: String,
}

/// In-memory secret store backed by environment/Vault-mounted secrets with zero-leakage status views.
#[derive(Debug, Clone)]
pub struct SecretVaultStore {
    specs: Vec<ApiSecretSpec>,
    values: HashMap<String, StoredSecret>,
}

impl SecretVaultStore {
    pub fn from_specs(specs: Vec<ApiSecretSpec>, initial_env: HashMap<String, String>) -> Self {
        let now = Utc::now().to_rfc3339();
        let mut values = HashMap::new();
        for spec in &specs {
            if let Some(val) = initial_env.get(&spec.env_var)
                && !val.trim().is_empty()
            {
                values.insert(
                    spec.env_var.clone(),
                    StoredSecret {
                        value: val.trim().to_string(),
                        source: "env".to_string(),
                        updated_at: now.clone(),
                    },
                );
            }
        }
        Self { specs, values }
    }

    pub fn list_statuses(&self) -> Vec<ApiSecretStatus> {
        self.specs
            .iter()
            .map(|spec| {
                if let Some(stored) = self.values.get(&spec.env_var) {
                    ApiSecretStatus {
                        env_var: spec.env_var.clone(),
                        provider: spec.provider.clone(),
                        display_name: if spec.display_name.is_empty() {
                            spec.env_var.clone()
                        } else {
                            spec.display_name.clone()
                        },
                        vault_path: spec.vault_path.clone(),
                        description: spec.description.clone(),
                        configured: true,
                        source: stored.source.clone(),
                        masked_preview: Some(mask_secret(&stored.value)),
                        updated_at: Some(stored.updated_at.clone()),
                    }
                } else {
                    ApiSecretStatus {
                        env_var: spec.env_var.clone(),
                        provider: spec.provider.clone(),
                        display_name: if spec.display_name.is_empty() {
                            spec.env_var.clone()
                        } else {
                            spec.display_name.clone()
                        },
                        vault_path: spec.vault_path.clone(),
                        description: spec.description.clone(),
                        configured: false,
                        source: "unset".to_string(),
                        masked_preview: None,
                        updated_at: None,
                    }
                }
            })
            .collect()
    }

    pub fn set_secret(&mut self, env_var: &str, value: &str) -> Result<ApiSecretStatus, String> {
        let key = env_var.trim().to_uppercase();
        if !is_valid_secret_env_var(&key) {
            return Err(format!(
                "Nom de secret invalide '{env_var}'. Utilisez un nom MAJUSCULE alphanumérique avec underscores (ex: DEEPSIC_API_KEY)."
            ));
        }
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err("La valeur du secret ne peut pas être vide.".to_string());
        }
        if !self.specs.iter().any(|s| s.env_var == key) {
            return Err(format!(
                "Secret non déclaré '{key}'. Secrets autorisés : {}.",
                self.specs
                    .iter()
                    .map(|s| s.env_var.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }

        let now = Utc::now().to_rfc3339();
        self.values.insert(
            key.clone(),
            StoredSecret {
                value: trimmed.to_string(),
                source: "runtime".to_string(),
                updated_at: now,
            },
        );

        self.list_statuses()
            .into_iter()
            .find(|s| s.env_var == key)
            .ok_or_else(|| "Secret introuvable après mise à jour.".to_string())
    }

    /// Returns Vault / env references for agent runtime injection without exposing raw secret values.
    pub fn agent_secret_refs(&self) -> Vec<AgentSecretRef> {
        self.specs
            .iter()
            .map(|spec| AgentSecretRef {
                env_var: spec.env_var.clone(),
                provider: spec.provider.clone(),
                vault_path: spec.vault_path.clone(),
                configured: self.values.contains_key(&spec.env_var),
            })
            .collect()
    }

    /// Server-side only lookup for internal runtime injection (never serialized to HTTP responses).
    pub fn get_runtime_value(&self, env_var: &str) -> Option<&str> {
        self.values.get(env_var).map(|s| s.value.as_str())
    }
}

pub fn mask_secret(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() < 8 {
        return "••••".to_string();
    }
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{suffix}")
}

pub fn is_valid_secret_env_var(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && name.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
}

pub fn validate_harness(h: &HarnessDefinition) -> Result<(), String> {
    let name = h.name.trim();
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(
            "Le nom du harness doit être en minuscules alphanumériques ('-' ou '_' autorisés)."
                .to_string(),
        );
    }
    let repo_url = h.repo_url.trim();
    if !(repo_url.starts_with("https://") || repo_url.starts_with("http://")) {
        return Err("repo_url doit commencer par https:// ou http://.".to_string());
    }
    if h.entrypoint.trim().is_empty() {
        return Err("entrypoint est obligatoire.".to_string());
    }
    Ok(())
}

pub fn load_harness_config(path: Option<&str>) -> (HarnessRegistryConfig, String) {
    if let Some(p) = path.map(str::trim).filter(|s| !s.is_empty())
        && Path::new(p).exists()
        && let Ok(raw) = std::fs::read_to_string(p)
        && let Ok(parsed) = serde_yaml::from_str::<HarnessRegistryConfig>(&raw)
    {
        return (parsed, format!("file:{p}"));
    }

    let fallback = serde_yaml::from_str::<HarnessRegistryConfig>(DEFAULT_HARNESSES_YAML)
        .expect("Embedded config/harnesses.yaml must be valid YAML");
    (fallback, "embedded:config/harnesses.yaml".to_string())
}

#[derive(Debug, Deserialize)]
pub struct UpdateSecretRequest {
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub struct RecordQuotaUsageRequest {
    pub provider_type: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub tokens: u64,
    #[serde(default)]
    pub requests: u64,
}

#[derive(Debug, Deserialize)]
pub struct LaunchAgentRequest {
    pub harness: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub repo: Option<String>,
    pub instruction: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_harnesses_yaml_parses_opencode_kirokli_secrets_and_quotas() {
        let (cfg, source) = load_harness_config(None);
        assert_eq!(source, "embedded:config/harnesses.yaml");
        assert!(cfg.harnesses.iter().any(|h| h.name == "opencode" && h.repo_url == "https://github.com/earendil-works/pi"));
        assert!(cfg.harnesses.iter().any(|h| h.name == "kirokli" && h.repo_url == "https://kiro.dev/fr/cli/"));
        assert!(cfg.secrets.iter().any(|s| s.env_var == "DEEPSIC_API_KEY" && s.vault_path == "secret/togusa/deepsic"));
        assert!(cfg.secrets.iter().any(|s| s.env_var == "MISTRAL_API_KEY" && s.vault_path == "secret/togusa/mistral"));
        assert!(cfg.quotas.free_llms.len() >= 3);
        assert!(cfg.quotas.kirokli.is_some());
    }

    #[test]
    fn secret_store_masks_values_and_never_exposes_plaintext() {
        let (cfg, _) = load_harness_config(None);
        let mut env = HashMap::new();
        env.insert("DEEPSIC_API_KEY".to_string(), "sk-deepsic-super-secret-9876".to_string());
        let mut store = SecretVaultStore::from_specs(cfg.secrets, env);

        let statuses = store.list_statuses();
        let ds = statuses.iter().find(|s| s.env_var == "DEEPSIC_API_KEY").unwrap();
        assert!(ds.configured);
        assert_eq!(ds.masked_preview.as_deref(), Some("••••9876"));
        let serialized = serde_json::to_string(&statuses).unwrap();
        assert!(!serialized.contains("sk-deepsic-super-secret-9876"));

        let updated = store.set_secret("MISTRAL_API_KEY", "msk-live-12345678").unwrap();
        assert!(updated.configured);
        assert_eq!(updated.source, "runtime");
        assert_eq!(updated.masked_preview.as_deref(), Some("••••5678"));
        assert_eq!(store.get_runtime_value("MISTRAL_API_KEY"), Some("msk-live-12345678"));
    }

    #[test]
    fn free_llm_and_kirokli_quota_views_compute_percentages_and_status() {
        let mut free = FreeLlmQuotaEntry {
            id: "puncode/qwen3-coder-free".into(),
            provider: "puncode".into(),
            provider_type: "free-llm".into(),
            model: "qwen3-coder-free".into(),
            display_name: "Qwen3 Coder".into(),
            limit_tokens_24h: 1000,
            limit_requests_24h: 100,
            used_tokens_24h: 600,
            used_requests_24h: 20,
        };
        let view = free.to_view();
        assert_eq!(view.usage_percent, 60.0);
        assert_eq!(view.remaining_percent, 40.0);
        assert_eq!(view.status, "WARNING");

        free.used_tokens_24h = 1000;
        assert_eq!(free.to_view().status, "EXHAUSTED");

        let kiro = KiroKliQuotaEntry {
            provider: "kirokli".into(),
            provider_type: "kirokli".into(),
            display_name: "KiroKli".into(),
            quota_5h_tokens: 1000,
            quota_24h_tokens: 4000,
            used_tokens_5h: 900,
            used_tokens_24h: 1000,
            calls_5h: 12,
            calls_24h: 20,
        };
        let kv = kiro.to_view();
        assert_eq!(kv.usage_percent_5h, 90.0);
        assert_eq!(kv.remaining_percent, 10.0);
        assert_eq!(kv.status, "LOW");
    }

    #[test]
    fn validate_harness_rejects_invalid_inputs() {
        let bad = HarnessDefinition {
            name: "Bad Name!".into(),
            display_name: "".into(),
            repo_url: "ftp://example.com".into(),
            entrypoint: "".into(),
            description: "".into(),
            agent_id: "".into(),
            supported_providers: vec![],
            default_model: "".into(),
            enabled: true,
        };
        assert!(validate_harness(&bad).is_err());
    }
}
