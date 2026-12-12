use crate::domain::amaraki::{AmarakiTriggerPayload, FeatureRequest};
use crate::error::AppError;
use crate::state::AppState;
use axum::{Json, extract::State};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
pub struct RepoActionRequest {
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub branch: String,
}

#[derive(Deserialize, Default)]
pub struct PromoteRequest {
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub source_env: String,
    #[serde(default)]
    pub target_env: String,
}

pub async fn trigger_plan(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-product-owner".to_string(),
            instruction: "Exécute un cycle complet de triage et de planification cross-projets sur JZacharie : rafraîchis les statuts, estime le temps nécessaire et le nombre de tokens nécessaires pour chaque issue priorisée, vérifie les tokens/quota disponibles dans OpenObserve (antigravity_llm_usage / antigravity_events) pour le développement, et publie la balise <!-- AMARAKI_PLAN: time=... | tokens=... | available=... | capacity=... --> dans les commentaires des issues.".to_string(),
            context: json!({
                "source": "jira-pr-validator",
                "action": "plan",
            }),
        })
        .await?;

    state.issue_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn create_feature(
    State(state): State<AppState>,
    Json(req): Json<FeatureRequest>,
) -> Result<Json<Value>, AppError> {
    if req.description.trim().is_empty() {
        return Err(AppError::BadRequest(
            "La description de la fonctionnalité est obligatoire.".to_string(),
        ));
    }

    let target_repo = req.target_repo.trim();
    let priority = req.normalized_priority().to_string();
    let instruction = req.build_instruction();

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-product-owner".to_string(),
            instruction,
            context: json!({
                "source": "jira-pr-validator",
                "action": "create_feature_issues",
                "target_repo": if target_repo.is_empty() { Value::Null } else { Value::String(target_repo.to_string()) },
                "priority": priority,
                "auto_plan": req.auto_plan,
            }),
        })
        .await?;

    state.issue_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn trigger_report(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-daily-digest".to_string(),
            instruction: "Génère le rapport de suivi journalier (daily digest) pour l'écosystème JZacharie (commits, PRs, issues) en français et en anglais, archive-le dans wiki/reports/daily/YYYY-MM-DD.md, publie-le sur Slack #ai et pousse le JSON structuré vers http://jira-pr-validator.jira-pr-validator.svc.cluster.local/api/reports/daily (POST avec Authorization: Bearer $AMARAKI_API_KEY).".to_string(),
            context: json!({
                "source": "jira-pr-validator",
                "action": "daily_report",
            }),
        })
        .await?;

    Ok(Json(result))
}

pub async fn trigger_news_replan(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-product-owner".to_string(),
            instruction: "Exécute une veille / lecture des dernières news techniques, alertes sécurité/CVE, incidents OpenObserve et retours Slack, puis replanifie les issues GitHub de JZacharie : ajuste les priorités (priority/P0..P3), crée de nouvelles issues si nécessaire et mets à jour la balise <!-- AMARAKI_PLAN: ... -->.".to_string(),
            context: json!({
                "source": "jira-pr-validator",
                "action": "news_replan",
            }),
        })
        .await?;

    state.issue_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn trigger_validate_tests(
    State(state): State<AppState>,
    body: Option<Json<RepoActionRequest>>,
) -> Result<Json<Value>, AppError> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let repo = req.repo.trim();
    let branch = if req.branch.trim().is_empty() {
        "dev"
    } else {
        req.branch.trim()
    };
    let scope = if repo.is_empty() {
        "tous les dépôts actifs Section 9 (Kusanagi, Amaraki, Pylos, Funagy, Mnemosyne, Moshi, jira-pr-validator)".to_string()
    } else {
        format!("le dépôt JZacharie/{repo} (branche {branch})")
    };

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-issue-delivery".to_string(),
            instruction: format!(
                "Valide la suite de tests complète (tests unitaires, intégration, linters et workflows CI GitHub Actions) sur {scope}. Vérifie qu'aucune régression n'est présente, publie le statut de validation QA sur l'issue/PR associée et notifie Slack #ai."
            ),
            context: json!({
                "source": "jira-pr-validator",
                "action": "validate_tests",
                "repo": if repo.is_empty() { Value::Null } else { Value::String(repo.to_string()) },
                "branch": branch,
            }),
        })
        .await?;

    Ok(Json(result))
}

pub async fn trigger_promote(
    State(state): State<AppState>,
    body: Option<Json<PromoteRequest>>,
) -> Result<Json<Value>, AppError> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let repo = req.repo.trim();
    if repo.is_empty() {
        return Err(AppError::BadRequest(
            "Le dépôt / service à basculer en prod est obligatoire.".to_string(),
        ));
    }
    let source_env = if req.source_env.trim().is_empty() {
        "dev"
    } else {
        req.source_env.trim()
    };
    let target_env = if req.target_env.trim().is_empty() {
        "prod"
    } else {
        req.target_env.trim()
    };

    let result = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-issue-delivery".to_string(),
            instruction: format!(
                "Effectue la bascule {source_env} -> {target_env} pour JZacharie/{repo} : 1) Vérifie que tous les tests et checks CI sont verts sur {source_env}, 2) Crée et valide la PR de promotion vers main/prod et mets à jour les manifests GitOps dans JZacharie/jo3 si applicable, 3) Vérifie le rollout ArgoCD et la santé des pods en {target_env}, 4) Notifie Slack #ai."
            ),
            context: json!({
                "source": "jira-pr-validator",
                "action": "promote_dev_to_prod",
                "repo": repo,
                "source_env": source_env,
                "target_env": target_env,
            }),
        })
        .await?;

    state.pr_cache.invalidate_all().await;
    Ok(Json(result))
}

pub async fn trigger_delivery_loop(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let owner = state.config.github_owner.clone();
    let token = state.resolve_token(None);

    let issues = if let Some((_, cached)) = state.issue_cache.get(&owner).await {
        cached
    } else {
        let (total, list) = state.github.list_open_issues(token, &owner).await?;
        state.issue_cache.insert(owner.clone(), (total, list.clone())).await;
        list
    };

    let prs = if let Some((_, cached)) = state.pr_cache.get(&owner).await {
        cached
    } else {
        match state.github.list_open_prs(token, &owner).await {
            Ok((total, list)) => {
                state.pr_cache.insert(owner.clone(), (total, list.clone())).await;
                list
            }
            Err(_) => Vec::new(),
        }
    };

    let running_jobs = state
        .amaraki
        .get_json("/api/jobs/running")
        .await
        .ok()
        .and_then(|v| v.get("jobs").and_then(|j| j.as_array()).cloned())
        .unwrap_or_default();

    let quota_json = state
        .amaraki
        .get_json("/api/quota/antigravity")
        .await
        .unwrap_or_else(|_| json!({ "available": true, "accounts": [] }));
    let quota_available = quota_json
        .get("available")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let mut in_progress_repos = std::collections::HashSet::new();
    for issue in &issues {
        if issue.status == "in-progress" {
            in_progress_repos.insert(issue.name_with_owner.to_lowercase());
        }
    }

    let mut open_pr_repos = std::collections::HashSet::new();
    for pr in &prs {
        open_pr_repos.insert(pr.name_with_owner.to_lowercase());
    }

    let mut active_agent_repos = std::collections::HashSet::new();
    for job in &running_jobs {
        if let Some(repo) = job.get("repo").and_then(|v| v.as_str())
            && !repo.trim().is_empty()
        {
            active_agent_repos.insert(repo.trim().to_lowercase());
        }
    }

    let mut candidates = Vec::new();
    let mut launchable_count = 0usize;
    let mut blocked_count = 0usize;

    for issue in issues.iter().filter(|i| i.status == "ready") {
        let repo_key = issue.name_with_owner.to_lowercase();
        let mut reasons: Vec<String> = Vec::new();

        let has_manual = issue.labels.iter().any(|l| {
            let n = l.name.to_lowercase();
            n == "manual/human-only" || n == "human-only"
        });
        if has_manual {
            reasons.push("manual/human-only (réservée humain)".to_string());
        }
        if issue
            .labels
            .iter()
            .any(|l| l.name.eq_ignore_ascii_case("status/blocked"))
        {
            reasons.push("status/blocked".to_string());
        }
        if in_progress_repos.contains(&repo_key) {
            reasons.push(format!("Dépôt {} déjà en cours (status/in-progress)", issue.repo));
        }
        if open_pr_repos.contains(&repo_key) {
            reasons.push(format!("PR ouverte en attente sur {}", issue.repo));
        }
        if active_agent_repos.contains(&repo_key) {
            reasons.push(format!("Agent Amaraki déjà actif sur {}", issue.repo));
        }
        if !quota_available {
            reasons.push("Quota Antigravity saturé".to_string());
        }

        let launchable = reasons.is_empty();
        if launchable {
            launchable_count += 1;
        } else {
            blocked_count += 1;
        }

        candidates.push(json!({
            "owner": issue.owner,
            "repo": issue.repo,
            "nameWithOwner": issue.name_with_owner,
            "number": issue.number,
            "title": issue.title,
            "priority": issue.priority,
            "url": issue.url,
            "launchable": launchable,
            "blockingReasons": reasons,
        }));
    }

    let summary_lines: Vec<String> = candidates
        .iter()
        .map(|c| {
            let repo = c["nameWithOwner"].as_str().unwrap_or("");
            let num = c["number"].as_u64().unwrap_or(0);
            let reasons: Vec<&str> = c["blockingReasons"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            if reasons.is_empty() {
                format!("- {repo}#{num} : PRÊTE À LANCER")
            } else {
                format!("- {repo}#{num} : BLOQUÉE ({})", reasons.join(", "))
            }
        })
        .collect();

    let instruction = format!(
        "Cycle boucle agentique déclenché depuis jira-pr-validator. \
         Tente de lancer les issues status/ready éligibles et valide chaque raison de blocage (1 issue max par dépôt, PR ouverte, quota, manual/human-only, Mnemosyne) :\n{}",
        if summary_lines.is_empty() {
            "- Aucune issue status/ready trouvée.".to_string()
        } else {
            summary_lines.join("\n")
        }
    );

    let trigger_res = state
        .amaraki
        .trigger(AmarakiTriggerPayload {
            agent: "agent-delivery-orchestrator".to_string(),
            instruction,
            context: json!({
                "source": "jira-pr-validator",
                "action": "delivery_loop",
                "ready_count": candidates.len(),
                "launchable_count": launchable_count,
                "blocked_count": blocked_count,
            }),
        })
        .await;

    let (trigger, trigger_error) = match trigger_res {
        Ok(val) => (Some(val), None),
        Err(err) => (None, Some(err.to_string())),
    };

    Ok(Json(json!({
        "ok": trigger_error.is_none(),
        "readyCount": candidates.len(),
        "launchableCount": launchable_count,
        "blockedCount": blocked_count,
        "quotaAvailable": quota_available,
        "candidates": candidates,
        "trigger": trigger,
        "triggerError": trigger_error,
    })))
}
