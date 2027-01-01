pub mod fs_reports;
pub mod moshi;

use crate::application::ports::{AmarakiPort, BoxFuture, GitHubPort};
use crate::clients::amaraki::AmarakiClient;
use crate::clients::github::GitHubClient;
use crate::domain::amaraki::AmarakiTriggerPayload;
use crate::domain::homoji::{CreatedPrInfo, HomojiPrCreationParams, PrStatusInfo};
use crate::domain::issue::{
    CreatedIssueResponse, IssueDetails, IssueSummary, ValidatedCreateIssue,
};
use crate::domain::pr::{PullRequestDetails, PullRequestSummary};
use crate::error::AppError;
use serde_json::Value;

impl GitHubPort for GitHubClient {
    fn list_open_prs<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<(u64, Vec<PullRequestSummary>), AppError>> {
        Box::pin(self.list_open_prs(token, owner))
    }

    fn get_pr_details<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<PullRequestDetails, AppError>> {
        Box::pin(self.get_pr_details(token, owner, repo, number))
    }

    fn approve_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
        comment: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.approve_pr(token, owner, repo, number, comment))
    }

    fn merge_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
        merge_method: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.merge_pr(token, owner, repo, number, merge_method))
    }

    fn close_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.close_pr(token, owner, repo, number))
    }

    fn list_open_issues<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<(u64, Vec<IssueSummary>), AppError>> {
        Box::pin(self.list_open_issues(token, owner))
    }

    fn get_issue_details<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<IssueDetails, AppError>> {
        Box::pin(self.get_issue_details(token, owner, repo, number))
    }

    fn list_pipelines<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.list_pipelines(token, owner))
    }

    fn create_homoji_pr<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        params: HomojiPrCreationParams,
    ) -> BoxFuture<'a, Result<CreatedPrInfo, AppError>> {
        Box::pin(self.create_homoji_pr(token, owner, repo, params))
    }

    fn get_pr_status<'a>(
        &'a self,
        token: Option<&'a str>,
        owner: &'a str,
        repo: &'a str,
        number: u64,
    ) -> BoxFuture<'a, Result<PrStatusInfo, AppError>> {
        Box::pin(self.get_pr_status(token, owner, repo, number))
    }

    fn create_issue<'a>(
        &'a self,
        token: &'a str,
        owner: &'a str,
        repo: &'a str,
        issue: &'a ValidatedCreateIssue,
        created_by: &'a str,
    ) -> BoxFuture<'a, Result<CreatedIssueResponse, AppError>> {
        Box::pin(self.create_issue(token, owner, repo, issue, created_by))
    }
}

impl AmarakiPort for AmarakiClient {
    fn trigger(&self, payload: AmarakiTriggerPayload) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(self.trigger(payload))
    }

    fn create_contract(&self, payload: Value) -> BoxFuture<'_, Result<Value, AppError>> {
        Box::pin(self.create_contract(payload))
    }

    fn get_json<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.get_json(path))
    }

    fn post_json<'a>(
        &'a self,
        path: &'a str,
        body: Value,
    ) -> BoxFuture<'a, Result<Value, AppError>> {
        Box::pin(self.post_json(path, body))
    }

    fn get_avatar<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Option<(String, Vec<u8>)>> {
        Box::pin(self.get_avatar(name))
    }
}
