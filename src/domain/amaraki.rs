use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ALLOWED_AGENTS: &[&str] = &[
    "agent-ishikawa",
    "antigravity-pr-updater",
    "antigravity-dev",
    "agent-dev-frontend",
    "agent-dev-backend",
    "opencode-cluster-remediator",
    "agent-openobserve-planner-opencode",
    "opencode-pi",
    "kirokli-agent",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureRequest {
    pub description: String,
    #[serde(default)]
    pub target_repo: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default = "default_true")]
    pub auto_plan: bool,
}

fn default_priority() -> String {
    "Auto".to_string()
}

fn default_true() -> bool {
    true
}

impl FeatureRequest {
    pub fn normalized_priority(&self) -> &str {
        match self.priority.as_str() {
            "P0" | "P1" | "P2" | "P3" => self.priority.as_str(),
            _ => "Auto",
        }
    }

    pub fn build_instruction(&self) -> String {
        let trimmed = self.description.trim();
        let bounded: String = if trimmed.chars().count() > 2400 {
            let prefix: String = trimmed.chars().take(2397).collect();
            format!("{prefix}...")
        } else {
            trimmed.to_string()
        };

        let target_repo = self.target_repo.trim();
        let priority = self.normalized_priority();

        let repo_line = if target_repo.is_empty() {
            "Identifie automatiquement le ou les bons dépôts GitHub dans l'organisation JZacharie (via gh repo list, codebase-memory-mcp, ~/workspace/jo3 et ~/workspace/wiki).".to_string()
        } else {
            format!(
                "Dépôt cible suggéré : JZacharie/{target_repo} (vérifie tout de même si d'autres dépôts sont impactés)."
            )
        };

        let priority_line = if priority == "Auto" {
            "Détermine la priorité adaptée (priority/P0 à priority/P3) selon l'impact réel et les dépendances.".to_string()
        } else {
            format!("Priorité souhaitée par Joseph : priority/{priority}.")
        };

        let plan_line = if self.auto_plan {
            "3) Planifie immédiatement chaque issue créée : estime durée et tokens, vérifie le quota disponible dans OpenObserve, publie <!-- AMARAKI_PLAN: time=... | tokens=... | available=... | capacity=... --> en commentaire de chaque issue et mets à jour ~/workspace/wiki/roadmap/backlog-priorities.md."
        } else {
            "3) Mets à jour ~/workspace/wiki/roadmap/backlog-priorities.md avec les issues créées."
        };

        [
            "NOUVEAU BESOIN / FONCTIONNALITÉ À TRANSFORMER EN ISSUES GITHUB PLANIFIÉES :".to_string(),
            format!("« {bounded} »"),
            repo_line,
            priority_line,
            "Actions obligatoires :".to_string(),
            "1) Découpe ce besoin en une ou plusieurs issues claires et actionnables dans les bons dépôts (gh issue create --repo JZacharie/<repo>) avec contexte, spécification technique, critères d'acceptation et liens inter-dépôts (Blocks / Blocked by) si plusieurs repos sont concernés.".to_string(),
            "2) Applique les labels normalisés (priority/*, type/feat ou type/infra, et status/ready pour les issues directement exécutables ou status/blocked si dépendantes).".to_string(),
            plan_line.to_string(),
            "4) Publie un compte-rendu dans Slack #ai avec la liste et les URLs de toutes les issues créées.".to_string(),
        ]
        .join("\n")
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct LaunchIssueRequest {
    pub agent: Option<String>,
    pub title: Option<String>,
    pub harness: Option<String>,
    pub model: Option<String>,
}

impl LaunchIssueRequest {
    pub fn resolved_agent(&self) -> &'static str {
        match self.agent.as_deref() {
            Some(candidate) => ALLOWED_AGENTS
                .iter()
                .copied()
                .find(|&allowed| allowed == candidate)
                .unwrap_or("agent-ishikawa"),
            None => "agent-ishikawa",
        }
    }

    pub fn resolved_pr_agent(&self) -> &'static str {
        match self.agent.as_deref() {
            Some(candidate) => ALLOWED_AGENTS
                .iter()
                .copied()
                .find(|&allowed| allowed == candidate)
                .unwrap_or("antigravity-pr-updater"),
            None => "antigravity-pr-updater",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AmarakiTriggerPayload {
    pub agent: String,
    pub instruction: String,
    pub context: Value,
}

pub const ALLOWED_SENSITIVITIES: &[&str] = &["public", "standard", "sensitive", "confidential"];

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BmadLaunchRequest {
    pub mission_id: Option<String>,
    pub competency: Option<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    pub sensitivity: Option<String>,
    #[serde(default)]
    pub acl_scope: Vec<String>,
    pub budget_cap_eur: Option<f64>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    pub title: Option<String>,
    pub repo: Option<String>,
    pub spec_markdown: Option<String>,
    pub body: Option<String>,
    pub issue_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionContractPayload {
    pub mission_id: String,
    pub interview_id: String,
    pub competency: String,
    pub skills: Vec<String>,
    pub sensitivity: String,
    pub acl_scope: Vec<String>,
    pub budget_cap_eur: f64,
    pub acceptance_criteria: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec_markdown: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue_url: Option<String>,
}

fn is_valid_version_pinned_skill(skill: &str) -> bool {
    let trimmed = skill.trim();
    let Some((name, ver)) = trimmed.split_once('@') else {
        return false;
    };
    !name.trim().is_empty() && !ver.trim().is_empty() && ver.contains('.')
}

pub fn extract_acceptance_criteria_from_markdown(md: &str) -> Vec<String> {
    md.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("- [ ] ")
                .or_else(|| trimmed.strip_prefix("- [x] "))
                .or_else(|| trimmed.strip_prefix("- [X] "))
                .or_else(|| trimmed.strip_prefix("* [ ] "))
            {
                let item = rest.trim();
                if !item.is_empty() {
                    return Some(item.to_string());
                }
            }
            None
        })
        .collect()
}

impl BmadLaunchRequest {
    pub fn into_contract(self, interview_id: &str) -> Result<MissionContractPayload, String> {
        let interview_id = interview_id.trim();
        if interview_id.is_empty() {
            return Err("interview_id est obligatoire.".to_string());
        }

        let mission_id = self
            .mission_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                let date = chrono::Utc::now().format("%Y%m%d").to_string();
                let short: String = interview_id
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .take(24)
                    .collect();
                if short.is_empty() {
                    format!("m-{date}-bmad")
                } else {
                    format!("m-{date}-{short}")
                }
            });

        let competency = self
            .competency
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("software-engineer")
            .to_string();

        let skills = if self.skills.is_empty() {
            vec!["mcp-git@1.2.0".to_string()]
        } else {
            self.skills
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };

        for skill in &skills {
            if !is_valid_version_pinned_skill(skill) {
                return Err(format!(
                    "Le skill '{skill}' doit être épinglé par version (format name@semver)."
                ));
            }
        }

        let sensitivity = self
            .sensitivity
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .unwrap_or_else(|| "standard".to_string());

        if !ALLOWED_SENSITIVITIES.contains(&sensitivity.as_str()) {
            return Err(format!(
                "Sensibilité invalide '{sensitivity}'. Valeurs autorisées : {}.",
                ALLOWED_SENSITIVITIES.join(", ")
            ));
        }

        let acl_scope = if self.acl_scope.is_empty() {
            match sensitivity.as_str() {
                "confidential" => vec!["confidential".into(), "sensitive".into(), "standard".into()],
                "sensitive" => vec!["sensitive".into(), "standard".into()],
                "public" => vec!["public".into()],
                _ => vec!["standard".into()],
            }
        } else {
            self.acl_scope
                .into_iter()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        };

        let budget_cap_eur = self.budget_cap_eur.unwrap_or(0.50);
        if !budget_cap_eur.is_finite() || budget_cap_eur <= 0.0 {
            return Err("budget_cap_eur doit être un nombre strictement positif.".to_string());
        }

        let spec_markdown = self
            .spec_markdown
            .or(self.body)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let mut acceptance_criteria: Vec<String> = self
            .acceptance_criteria
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        if acceptance_criteria.is_empty()
            && let Some(ref md) = spec_markdown
        {
            acceptance_criteria = extract_acceptance_criteria_from_markdown(md);
        }

        if acceptance_criteria.is_empty() {
            return Err(
                "acceptance_criteria est obligatoire (au moins un critère d'acceptation)."
                    .to_string(),
            );
        }

        Ok(MissionContractPayload {
            mission_id,
            interview_id: interview_id.to_string(),
            competency,
            skills,
            sensitivity,
            acl_scope,
            budget_cap_eur,
            acceptance_criteria,
            title: self.title.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            repo: self.repo.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            spec_markdown,
            issue_url: self
                .issue_url
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_agent_allows_openobserve_planner_opencode() {
        let req = LaunchIssueRequest {
            agent: Some("agent-openobserve-planner-opencode".to_string()),
            title: None,
            harness: None,
            model: None,
        };
        assert_eq!(req.resolved_agent(), "agent-openobserve-planner-opencode");
    }

    #[test]
    fn resolved_pr_agent_defaults_to_antigravity_pr_updater() {
        let req = LaunchIssueRequest::default();
        assert_eq!(req.resolved_pr_agent(), "antigravity-pr-updater");

        let custom = LaunchIssueRequest {
            agent: Some("antigravity-dev".to_string()),
            title: Some("Fix CI".to_string()),
            harness: None,
            model: None,
        };
        assert_eq!(custom.resolved_pr_agent(), "antigravity-dev");
    }
}
