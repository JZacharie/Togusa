use crate::domain::amaraki::AmarakiTriggerPayload;
use crate::domain::homoji::{CreatedPrInfo, HomojiPrCreationParams, PrStatusInfo};
use crate::domain::issue::{
    CreatedIssueResponse, IssueDetails, IssueSummary, ValidatedCreateIssue,
};
use crate::domain::pr::{PullRequestDetails, PullRequestSummary};
use crate::domain::report::DailyReportsStore;
use crate::error::AppError;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Outbound port for GitHub REST/Search operations.
pub trait GitHubPort: Send + Sync {
    fn list_open_prs<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<(u64, Vec<PullRequestSummary>), AppError>>;

    fn get_pr_details<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<PullRequestDetails, AppError>>;

    fn approve_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
        comment: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Value, AppError>>;

    fn merge_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
        merge_method: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>>;

    fn close_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<Value, AppError>>;

    fn list_open_issues<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<(u64, Vec<IssueSummary>), AppError>>;

    fn get_issue_details<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<IssueDetails, AppError>>;

    fn list_pipelines<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>>;

    fn create_homoji_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        params: HomojiPrCreationParams,
    ) -> BoxFuture<'a, Result<CreatedPrInfo, AppError>>;

    fn get_pr_status<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<PrStatusInfo, AppError>>;

    fn create_issue<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        issue: &'a ValidatedCreateIssue,
        created_by: &'a str,
    ) -> BoxFuture<'a, Result<CreatedIssueResponse, AppError>>;
}

/// Outbound port for Amaraki orchestration, jobs, avatars, and quota.
pub trait AmarakiPort: Send + Sync {
    fn trigger(&self, payload: AmarakiTriggerPayload) -> BoxFuture<'_, Result<Value, AppError>>;
    fn create_contract(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>>;
    fn get_json<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Value, AppError>>;
    fn post_json<'a>(&'a self, path: &'a str, body: Value)
    -> BoxFuture<'a, Result<Value, AppError>>;
    fn get_avatar<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Option<(String, Vec<u8>)>>;
}

/// Outbound port for Daily Reports persistence.
pub trait DailyReportRepository: Send + Sync {
    fn load_store(&self) -> Result<DailyReportsStore, AppError>;
    fn save_store(&self, store: &DailyReportsStore) -> Result<(), AppError>;
}

/// Outbound port for Moshi Speech-to-Text and BMAD issue interview endpoints.
pub trait MoshiPort: Send + Sync {
    fn transcribe<'a>(
        &'a self,
        audio: &'a [u8],
        content_type: &'a str,
        language: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>>;

    fn bmad_repos(&self, refresh: bool) -> BoxFuture<'_, Result<Value, AppError>>;

    fn bmad_interview(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>>;

    fn bmad_draft(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>>;

    fn bmad_create(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>>;

    fn bmad_upload<'a>(
        &'a self,
        endpoint: &'a str,
        body: &'a [u8],
        content_type: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>>;
}
