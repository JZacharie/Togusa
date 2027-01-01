use crate::domain::homoji::{
    CreatedPrInfo, HomojiPrCreationParams, HomojiPrStatus, PrStatusInfo,
};
use crate::domain::issue::{
    CreatedIssueResponse, IssueComment, IssueDetails, IssueSummary, ValidatedCreateIssue,
    extract_label_prefix, parse_plan_estimate, priority_rank, status_rank,
};
use crate::domain::pr::{
    Label, PrCheck, PrFile, PrReview, PullRequestDetails, PullRequestSummary, is_bot_login,
};
use crate::error::AppError;
use reqwest::{Client, Method, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;
use tokio::task::JoinSet;
use urlencoding::encode;

const MAX_ETAG_ENTRIES: usize = 128;

#[derive(Clone)]
struct CachedHttpBody {
    etag: String,
    body: String,
    stored_at: Instant,
}

#[derive(Clone)]
pub struct GitHubClient {
    http: Client,
    api_base: String,
    default_owner: String,
    etag_cache: Arc<RwLock<HashMap<String, CachedHttpBody>>>,
}

impl GitHubClient {
    pub fn new(http: Client, api_base: String, default_owner: String) -> Self {
        Self {
            http,
            api_base,
            default_owner,
            etag_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    fn etag_key(url: &str, token: Option<&str>) -> String {
        let token_tag = match token.map(str::trim).filter(|t| !t.is_empty()) {
            Some(tok) => {
                let mut h = DefaultHasher::new();
                tok.hash(&mut h);
                format!("{:016x}", h.finish())
            }
            None => "anon".to_string(),
        };
        format!("{token_tag}:{url}")
    }

    async fn request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<T, AppError> {
        let is_conditional_get = method == Method::GET && body.is_none();
        let cache_key = if is_conditional_get {
            Some(Self::etag_key(url, token))
        } else {
            None
        };

        let cached_entry = if let Some(ref key) = cache_key {
            self.etag_cache.read().await.get(key).cloned()
        } else {
            None
        };

        let mut req = self
            .http
            .request(method, url)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "togusa/2.0")
            .header("X-GitHub-Api-Version", "2022-11-28");

        if let Some(tok) = token.filter(|t| !t.trim().is_empty()) {
            req = req.bearer_auth(tok);
        }

        if let Some(ref cached) = cached_entry {
            req = req.header("If-None-Match", &cached.etag);
        }

        if let Some(payload) = body {
            req = req.json(&payload);
        }

        let resp = req.send().await?;
        let status = resp.status();

        if status == StatusCode::NOT_MODIFIED
            && let Some(cached) = cached_entry
        {
            return serde_json::from_str(&cached.body).map_err(|e| AppError::Upstream {
                status: StatusCode::BAD_GATEWAY,
                message: format!("Invalid cached GitHub JSON: {e}"),
                details: None,
            });
        }

        let next_etag = resp
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let text = resp.text().await?;

        if !status.is_success() {
            let parsed: Option<Value> = serde_json::from_str(&text).ok();
            let message = parsed
                .as_ref()
                .and_then(|v| v.get("message").and_then(Value::as_str))
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("GitHub API {}", status.as_u16()));
            return Err(AppError::Upstream {
                status,
                message,
                details: parsed.or_else(|| Some(json!({ "raw": text }))),
            });
        }

        let parsed: T = serde_json::from_str(&text).map_err(|e| AppError::Upstream {
            status: StatusCode::BAD_GATEWAY,
            message: format!("Invalid GitHub JSON response: {e}"),
            details: None,
        })?;

        if let (Some(key), Some(etag)) = (cache_key, next_etag) {
            let mut guard = self.etag_cache.write().await;
            if guard.len() >= MAX_ETAG_ENTRIES
                && !guard.contains_key(&key)
                && let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, v)| v.stored_at)
                    .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
            guard.insert(
                key,
                CachedHttpBody {
                    etag,
                    body: text,
                    stored_at: Instant::now(),
                },
            );
        }

        Ok(parsed)
    }

    pub async fn list_open_prs(
        &self,
        token: Option<&str>,
        owner: &str,
    ) -> Result<(u64, Vec<PullRequestSummary>), AppError> {
        let mut items = Vec::new();
        let mut seen_raw = 0u64;
        for page in 1..=3 {
            let query = format!("is:pr is:open archived:false user:{owner}");
            let url = format!(
                "{}/search/issues?q={}&sort=updated&order=desc&per_page=100&page={page}",
                self.api_base,
                encode(&query)
            );
            let data: GhSearchResponse = self.request_json(Method::GET, &url, token, None).await?;
            let total_count = data.total_count;
            let batch_len = data.items.len();
            seen_raw += batch_len as u64;
            items.extend(
                data.items
                    .into_iter()
                    .map(|item| item.into_pr_summary(&self.default_owner))
                    .filter(|pr| !is_excluded_repo(&pr.repo, owner)),
            );
            if seen_raw >= total_count || batch_len < 100 {
                break;
            }
        }

        Ok((items.len() as u64, items))
    }

    pub async fn list_open_issues(
        &self,
        token: Option<&str>,
        owner: &str,
    ) -> Result<(u64, Vec<IssueSummary>), AppError> {
        let mut items = Vec::new();
        let mut seen_raw = 0u64;
        for page in 1..=2 {
            let query = format!("is:issue is:open archived:false user:{owner}");
            let url = format!(
                "{}/search/issues?q={}&sort=updated&order=desc&per_page=100&page={page}",
                self.api_base,
                encode(&query)
            );
            let data: GhSearchResponse = self.request_json(Method::GET, &url, token, None).await?;
            let total_count = data.total_count;
            let batch_len = data.items.len();
            seen_raw += batch_len as u64;
            items.extend(
                data.items
                    .into_iter()
                    .map(|item| item.into_issue_summary(&self.default_owner))
                    .filter(|issue| !is_excluded_repo(&issue.repo, owner)),
            );
            if seen_raw >= total_count || batch_len < 100 {
                break;
            }
        }

        items.sort_by(|a, b| {
            priority_rank(&a.priority)
                .cmp(&priority_rank(&b.priority))
                .then_with(|| status_rank(&a.status).cmp(&status_rank(&b.status)))
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });

        Ok((items.len() as u64, items))
    }

    pub async fn get_pr_details(
        &self,
        token: Option<&str>,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<PullRequestDetails, AppError> {
        let base = format!(
            "{}/repos/{}/{}/pulls/{number}",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let files_url = format!("{base}/files?per_page=30");
        let reviews_url = format!("{base}/reviews?per_page=30");

        let (pr, files, reviews): (GhPrDetail, Vec<GhPrFile>, Vec<GhPrReview>) = tokio::try_join!(
            self.request_json(Method::GET, &base, token, None),
            self.request_json(Method::GET, &files_url, token, None),
            self.request_json(Method::GET, &reviews_url, token, None),
        )?;

        let checks = if let Some(sha) = pr.head.as_ref().and_then(|h| h.sha.as_deref()) {
            let checks_url = format!(
                "{}/repos/{}/{}/commits/{sha}/check-runs?per_page=30",
                self.api_base,
                encode(owner),
                encode(repo)
            );
            match self
                .request_json::<GhCheckRunsResponse>(Method::GET, &checks_url, token, None)
                .await
            {
                Ok(data) => data
                    .check_runs
                    .into_iter()
                    .map(|c| PrCheck {
                        name: c.name,
                        status: c.status,
                        conclusion: c.conclusion,
                        url: c.html_url,
                    })
                    .collect(),
                Err(_) => Vec::new(),
            }
        } else {
            Vec::new()
        };

        Ok(PullRequestDetails {
            number: pr.number,
            title: pr.title,
            body: pr.body.unwrap_or_default(),
            url: pr.html_url,
            state: pr.state,
            draft: pr.draft.unwrap_or(false),
            mergeable: pr.mergeable,
            mergeable_state: pr.mergeable_state,
            head_ref: pr.head.and_then(|h| h.ref_name),
            base_ref: pr.base.and_then(|b| b.ref_name),
            additions: pr.additions.unwrap_or(0),
            deletions: pr.deletions.unwrap_or(0),
            changed_files: pr.changed_files.unwrap_or(0),
            commits: pr.commits.unwrap_or(0),
            author: pr
                .user
                .map(|u| u.login)
                .unwrap_or_else(|| "unknown".to_string()),
            files: files
                .into_iter()
                .map(|f| PrFile {
                    filename: f.filename,
                    status: f.status,
                    additions: f.additions,
                    deletions: f.deletions,
                })
                .collect(),
            reviews: reviews
                .into_iter()
                .map(|r| PrReview {
                    user: r
                        .user
                        .map(|u| u.login)
                        .unwrap_or_else(|| "unknown".to_string()),
                    state: r.state,
                    submitted_at: r.submitted_at,
                })
                .collect(),
            checks,
        })
    }

    pub async fn get_issue_details(
        &self,
        token: Option<&str>,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<IssueDetails, AppError> {
        let base = format!(
            "{}/repos/{}/{}/issues/{number}",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let comments_url = format!("{base}/comments?per_page=20");

        let (issue, comments): (GhIssueDetail, Vec<GhIssueComment>) = tokio::try_join!(
            self.request_json(Method::GET, &base, token, None),
            self.request_json(Method::GET, &comments_url, token, None),
        )?;

        let parsed_comments: Vec<IssueComment> = comments
            .into_iter()
            .map(|c| IssueComment {
                user: c
                    .user
                    .map(|u| u.login)
                    .unwrap_or_else(|| "unknown".to_string()),
                body: c.body.unwrap_or_default(),
                created_at: c.created_at,
            })
            .collect();

        let plan_estimate = parse_plan_estimate(&parsed_comments);

        Ok(IssueDetails {
            number: issue.number,
            title: issue.title,
            body: issue.body.unwrap_or_default(),
            url: issue.html_url,
            state: issue.state,
            author: issue
                .user
                .map(|u| u.login)
                .unwrap_or_else(|| "unknown".to_string()),
            labels: issue
                .labels
                .into_iter()
                .map(|l| Label {
                    name: l.name,
                    color: l.color.unwrap_or_else(|| "5E6C84".to_string()),
                })
                .collect(),
            plan_estimate,
            comments: parsed_comments,
        })
    }

    pub async fn approve_pr(
        &self,
        token: &str,
        owner: &str,
        repo: &str,
        number: u64,
        comment: Option<&str>,
    ) -> Result<Value, AppError> {
        let url = format!(
            "{}/repos/{}/{}/pulls/{number}/reviews",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let body = json!({
            "event": "APPROVE",
            "body": comment.unwrap_or("Approved via Jira PR Validator (jo3)"),
        });
        let result: Value = self
            .request_json(Method::POST, &url, Some(token), Some(body))
            .await?;
        Ok(json!({
            "ok": true,
            "reviewId": result.get("id").cloned().unwrap_or(Value::Null),
            "state": result.get("state").cloned().unwrap_or(Value::Null),
        }))
    }

    pub async fn merge_pr(
        &self,
        token: &str,
        owner: &str,
        repo: &str,
        number: u64,
        merge_method: &str,
    ) -> Result<Value, AppError> {
        let url = format!(
            "{}/repos/{}/{}/pulls/{number}/merge",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let body = json!({ "merge_method": merge_method });
        let result: Value = self
            .request_json(Method::PUT, &url, Some(token), Some(body))
            .await?;
        Ok(json!({
            "ok": true,
            "merged": result.get("merged").cloned().unwrap_or(Value::Bool(true)),
            "message": result.get("message").cloned().unwrap_or(Value::Null),
            "sha": result.get("sha").cloned().unwrap_or(Value::Null),
        }))
    }

    pub async fn close_pr(
        &self,
        token: &str,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Value, AppError> {
        let url = format!(
            "{}/repos/{}/{}/pulls/{number}",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let body = json!({ "state": "closed" });
        let result: Value = self
            .request_json(Method::PATCH, &url, Some(token), Some(body))
            .await?;
        Ok(json!({
            "ok": true,
            "state": result.get("state").cloned().unwrap_or(Value::String("closed".to_string())),
        }))
    }

    pub async fn list_pipelines(
        &self,
        token: Option<&str>,
        owner: &str,
    ) -> Result<Value, AppError> {
        let core_repos = [
            "jo3",
            "helmscharts",
            "Amaraki",
            "Kusanagi",
            "Pylos",
            "Mnemosyne",
            "Iris",
            "Moshi",
            "leclerc-mcp",
            "alexa-mcp",
            "togusa",
            "M-watch",
        ];

        let repos_url = format!(
            "{}/users/{}/repos?type=owner&sort=pushed&per_page=25",
            self.api_base,
            encode(owner)
        );
        let pushed_repos: Vec<String> = match self
            .request_json::<Vec<GhRepoItem>>(Method::GET, &repos_url, token, None)
            .await
        {
            Ok(list) => list
                .into_iter()
                .filter(|r| !r.archived && !is_excluded_repo(&r.name, owner))
                .map(|r| r.name)
                .collect(),
            Err(_) => Vec::new(),
        };

        let mut seen = HashSet::new();
        let mut target_repos = Vec::new();
        for name in pushed_repos
            .into_iter()
            .take(14)
            .chain(core_repos.iter().map(|s| (*s).to_string()))
        {
            if !is_excluded_repo(&name, owner) && seen.insert(name.clone()) {
                target_repos.push(name);
                if target_repos.len() >= 18 {
                    break;
                }
            }
        }

        let mut set = JoinSet::new();
        for repo in target_repos {
            let client = self.clone();
            let tok = token.map(ToString::to_string);
            let owner_owned = owner.to_string();
            set.spawn(async move {
                let url = format!(
                    "{}/repos/{}/{}/actions/runs?per_page=6",
                    client.api_base,
                    encode(&owner_owned),
                    encode(&repo)
                );
                let resp: Result<GhWorkflowRunsResponse, _> =
                    client.request_json(Method::GET, &url, tok.as_deref(), None).await;
                match resp {
                    Ok(data) => data
                        .workflow_runs
                        .into_iter()
                        .map(|run| {
                            let actor_login = run
                                .triggering_actor
                                .as_ref()
                                .or(run.actor.as_ref())
                                .map(|u| u.login.clone())
                                .unwrap_or_default();
                            let actor_avatar = run
                                .triggering_actor
                                .as_ref()
                                .or(run.actor.as_ref())
                                .map(|u| u.avatar_url.clone())
                                .unwrap_or_default();
                            let prs: Vec<Value> = run
                                .pull_requests
                                .into_iter()
                                .map(|p| {
                                    json!({
                                        "number": p.number,
                                        "url": format!("https://github.com/{owner_owned}/{repo}/pull/{}", p.number),
                                    })
                                })
                                .collect();
                            json!({
                                "id": run.id,
                                "repo": repo,
                                "owner": owner_owned,
                                "nameWithOwner": format!("{owner_owned}/{repo}"),
                                "workflowName": run.name.unwrap_or_else(|| "Workflow".to_string()),
                                "displayTitle": run.display_title.unwrap_or_default(),
                                "status": run.status.unwrap_or_else(|| "unknown".to_string()),
                                "conclusion": run.conclusion,
                                "event": run.event.unwrap_or_default(),
                                "headBranch": run.head_branch.unwrap_or_default(),
                                "headSha": run.head_sha.unwrap_or_default().chars().take(7).collect::<String>(),
                                "actor": actor_login,
                                "actorAvatar": actor_avatar,
                                "htmlUrl": run.html_url,
                                "createdAt": run.created_at,
                                "updatedAt": run.updated_at,
                                "runStartedAt": run.run_started_at.or(run.created_at),
                                "pullRequests": prs,
                            })
                        })
                        .collect::<Vec<_>>(),
                    Err(_) => Vec::new(),
                }
            });
        }

        let mut all_runs = Vec::new();
        while let Some(res) = set.join_next().await {
            if let Ok(runs) = res {
                all_runs.extend(runs);
            }
        }
        all_runs.sort_by(|a, b| {
            let ta = a.get("updatedAt").and_then(Value::as_str).unwrap_or("");
            let tb = b.get("updatedAt").and_then(Value::as_str).unwrap_or("");
            tb.cmp(ta)
        });

        Ok(json!({
            "owner": owner,
            "total": all_runs.len(),
            "runs": all_runs,
        }))
    }

    pub async fn create_homoji_pr(
        &self,
        token: &str,
        owner: &str,
        repo: &str,
        params: HomojiPrCreationParams,
    ) -> Result<CreatedPrInfo, AppError> {
        use base64::Engine;

        let owner_enc = encode(owner);
        let repo_enc = encode(repo);
        let base_enc = encode(&params.base_branch);

        // 1. Resolve base branch HEAD SHA.
        let ref_url = format!(
            "{}/repos/{owner_enc}/{repo_enc}/git/ref/heads/{base_enc}",
            self.api_base
        );
        let base_ref: Value = self
            .request_json(Method::GET, &ref_url, Some(token), None)
            .await?;
        let base_sha = base_ref
            .pointer("/object/sha")
            .and_then(Value::as_str)
            .ok_or_else(|| AppError::Upstream {
                status: StatusCode::BAD_GATEWAY,
                message: format!(
                    "Réponse GitHub invalide lors de la lecture de la branche '{}'.",
                    params.base_branch
                ),
                details: None,
            })?;

        // 2. Create a new feature branch.
        let create_ref_url = format!(
            "{}/repos/{owner_enc}/{repo_enc}/git/refs",
            self.api_base
        );
        let create_ref_body = json!({
            "ref": format!("refs/heads/{}", params.branch_name),
            "sha": base_sha,
        });
        let _: Value = self
            .request_json(Method::POST, &create_ref_url, Some(token), Some(create_ref_body))
            .await?;

        // 3. Check if the target file already exists (for updates).
        let encoded_path = params
            .asset_path
            .split('/')
            .map(|seg| encode(seg).into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let contents_url = format!(
            "{}/repos/{owner_enc}/{repo_enc}/contents/{encoded_path}",
            self.api_base
        );
        let existing_sha = match self
            .request_json::<Value>(
                Method::GET,
                &format!("{contents_url}?ref={}", encode(&params.branch_name)),
                Some(token),
                None,
            )
            .await
        {
            Ok(v) => v.get("sha").and_then(Value::as_str).map(ToString::to_string),
            Err(AppError::Upstream { status, .. }) if status == StatusCode::NOT_FOUND => None,
            Err(e) => return Err(e),
        };

        // 4. Commit the homoji asset manifest to the new branch.
        let content_b64 = base64::engine::general_purpose::STANDARD.encode(params.asset_content);
        let mut put_body = json!({
            "message": params.commit_message,
            "content": content_b64,
            "branch": params.branch_name,
        });
        if let Some(sha) = existing_sha
            && let Some(obj) = put_body.as_object_mut()
        {
            obj.insert("sha".to_string(), Value::String(sha));
        }
        let _: Value = self
            .request_json(Method::PUT, &contents_url, Some(token), Some(put_body))
            .await?;

        // 5. Create the Pull Request.
        let pulls_url = format!("{}/repos/{owner_enc}/{repo_enc}/pulls", self.api_base);
        let pr_body = json!({
            "title": params.pr_title,
            "head": params.branch_name,
            "base": params.base_branch,
            "body": params.pr_body,
        });
        let created_pr: Value = self
            .request_json(Method::POST, &pulls_url, Some(token), Some(pr_body))
            .await?;

        let pr_number = created_pr
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| AppError::Upstream {
                status: StatusCode::BAD_GATEWAY,
                message: "Réponse GitHub invalide : numéro de PR manquant.".to_string(),
                details: None,
            })?;
        let pr_url = created_pr
            .get("html_url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        // 6. Best-effort reviewer assignment (do not fail the created PR if GitHub rejects e.g. self-review).
        let mut reviewer_warning = None;
        if !params.reviewers.is_empty() {
            let reviewers_url = format!(
                "{}/repos/{owner_enc}/{repo_enc}/pulls/{pr_number}/requested_reviewers",
                self.api_base
            );
            let rev_body = json!({ "reviewers": params.reviewers });
            if let Err(err) = self
                .request_json::<Value>(Method::POST, &reviewers_url, Some(token), Some(rev_body))
                .await
            {
                tracing::warn!(
                    owner = %owner,
                    repo = %repo,
                    pr_number,
                    error = %err,
                    "failed to assign reviewers to homoji PR"
                );
                reviewer_warning = Some(format!(
                    "PR créée, mais impossible d'assigner certains reviewers : {err}"
                ));
            }
        }

        Ok(CreatedPrInfo {
            pr_number,
            pr_url,
            status: HomojiPrStatus::Open,
            reviewer_warning,
        })
    }

    pub async fn get_pr_status(
        &self,
        token: Option<&str>,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<PrStatusInfo, AppError> {
        let url = format!(
            "{}/repos/{}/{}/pulls/{number}",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let pr: Value = self.request_json(Method::GET, &url, token, None).await?;
        let merged = pr.get("merged").and_then(Value::as_bool).unwrap_or(false);
        let state = pr.get("state").and_then(Value::as_str).unwrap_or("open");
        let status = if merged {
            HomojiPrStatus::Merged
        } else if state.eq_ignore_ascii_case("closed") {
            HomojiPrStatus::Closed
        } else {
            HomojiPrStatus::Open
        };

        Ok(PrStatusInfo {
            pr_number: pr.get("number").and_then(Value::as_u64).unwrap_or(number),
            pr_url: pr
                .get("html_url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            status,
            title: pr
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            updated_at: pr
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }

    pub async fn create_issue(
        &self,
        token: &str,
        owner: &str,
        repo: &str,
        issue: &ValidatedCreateIssue,
        created_by: &str,
    ) -> Result<CreatedIssueResponse, AppError> {
        let url = format!(
            "{}/repos/{}/{}/issues",
            self.api_base,
            encode(owner),
            encode(repo)
        );
        let payload = json!({
            "title": issue.title,
            "body": issue.body,
            "labels": issue.labels,
        });
        let created: GhIssueDetail = self
            .request_json(Method::POST, &url, Some(token), Some(payload))
            .await?;

        Ok(CreatedIssueResponse {
            number: created.number,
            title: created.title,
            html_url: created.html_url,
            repo: format!("{owner}/{repo}"),
            state: created.state,
            labels: created.labels.into_iter().map(|l| l.name).collect(),
            created_by: created_by.to_string(),
        })
    }
}

#[derive(Deserialize)]
struct GhSearchResponse {
    total_count: u64,
    #[serde(default)]
    items: Vec<GhSearchItem>,
}

#[derive(Deserialize)]
struct GhUser {
    login: String,
    #[serde(default)]
    avatar_url: String,
    #[serde(rename = "type")]
    user_type: Option<String>,
}

#[derive(Deserialize)]
struct GhLabel {
    name: String,
    color: Option<String>,
}

#[derive(Deserialize)]
struct GhSearchItem {
    id: u64,
    number: u64,
    title: String,
    html_url: String,
    #[serde(default)]
    repository_url: String,
    user: Option<GhUser>,
    draft: Option<bool>,
    #[serde(default)]
    labels: Vec<GhLabel>,
    created_at: String,
    updated_at: String,
    comments: Option<u64>,
}

impl GhSearchItem {
    fn parse_owner_repo(&self, default_owner: &str) -> (String, String) {
        let mut parts = self.repository_url.rsplit('/');
        let repo = parts
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string();
        let owner = parts
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(default_owner)
            .to_string();
        (owner, repo)
    }

    fn into_pr_summary(self, default_owner: &str) -> PullRequestSummary {
        let (owner, repo) = self.parse_owner_repo(default_owner);
        let (login, avatar, is_bot) = match self.user {
            Some(u) => {
                let bot = is_bot_login(&u.login, u.user_type.as_deref());
                (u.login, u.avatar_url, bot)
            }
            None => ("unknown".to_string(), String::new(), false),
        };
        let name_with_owner = format!("{owner}/{repo}");
        PullRequestSummary {
            id: self.id,
            number: self.number,
            title: self.title,
            url: self.html_url,
            owner,
            repo,
            name_with_owner,
            author: login,
            author_avatar: avatar,
            is_bot,
            is_draft: self.draft.unwrap_or(false),
            labels: self
                .labels
                .into_iter()
                .map(|l| Label {
                    name: l.name,
                    color: l.color.unwrap_or_else(|| "5E6C84".to_string()),
                })
                .collect(),
            created_at: self.created_at,
            updated_at: self.updated_at,
            comments: self.comments.unwrap_or(0),
        }
    }

    fn into_issue_summary(self, default_owner: &str) -> IssueSummary {
        let base = self.into_pr_summary(default_owner);
        let priority = {
            let p = extract_label_prefix(&base.labels, "priority/");
            if p.is_empty() { "-".to_string() } else { p }
        };
        let status = {
            let s = extract_label_prefix(&base.labels, "status/");
            if s.is_empty() { "open".to_string() } else { s }
        };
        let issue_type = extract_label_prefix(&base.labels, "type/");

        IssueSummary {
            id: base.id,
            number: base.number,
            title: base.title,
            url: base.url,
            owner: base.owner,
            repo: base.repo,
            name_with_owner: base.name_with_owner,
            author: base.author,
            author_avatar: base.author_avatar,
            is_bot: base.is_bot,
            is_draft: base.is_draft,
            labels: base.labels,
            created_at: base.created_at,
            updated_at: base.updated_at,
            comments: base.comments,
            priority,
            status,
            issue_type,
        }
    }
}

#[derive(Deserialize)]
struct GhBranchRef {
    #[serde(rename = "ref")]
    ref_name: Option<String>,
    sha: Option<String>,
}

#[derive(Deserialize)]
struct GhPrDetail {
    number: u64,
    title: String,
    body: Option<String>,
    html_url: String,
    state: String,
    draft: Option<bool>,
    mergeable: Option<bool>,
    mergeable_state: Option<String>,
    head: Option<GhBranchRef>,
    base: Option<GhBranchRef>,
    additions: Option<u64>,
    deletions: Option<u64>,
    changed_files: Option<u64>,
    commits: Option<u64>,
    user: Option<GhUser>,
}

#[derive(Deserialize)]
struct GhPrFile {
    filename: String,
    status: String,
    additions: u64,
    deletions: u64,
}

#[derive(Deserialize)]
struct GhPrReview {
    user: Option<GhUser>,
    state: String,
    submitted_at: Option<String>,
}

#[derive(Deserialize)]
struct GhCheckRunsResponse {
    #[serde(default)]
    check_runs: Vec<GhCheckRun>,
}

#[derive(Deserialize)]
struct GhCheckRun {
    name: String,
    status: String,
    conclusion: Option<String>,
    html_url: Option<String>,
}

#[derive(Deserialize)]
struct GhIssueDetail {
    number: u64,
    title: String,
    body: Option<String>,
    html_url: String,
    state: String,
    user: Option<GhUser>,
    #[serde(default)]
    labels: Vec<GhLabel>,
}

#[derive(Deserialize)]
struct GhIssueComment {
    user: Option<GhUser>,
    body: Option<String>,
    created_at: String,
}

fn is_excluded_repo(repo: &str, owner: &str) -> bool {
    let norm = repo.trim().to_ascii_lowercase();
    let _ = owner;
    matches!(
        norm.as_str(),
        "opencloud" | ".github" | "keryx" | "funagy" | "projects" | "demo-rum"
    )
}

#[derive(Deserialize)]
struct GhRepoItem {
    name: String,
    #[serde(default)]
    archived: bool,
}

#[derive(Deserialize)]
struct GhWorkflowRunsResponse {
    #[serde(default)]
    workflow_runs: Vec<GhWorkflowRun>,
}

#[derive(Deserialize)]
struct GhWorkflowRun {
    id: u64,
    name: Option<String>,
    display_title: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    event: Option<String>,
    head_branch: Option<String>,
    head_sha: Option<String>,
    html_url: String,
    created_at: Option<String>,
    updated_at: Option<String>,
    run_started_at: Option<String>,
    actor: Option<GhUser>,
    triggering_actor: Option<GhUser>,
    #[serde(default)]
    pull_requests: Vec<GhWorkflowPrRef>,
}

#[derive(Deserialize)]
struct GhWorkflowPrRef {
    number: u64,
}
