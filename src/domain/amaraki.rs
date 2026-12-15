use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ALLOWED_AGENTS: &[&str] = &[
    "agent-issue-delivery",
    "antigravity-pr-updater",
    "antigravity-dev",
    "agent-dev-frontend",
    "agent-dev-backend",
    "opencode-cluster-remediator",
    "agent-openobserve-planner-opencode",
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
}

impl LaunchIssueRequest {
    pub fn resolved_agent(&self) -> &'static str {
        match self.agent.as_deref() {
            Some(candidate) => ALLOWED_AGENTS
                .iter()
                .copied()
                .find(|&allowed| allowed == candidate)
                .unwrap_or("agent-issue-delivery"),
            None => "agent-issue-delivery",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_agent_allows_openobserve_planner_opencode() {
        let req = LaunchIssueRequest {
            agent: Some("agent-openobserve-planner-opencode".to_string()),
            title: None,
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
        };
        assert_eq!(custom.resolved_pr_agent(), "antigravity-dev");
    }
}
