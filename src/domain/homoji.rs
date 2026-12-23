use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_DESCRIPTION_LEN: usize = 2000;
pub const MAX_REVIEWERS: usize = 10;
pub const MAX_AUDIT_ENTRIES: usize = 200;
pub const MAX_TRACKED_PRS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HomojiAsset {
    pub id: String,
    pub name: String,
    pub shortcode: String,
    pub glyph: String,
    pub category: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_version")]
    pub version: String,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomojiCatalogResponse {
    pub total: usize,
    pub categories: Vec<String>,
    pub default_target_repo: String,
    pub base_branch: String,
    pub items: Vec<HomojiAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateHomojiPrRequest {
    pub homoji_id: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub reviewers: Vec<String>,
    #[serde(default)]
    pub target_repo: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HomojiPrStatus {
    Open,
    Merged,
    Closed,
}

impl HomojiPrStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomojiPrRecord {
    pub pr_number: u64,
    pub pr_url: String,
    pub owner: String,
    pub repo: String,
    pub branch: String,
    pub asset_path: String,
    pub homoji_id: String,
    pub homoji_name: String,
    pub homoji_glyph: String,
    pub homoji_shortcode: String,
    pub description: Option<String>,
    pub reviewers: Vec<String>,
    pub reviewer_warning: Option<String>,
    pub status: HomojiPrStatus,
    pub actor: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomojiAuditEntry {
    pub timestamp: String,
    pub action: String,
    pub actor: String,
    pub homoji_id: String,
    pub target_repo: String,
    pub pr_number: Option<u64>,
    pub pr_url: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HomojiPrCreationParams {
    pub base_branch: String,
    pub branch_name: String,
    pub asset_path: String,
    pub commit_message: String,
    pub asset_content: String,
    pub pr_title: String,
    pub pr_body: String,
    pub reviewers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedPrInfo {
    pub pr_number: u64,
    pub pr_url: String,
    pub status: HomojiPrStatus,
    pub reviewer_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrStatusInfo {
    pub pr_number: u64,
    pub pr_url: String,
    pub status: HomojiPrStatus,
    pub title: String,
    pub updated_at: String,
}

#[derive(Debug, Default)]
pub struct HomojiMetrics {
    pub created_total: AtomicU64,
    pub failed_total: AtomicU64,
    pub reviewer_warnings_total: AtomicU64,
}

impl HomojiMetrics {
    pub fn inc_created(&self) {
        self.created_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_failed(&self) {
        self.failed_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_reviewer_warning(&self) {
        self.reviewer_warnings_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn render_prometheus(&self) -> String {
        let created = self.created_total.load(Ordering::Relaxed);
        let failed = self.failed_total.load(Ordering::Relaxed);
        let warnings = self.reviewer_warnings_total.load(Ordering::Relaxed);
        format!(
            "# HELP homoji_pr_created_total Total number of homoji pull requests created.\n\
             # TYPE homoji_pr_created_total counter\n\
             homoji_pr_created_total {created}\n\
             # HELP homoji_pr_failed_total Total number of failed homoji pull request attempts.\n\
             # TYPE homoji_pr_failed_total counter\n\
             homoji_pr_failed_total {failed}\n\
             # HELP homoji_pr_reviewer_warnings_total Total number of non-fatal reviewer assignment warnings.\n\
             # TYPE homoji_pr_reviewer_warnings_total counter\n\
             homoji_pr_reviewer_warnings_total {warnings}\n"
        )
    }
}

pub fn load_catalog(custom_path: Option<&str>) -> Vec<HomojiAsset> {
    if let Some(path) = custom_path.map(str::trim).filter(|s| !s.is_empty())
        && Path::new(path).exists()
    {
        match std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<HomojiAsset>>(&raw).ok())
        {
            Some(items) if !items.is_empty() => return items,
            _ => tracing::warn!(path = %path, "failed to load custom homoji catalog, falling back to built-in catalog"),
        }
    }
    builtin_catalog()
}

pub fn builtin_catalog() -> Vec<HomojiAsset> {
    vec![
        HomojiAsset {
            id: "section9-shield".into(),
            name: "Section 9 Shield".into(),
            shortcode: ":section9:".into(),
            glyph: "🛡️".into(),
            category: "security".into(),
            description: "Hardened security fix, RBAC tightening, or secret guard approval.".into(),
            tags: vec!["security".into(), "rbac".into(), "audit".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "tachikoma-deploy".into(),
            name: "Tachikoma Deploy".into(),
            shortcode: ":tachikoma:".into(),
            glyph: "🤖".into(),
            category: "ops".into(),
            description: "Autonomous agent delivery or Kubernetes rollout verified in QA.".into(),
            tags: vec!["agent".into(), "k8s".into(), "deploy".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "kusanagi-eye".into(),
            name: "Kusanagi Eye".into(),
            shortcode: ":kusanagi-eye:".into(),
            glyph: "👁️".into(),
            category: "observability".into(),
            description: "Observability, OpenTelemetry tracing, or dashboard telemetry update.".into(),
            tags: vec!["otel".into(), "metrics".into(), "grafana".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "batou-muscle".into(),
            name: "Batou Muscle".into(),
            shortcode: ":batou:".into(),
            glyph: "💪".into(),
            category: "workflow".into(),
            description: "Heavy refactor, resilience hardening, or performance boost.".into(),
            tags: vec!["refactor".into(), "perf".into(), "resilience".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "togusa-badge".into(),
            name: "Togusa Badge".into(),
            shortcode: ":togusa:".into(),
            glyph: "🎯".into(),
            category: "workflow".into(),
            description: "Targeted single-issue PR ready for human review.".into(),
            tags: vec!["review".into(), "pr".into(), "cockpit".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "ishikawa-radar".into(),
            name: "Ishikawa Radar".into(),
            shortcode: ":ishikawa:".into(),
            glyph: "📡".into(),
            category: "observability".into(),
            description: "Root cause investigation, alert tuning, or incident signal.".into(),
            tags: vec!["alerts".into(), "debug".into(), "logs".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "aramaki-stamp".into(),
            name: "Aramaki Stamp".into(),
            shortcode: ":aramaki:".into(),
            glyph: "✅".into(),
            category: "workflow".into(),
            description: "Production promotion sign-off and governance approval.".into(),
            tags: vec!["approval".into(), "release".into(), "governance".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "hotfix-flame".into(),
            name: "Hotfix Flame".into(),
            shortcode: ":hotfix:".into(),
            glyph: "🔥".into(),
            category: "ops".into(),
            description: "Urgent P0 production hotfix or rollback mitigation.".into(),
            tags: vec!["p0".into(), "hotfix".into(), "incident".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "release-rocket".into(),
            name: "Release Rocket".into(),
            shortcode: ":release:".into(),
            glyph: "🚀".into(),
            category: "ops".into(),
            description: "Feature shipped end-to-end across backend, UI, and infra.".into(),
            tags: vec!["release".into(), "ship".into(), "feature".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "qa-verified".into(),
            name: "QA Verified".into(),
            shortcode: ":qa-ok:".into(),
            glyph: "🧪".into(),
            category: "quality".into(),
            description: "Validated in amaraki-qa with clean logs and zero errors.".into(),
            tags: vec!["qa".into(), "tests".into(), "e2e".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "doc-scroll".into(),
            name: "Doc Scroll".into(),
            shortcode: ":doc:".into(),
            glyph: "📜".into(),
            category: "quality".into(),
            description: "Runbook, ADR, or developer documentation update.".into(),
            tags: vec!["docs".into(), "runbook".into(), "adr".into()],
            version: "1.0.0".into(),
        },
        HomojiAsset {
            id: "secret-lock".into(),
            name: "Secret Lock".into(),
            shortcode: ":vault-lock:".into(),
            glyph: "🔒".into(),
            category: "security".into(),
            description: "Vault/OpenBao secret hygiene or credential rotation.".into(),
            tags: vec!["vault".into(), "secrets".into(), "security".into()],
            version: "1.0.0".into(),
        },
    ]
}

pub fn filter_catalog(
    items: &[HomojiAsset],
    query: Option<&str>,
    category: Option<&str>,
) -> Vec<HomojiAsset> {
    let q = query.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let cat = category
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");

    items
        .iter()
        .filter(|item| {
            if let Some(ref c) = cat
                && item.category.to_lowercase() != *c
            {
                return false;
            }
            if let Some(ref needle) = q {
                let haystack_match = item.id.to_lowercase().contains(needle)
                    || item.name.to_lowercase().contains(needle)
                    || item.shortcode.to_lowercase().contains(needle)
                    || item.description.to_lowercase().contains(needle)
                    || item.category.to_lowercase().contains(needle)
                    || item.tags.iter().any(|t| t.to_lowercase().contains(needle));
                if !haystack_match {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect()
}

pub fn catalog_categories(items: &[HomojiAsset]) -> Vec<String> {
    let mut set: Vec<String> = items
        .iter()
        .map(|i| i.category.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    set.sort();
    set
}

pub fn validate_homoji_id(id: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("L'identifiant homoji est invalide (1 à 64 caractères).".to_string());
    }
    let mut chars = trimmed.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !first_ok || !rest_ok {
        return Err(
            "L'identifiant homoji doit contenir uniquement des lettres minuscules, chiffres, '-' ou '_'.".to_string(),
        );
    }
    Ok(trimmed.to_string())
}

pub fn validate_reviewers(raw: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for entry in raw {
        let login = entry.trim().trim_start_matches('@');
        if login.is_empty() {
            continue;
        }
        if login.len() > 39
            || login.starts_with('-')
            || login.ends_with('-')
            || !login
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(format!("Nom de reviewer GitHub invalide : '{login}'."));
        }
        let key = login.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(login.to_string());
        }
        if out.len() > MAX_REVIEWERS {
            return Err(format!("Maximum {MAX_REVIEWERS} reviewers autorisés."));
        }
    }
    Ok(out)
}

pub fn validate_description(raw: Option<&str>) -> Result<Option<String>, String> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(desc) if desc.chars().count() > MAX_DESCRIPTION_LEN => Err(format!(
            "Description trop longue (max {MAX_DESCRIPTION_LEN} caractères)."
        )),
        Some(desc) => Ok(Some(desc.to_string())),
    }
}

pub fn parse_target_repo(raw: Option<&str>, default_target: &str, default_owner: &str) -> Result<(String, String), String> {
    let candidate = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_target);

    let (owner, repo) = if let Some((o, r)) = candidate.split_once('/') {
        if r.contains('/') {
            return Err(format!("Dépôt cible invalide : '{candidate}'."));
        }
        (o.trim(), r.trim())
    } else {
        (default_owner.trim(), candidate)
    };

    if !is_safe_github_segment(owner) || !is_safe_github_segment(repo) {
        return Err(format!(
            "Dépôt cible invalide : '{candidate}'. Format attendu : owner/repo."
        ));
    }

    Ok((owner.to_string(), repo.to_string()))
}

fn is_safe_github_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg.len() <= 100
        && !seg.contains("..")
        && seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

pub fn build_branch_name(homoji_id: &str) -> String {
    let ts = Utc::now().format("%Y%m%d%H%M%S");
    format!("feat/homoji-{homoji_id}-{ts}")
}

pub fn build_asset_manifest(
    asset: &HomojiAsset,
    description: Option<&str>,
    actor: &str,
) -> Result<String, serde_json::Error> {
    let payload = serde_json::json!({
        "id": asset.id,
        "name": asset.name,
        "shortcode": asset.shortcode,
        "glyph": asset.glyph,
        "category": asset.category,
        "description": description.unwrap_or(&asset.description),
        "tags": asset.tags,
        "version": asset.version,
        "updatedBy": actor,
        "updatedAt": Utc::now().to_rfc3339(),
    });
    serde_json::to_string_pretty(&payload)
}

pub fn build_pr_body(
    asset: &HomojiAsset,
    description: Option<&str>,
    asset_path: &str,
    actor: &str,
) -> String {
    let desc_block = description
        .map(|d| format!("\n## Description\n{d}\n"))
        .unwrap_or_default();
    let tags = if asset.tags.is_empty() {
        "-".to_string()
    } else {
        asset.tags.join(", ")
    };
    format!(
        "## Homoji Asset Proposal\n\n\
         | Field | Value |\n\
         | --- | --- |\n\
         | Preview | {glyph} |\n\
         | Name | **{name}** |\n\
         | ID | `{id}` |\n\
         | Shortcode | `{shortcode}` |\n\
         | Category | `{category}` |\n\
         | Version | `{version}` |\n\
         | Tags | {tags} |\n\
         | Asset Path | `{asset_path}` |\n\
         | Proposed by | `{actor}` |\n\
         {desc_block}\n\
         ---\n\
         _Created via Togusa Web Homoji PR Tool._\n",
        glyph = asset.glyph,
        name = asset.name,
        id = asset.id,
        shortcode = asset.shortcode,
        category = asset.category,
        version = asset.version,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_homoji_id() {
        assert_eq!(validate_homoji_id("section9-shield").unwrap(), "section9-shield");
        assert!(validate_homoji_id("").is_err());
        assert!(validate_homoji_id("INVALID").is_err());
        assert!(validate_homoji_id("../etc/passwd").is_err());
    }

    #[test]
    fn validates_and_deduplicates_reviewers() {
        let input = vec!["@JZacharie".into(), "jzacharie".into(), "alice-dev".into(), "  ".into()];
        let out = validate_reviewers(&input).unwrap();
        assert_eq!(out, vec!["JZacharie", "alice-dev"]);
        assert!(validate_reviewers(&["-bad".into()]).is_err());
        assert!(validate_reviewers(&["bad/name".into()]).is_err());
    }

    #[test]
    fn parses_target_repo_with_defaults_and_safety() {
        let (o, r) = parse_target_repo(None, "JZacharie/Togusa", "JZacharie").unwrap();
        assert_eq!((o.as_str(), r.as_str()), ("JZacharie", "Togusa"));

        let (o, r) = parse_target_repo(Some("jo3"), "JZacharie/Togusa", "JZacharie").unwrap();
        assert_eq!((o.as_str(), r.as_str()), ("JZacharie", "jo3"));

        let (o, r) = parse_target_repo(Some("org/repo"), "JZacharie/Togusa", "JZacharie").unwrap();
        assert_eq!((o.as_str(), r.as_str()), ("org", "repo"));

        assert!(parse_target_repo(Some("../evil"), "JZacharie/Togusa", "JZacharie").is_err());
        assert!(parse_target_repo(Some("a/b/c"), "JZacharie/Togusa", "JZacharie").is_err());
    }

    #[test]
    fn filters_catalog_by_query_and_category() {
        let catalog = builtin_catalog();
        let sec = filter_catalog(&catalog, None, Some("security"));
        assert!(!sec.is_empty());
        assert!(sec.iter().all(|i| i.category == "security"));

        let found = filter_catalog(&catalog, Some("tachikoma"), None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "tachikoma-deploy");
    }

    #[test]
    fn builds_branch_manifest_and_pr_body() {
        let asset = &builtin_catalog()[0];
        let branch = build_branch_name(&asset.id);
        assert!(branch.starts_with("feat/homoji-section9-shield-"));

        let manifest = build_asset_manifest(asset, Some("Custom note"), "alice").unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        assert_eq!(parsed["id"], asset.id);
        assert_eq!(parsed["description"], "Custom note");
        assert_eq!(parsed["updatedBy"], "alice");

        let body = build_pr_body(asset, Some("Custom note"), "assets/homoji/section9-shield.json", "alice");
        assert!(body.contains("Custom note"));
        assert!(body.contains(&asset.shortcode));
    }
}
