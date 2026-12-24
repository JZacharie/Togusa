use crate::adapters::outbound::{
    fs_reports::FsDailyReportRepository, moshi::MoshiHttpClient,
};
use crate::application::ports::{
    AmarakiPort, DailyReportRepository, GitHubPort, MoshiPort,
};
use crate::clients::amaraki::AmarakiClient;
use crate::clients::github::GitHubClient;
use crate::config::Config;
use crate::domain::homoji::{
    HomojiAsset, HomojiAuditEntry, HomojiMetrics, HomojiPrRecord, load_catalog,
};
use crate::domain::issue::IssueSummary;
use crate::domain::pr::{PullRequestSummary, UatApprovalRecord};
use reqwest::Client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub http: Client,
    pub github: Arc<dyn GitHubPort>,
    pub amaraki: Arc<dyn AmarakiPort>,
    pub moshi: Arc<dyn MoshiPort>,
    pub reports_repo: Arc<dyn DailyReportRepository>,
    pub pr_cache: EphemeralCache<(u64, Vec<PullRequestSummary>)>,
    pub issue_cache: EphemeralCache<(u64, Vec<IssueSummary>)>,
    pub pipelines_cache: EphemeralCache<Value>,
    pub quota_cache: EphemeralCache<Value>,
    pub homoji_catalog: Arc<Vec<HomojiAsset>>,
    pub homoji_prs: Arc<RwLock<Vec<HomojiPrRecord>>>,
    pub homoji_audit: Arc<RwLock<Vec<HomojiAuditEntry>>>,
    pub homoji_metrics: Arc<HomojiMetrics>,
    pub uat_approvals: Arc<RwLock<HashMap<String, UatApprovalRecord>>>,
}

impl AppState {
    pub fn new(config: Config) -> Result<Self, reqwest::Error> {
        let http = Client::builder()
            .timeout(config.http_timeout)
            .pool_idle_timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(8)
            .build()?;

        let github: Arc<dyn GitHubPort> = Arc::new(GitHubClient::new(
            http.clone(),
            config.github_api_base.clone(),
            config.github_owner.clone(),
        ));
        let amaraki: Arc<dyn AmarakiPort> = Arc::new(AmarakiClient::new(
            http.clone(),
            config.amaraki_url.clone(),
            config.amaraki_api_key.clone(),
            config.amaraki_auth_user.clone(),
            config.amaraki_auth_password.clone(),
        ));
        let moshi: Arc<dyn MoshiPort> = Arc::new(MoshiHttpClient::new(
            http.clone(),
            config.moshi_url.clone(),
            config.amaraki_api_key.clone(),
        ));
        let reports_repo: Arc<dyn DailyReportRepository> =
            Arc::new(FsDailyReportRepository::new(&config.data_dir));
        let homoji_catalog = Arc::new(load_catalog(config.homoji_catalog_path.as_deref()));
        let ttl = config.cache_ttl;

        Ok(Self {
            config: Arc::new(config),
            http,
            github,
            amaraki,
            moshi,
            reports_repo,
            pr_cache: EphemeralCache::new(ttl),
            issue_cache: EphemeralCache::new(ttl),
            pipelines_cache: EphemeralCache::new(ttl),
            quota_cache: EphemeralCache::new(Duration::from_secs(30)),
            homoji_catalog,
            homoji_prs: Arc::new(RwLock::new(Vec::new())),
            homoji_audit: Arc::new(RwLock::new(Vec::new())),
            homoji_metrics: Arc::new(HomojiMetrics::default()),
            uat_approvals: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn resolve_token<'a>(&'a self, header_token: Option<&'a str>) -> Option<&'a str> {
        header_token
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(self.config.github_token.as_deref())
    }
}

/// Result of a stale-while-revalidate cache lookup.
#[derive(Debug, Clone)]
pub enum CacheLookup<T> {
    Fresh(T),
    Stale(T),
    Miss,
}

/// Process-local ephemeral read-through cache (12-Factor #6 compliant: purely acceleration,
/// never authoritative state, safe across horizontal replicas).
#[derive(Clone)]
pub struct EphemeralCache<T: Clone> {
    ttl: Duration,
    max_stale: Duration,
    inner: Arc<RwLock<HashMap<String, (Instant, T)>>>,
    in_flight: Arc<RwLock<HashSet<String>>>,
}

impl<T: Clone> EphemeralCache<T> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            max_stale: ttl.saturating_mul(12).max(Duration::from_secs(120)),
            inner: Arc::new(RwLock::new(HashMap::new())),
            in_flight: Arc::new(RwLock::new(HashSet::new())),
        }
    }

    pub async fn get(&self, key: &str) -> Option<T> {
        match self.lookup(key).await {
            CacheLookup::Fresh(val) => Some(val),
            _ => None,
        }
    }

    pub async fn lookup(&self, key: &str) -> CacheLookup<T> {
        if self.ttl.is_zero() {
            return CacheLookup::Miss;
        }
        let guard = self.inner.read().await;
        match guard.get(key) {
            Some((inserted, val)) => {
                let age = inserted.elapsed();
                if age < self.ttl {
                    CacheLookup::Fresh(val.clone())
                } else if age < self.max_stale {
                    CacheLookup::Stale(val.clone())
                } else {
                    CacheLookup::Miss
                }
            }
            None => CacheLookup::Miss,
        }
    }

    /// Marks `key` as actively refreshing in the background; returns `false` if already in flight.
    pub async fn try_start_refresh(&self, key: &str) -> bool {
        let mut guard = self.in_flight.write().await;
        guard.insert(key.to_string())
    }

    pub async fn finish_refresh(&self, key: &str) {
        let mut guard = self.in_flight.write().await;
        guard.remove(key);
    }

    pub async fn insert(&self, key: String, value: T) {
        if self.ttl.is_zero() {
            return;
        }
        let mut guard = self.inner.write().await;
        if guard.len() > 64 {
            guard.retain(|_, (ts, _)| ts.elapsed() < self.max_stale);
        }
        guard.insert(key, (Instant::now(), value));
    }

    pub async fn invalidate_all(&self) {
        if self.ttl.is_zero() {
            return;
        }
        let mut guard = self.inner.write().await;
        guard.clear();
    }
}
