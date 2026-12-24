use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestSummary {
    pub id: u64,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub owner: String,
    pub repo: String,
    pub name_with_owner: String,
    pub author: String,
    pub author_avatar: String,
    pub is_bot: bool,
    pub is_draft: bool,
    pub labels: Vec<Label>,
    pub created_at: String,
    pub updated_at: String,
    pub comments: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestListResponse {
    pub total_count: u64,
    pub prs: Vec<PullRequestSummary>,
    pub owner: String,
    pub has_server_token: bool,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrFile {
    pub filename: String,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrReview {
    pub user: String,
    pub state: String,
    pub submitted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrCheck {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDetails {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub url: String,
    pub state: String,
    pub draft: bool,
    pub mergeable: Option<bool>,
    pub mergeable_state: Option<String>,
    pub head_ref: Option<String>,
    pub base_ref: Option<String>,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub commits: u64,
    pub author: String,
    pub files: Vec<PrFile>,
    pub reviews: Vec<PrReview>,
    pub checks: Vec<PrCheck>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ApproveRequest {
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct MergeRequest {
    pub merge_method: Option<String>,
}

impl MergeRequest {
    pub fn normalized_method(&self) -> &'static str {
        match self.merge_method.as_deref() {
            Some("merge") => "merge",
            Some("rebase") => "rebase",
            _ => "squash",
        }
    }
}

pub fn is_bot_login(login: &str, user_type: Option<&str>) -> bool {
    user_type == Some("Bot")
        || login.ends_with("[bot]")
        || login.eq_ignore_ascii_case("renovate")
        || login.eq_ignore_ascii_case("dependabot")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewPolicy {
    AutoLowRisk,
    HumanUatRequired,
    StrictSecurityReview,
}

pub fn evaluate_review_policy(details: &PullRequestDetails) -> ReviewPolicy {
    let sensitive_path = details.files.iter().any(|f| {
        let lower = f.filename.to_ascii_lowercase();
        lower.contains("helm")
            || lower.contains("k8s")
            || lower.contains("terraform")
            || lower.contains("rbac")
            || lower.contains("secret")
            || lower.contains("auth")
            || lower.contains("security")
            || lower.contains("migration")
    });
    if sensitive_path {
        return ReviewPolicy::StrictSecurityReview;
    }

    let docs_only = !details.files.is_empty()
        && details.files.iter().all(|f| {
            let lower = f.filename.to_ascii_lowercase();
            lower.ends_with(".md") || lower.starts_with("docs/")
        });
    if docs_only && details.additions + details.deletions < 120 {
        return ReviewPolicy::AutoLowRisk;
    }

    ReviewPolicy::HumanUatRequired
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitGateStatus {
    pub all_passed: bool,
    pub total_checks: usize,
    pub passed_checks: usize,
    pub failing_checks: Vec<String>,
    pub pending_checks: Vec<String>,
}

pub fn evaluate_sit_checks(checks: &[PrCheck]) -> SitGateStatus {
    let mut passed_checks = 0usize;
    let mut failing_checks = Vec::new();
    let mut pending_checks = Vec::new();

    for check in checks {
        match check.conclusion.as_deref() {
            Some("success") => {
                passed_checks += 1;
            }
            Some("neutral") | Some("skipped") => {
                passed_checks += 1;
            }
            Some(other) => {
                failing_checks.push(format!("{} ({other})", check.name));
            }
            None => {
                pending_checks.push(format!("{} ({})", check.name, check.status));
            }
        }
    }

    let all_passed = !checks.is_empty() && failing_checks.is_empty() && pending_checks.is_empty();
    SitGateStatus {
        all_passed,
        total_checks: checks.len(),
        passed_checks,
        failing_checks,
        pending_checks,
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UatApprovalRequest {
    #[serde(default)]
    pub approved_by: String,
    #[serde(default)]
    pub ux_notes: String,
    pub timestamp: Option<String>,
    pub actor_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UatApprovalRecord {
    pub pr_id: String,
    pub approved_by: String,
    pub ux_notes: String,
    pub timestamp: String,
    pub review_policy: ReviewPolicy,
    pub sit_passed: bool,
    pub checks_count: usize,
}

pub fn is_agent_actor(approved_by: &str, actor_type: Option<&str>) -> bool {
    if let Some(kind) = actor_type.map(|s| s.trim().to_ascii_lowercase())
        && matches!(kind.as_str(), "agent" | "bot" | "automation" | "ai")
    {
        return true;
    }
    let lower = approved_by.trim().to_ascii_lowercase();
    is_bot_login(approved_by, None)
        || lower.starts_with("agent-")
        || lower.starts_with("antigravity-")
        || lower.starts_with("opencode-")
        || lower == "amaraki"
        || lower == "togusa"
}

pub fn parse_pr_id(pr_id: &str) -> Option<(String, String, u64)> {
    let trimmed = pr_id.trim();
    if let Some((owner_repo, num_str)) = trimmed.split_once('#') {
        let (owner, repo) = owner_repo.split_once('/')?;
        let number = num_str.parse::<u64>().ok()?;
        if !owner.is_empty() && !repo.is_empty() && number > 0 {
            return Some((owner.to_string(), repo.to_string(), number));
        }
    }
    let parts: Vec<&str> = trimmed.split("--").collect();
    if parts.len() == 3 {
        let number = parts[2].parse::<u64>().ok()?;
        if !parts[0].is_empty() && !parts[1].is_empty() && number > 0 {
            return Some((parts[0].to_string(), parts[1].to_string(), number));
        }
    }
    let slash_parts: Vec<&str> = trimmed.split('/').collect();
    if slash_parts.len() == 3 {
        let number = slash_parts[2].parse::<u64>().ok()?;
        if !slash_parts[0].is_empty() && !slash_parts[1].is_empty() && number > 0 {
            return Some((
                slash_parts[0].to_string(),
                slash_parts[1].to_string(),
                number,
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bots() {
        assert!(is_bot_login("renovate[bot]", Some("Bot")));
        assert!(is_bot_login("dependabot", Some("User")));
        assert!(!is_bot_login("JZacharie", Some("User")));
    }

    #[test]
    fn normalizes_merge_method() {
        assert_eq!(MergeRequest { merge_method: None }.normalized_method(), "squash");
        assert_eq!(
            MergeRequest {
                merge_method: Some("rebase".into())
            }
            .normalized_method(),
            "rebase"
        );
        assert_eq!(
            MergeRequest {
                merge_method: Some("invalid".into())
            }
            .normalized_method(),
            "squash"
        );
    }
}
