use crate::domain::pr::Label;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSummary {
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
    pub priority: String,
    pub status: String,
    pub issue_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueListResponse {
    pub total_count: u64,
    pub issues: Vec<IssueSummary>,
    pub owner: String,
    pub has_amaraki_key: bool,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueComment {
    pub user: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlanEstimate {
    pub time: String,
    pub tokens: String,
    pub available: String,
    pub capacity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueDetails {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub url: String,
    pub state: String,
    pub author: String,
    pub labels: Vec<Label>,
    pub plan_estimate: Option<PlanEstimate>,
    pub comments: Vec<IssueComment>,
}

pub fn extract_label_prefix(labels: &[Label], prefix: &str) -> String {
    labels
        .iter()
        .find_map(|l| l.name.strip_prefix(prefix).map(ToString::to_string))
        .unwrap_or_default()
}

pub fn priority_rank(priority: &str) -> u8 {
    match priority {
        "P0" => 0,
        "P1" => 1,
        "P2" => 2,
        "P3" => 3,
        _ => 9,
    }
}

pub fn status_rank(status: &str) -> u8 {
    match status {
        "ready" => 0,
        "in-progress" => 1,
        "needs-triage" => 2,
        "blocked" => 3,
        _ => 4,
    }
}

/// Parses the latest `<!-- AMARAKI_PLAN: time=... | tokens=... | available=... | capacity=... -->` marker.
pub fn parse_plan_estimate(comments: &[IssueComment]) -> Option<PlanEstimate> {
    for comment in comments.iter().rev() {
        if let Some(estimate) = parse_plan_from_text(&comment.body) {
            return Some(estimate);
        }
    }
    None
}

fn parse_plan_from_text(text: &str) -> Option<PlanEstimate> {
    let lower = text.to_ascii_lowercase();
    let start_idx = lower.find("<!--")?;
    let mut search_from = start_idx;

    while let Some(rel_open) = lower[search_from..].find("<!--") {
        let open = search_from + rel_open;
        let after_open = open + 4;
        let Some(rel_close) = lower[after_open..].find("-->") else {
            break;
        };
        let close = after_open + rel_close;
        let inner = text[after_open..close].trim();
        let inner_lower = inner.to_ascii_lowercase();

        if inner_lower.starts_with("amaraki_plan:") {
            let payload = inner["amaraki_plan:".len()..].trim();
            let mut estimate = PlanEstimate {
                time: String::new(),
                tokens: String::new(),
                available: String::new(),
                capacity: String::new(),
            };
            for part in payload.split('|') {
                if let Some((k, v)) = part.split_once('=') {
                    match k.trim().to_ascii_lowercase().as_str() {
                        "time" => estimate.time = v.trim().to_string(),
                        "tokens" => estimate.tokens = v.trim().to_string(),
                        "available" => estimate.available = v.trim().to_string(),
                        "capacity" => estimate.capacity = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
            return Some(estimate);
        }
        search_from = close + 3;
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIssueRequest {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub labels: Vec<String>,
    pub repo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedIssueResponse {
    pub number: u64,
    pub title: String,
    pub html_url: String,
    pub repo: String,
    pub state: String,
    pub labels: Vec<String>,
    pub created_by: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCreateIssue {
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
}

pub fn parse_repo_slug(slug: &str) -> Result<(String, String), String> {
    let trimmed = slug.trim();
    let Some((owner, repo)) = trimmed.split_once('/') else {
        return Err(format!("Format de dépôt invalide '{trimmed}' (attendu: owner/repo)."));
    };
    let owner = owner.trim();
    let repo = repo.trim();
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !valid_part(owner) || !valid_part(repo) || repo.contains('/') {
        return Err(format!("Format de dépôt invalide '{trimmed}' (attendu: owner/repo)."));
    }
    Ok((owner.to_string(), repo.to_string()))
}

pub fn validate_create_issue_request(req: &CreateIssueRequest) -> Result<ValidatedCreateIssue, String> {
    let title = req.title.trim().to_string();
    if title.is_empty() {
        return Err("Le titre de l'issue est obligatoire.".to_string());
    }
    if title.chars().count() > 256 {
        return Err("Le titre de l'issue ne peut pas dépasser 256 caractères.".to_string());
    }
    let body = req.body.trim().to_string();
    if body.chars().count() > 65_536 {
        return Err("La description de l'issue dépasse la limite autorisée (65536 caractères).".to_string());
    }
    let mut labels = Vec::new();
    for raw in &req.labels {
        let lbl = raw.trim();
        if lbl.is_empty() {
            continue;
        }
        if lbl.chars().count() > 50 {
            return Err(format!("Label trop long (max 50 caractères) : '{lbl}'."));
        }
        if !labels.iter().any(|existing: &String| existing.eq_ignore_ascii_case(lbl)) {
            labels.push(lbl.to_string());
        }
        if labels.len() > 20 {
            return Err("Nombre maximum de labels dépassé (max 20).".to_string());
        }
    }
    Ok(ValidatedCreateIssue {
        title,
        body,
        labels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_latest_amaraki_plan_marker() {
        let comments = vec![
            IssueComment {
                user: "bot".into(),
                body: "<!-- AMARAKI_PLAN: time=2h | tokens=50k | available=200k | capacity=high -->".into(),
                created_at: "2026-12-01T10:00:00Z".into(),
            },
            IssueComment {
                user: "bot".into(),
                body: "Updated:\n<!-- amaraki_plan: time=45m | tokens=18k | available=500k | capacity=OK -->".into(),
                created_at: "2026-12-02T10:00:00Z".into(),
            },
        ];

        let plan = parse_plan_estimate(&comments).expect("plan should parse");
        assert_eq!(plan.time, "45m");
        assert_eq!(plan.tokens, "18k");
        assert_eq!(plan.available, "500k");
        assert_eq!(plan.capacity, "OK");
    }

    #[test]
    fn validates_create_issue_request_and_repo_slug() {
        let (owner, repo) = parse_repo_slug("JZacharie/togusa-cedric-review").unwrap();
        assert_eq!(owner, "JZacharie");
        assert_eq!(repo, "togusa-cedric-review");
        assert!(parse_repo_slug("invalid-slug").is_err());

        let valid = validate_create_issue_request(&CreateIssueRequest {
            title: "  Bug UX drawer  ".into(),
            body: "Détails du bug".into(),
            labels: vec!["bug".into(), "UX".into(), "ux".into(), " ".into()],
            repo: None,
        })
        .unwrap();
        assert_eq!(valid.title, "Bug UX drawer");
        assert_eq!(valid.labels, vec!["bug", "UX"]);

        let empty = validate_create_issue_request(&CreateIssueRequest {
            title: "   ".into(),
            body: String::new(),
            labels: vec![],
            repo: None,
        });
        assert!(empty.is_err());
    }
}
