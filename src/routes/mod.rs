pub mod agents;
pub mod amaraki;
pub mod assets;
pub mod auth;
pub mod harnesses;
pub mod health;
pub mod homoji;
pub mod issues;
pub mod jira;
pub mod moshi;
pub mod pipelines;
pub mod prs;
pub mod quota;
pub mod reports;

use crate::state::AppState;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, header},
    routing::{get, post, put},
};
use tower_http::{
    compression::CompressionLayer,
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

pub fn build_router(state: AppState) -> Router {
    let api_router = Router::new()
        .route("/prs", get(prs::list_prs))
        .route("/prs/{owner}/{repo}/{number}", get(prs::get_pr))
        .route("/prs/{owner}/{repo}/{number}/approve", post(prs::approve_pr))
        .route("/prs/{owner}/{repo}/{number}/merge", post(prs::merge_pr))
        .route("/prs/{owner}/{repo}/{number}/close", post(prs::close_pr))
        .route("/prs/{owner}/{repo}/{number}/launch", post(prs::launch_pr_fix))
        .route("/prs/{owner}/{repo}/{number}/uat", get(prs::get_uat_status))
        .route("/prs/{owner}/{repo}/{number}/uat-approve", post(prs::uat_approve_pr))
        .route("/prs/{pr_id}/uat-approve", post(prs::uat_approve_by_id))
        .route("/auth/status", get(auth::auth_status))
        .route("/auth/github/login", get(auth::github_login))
        .route("/auth/github/callback", get(auth::github_callback))
        .route("/auth/logout", post(auth::logout))
        .route("/issues", get(issues::list_issues).post(issues::create_issue))
        .route("/issues/{owner}/{repo}/{number}", get(issues::get_issue))
        .route(
            "/issues/{owner}/{repo}/{number}/launch",
            post(issues::launch_issue),
        )
        .route("/amaraki/plan", post(amaraki::trigger_plan))
        .route("/amaraki/delivery-loop", post(amaraki::trigger_delivery_loop))
        .route("/amaraki/feature", post(amaraki::create_feature))
        .route("/amaraki/report", post(amaraki::trigger_report))
        .route("/amaraki/news-replan", post(amaraki::trigger_news_replan))
        .route("/amaraki/validate-tests", post(amaraki::trigger_validate_tests))
        .route("/amaraki/promote", post(amaraki::trigger_promote))
        .route("/reports/daily", get(reports::get_daily_report).post(reports::post_daily_report))
        .route("/reports/ld-scores", get(reports::get_ld_scores))
        .route("/agents/running", get(agents::running_agents))
        .route("/agents/recent", get(agents::recent_agents))
        .route("/agents/launch", post(harnesses::launch_agent_with_harness))
        .route("/agents/{job_id}/stop", post(agents::stop_agent))
        .route("/agents/{job_id}/logs", get(agents::agent_logs))
        .route("/agents/avatars/{name}", get(agents::agent_avatar))
        .route("/harnesses", get(harnesses::list_harnesses).post(harnesses::upsert_harness))
        .route("/secrets", get(harnesses::list_secrets))
        .route("/secrets/{env_var}", put(harnesses::update_secret))
        .route("/pipelines", get(pipelines::list_pipelines))
        .route("/quota/antigravity", get(quota::antigravity_quota))
        .route("/quota/overview", get(quota::quota_overview))
        .route("/quota/usage", post(quota::record_quota_usage))
        .route("/moshi/stt", post(moshi::stt).layer(DefaultBodyLimit::max(16 * 1024 * 1024)))
        .route("/moshi/bmad/repos", get(moshi::bmad_repos))
        .route("/moshi/bmad/interview", post(moshi::bmad_interview))
        .route("/moshi/bmad/draft", post(moshi::bmad_draft))
        .route("/moshi/bmad/create", post(moshi::bmad_create))
        .route("/bmad/{interview_id}/launch", post(moshi::bmad_launch))
        .route(
            "/moshi/bmad/attachments",
            post(moshi::bmad_attachments).layer(DefaultBodyLimit::max(20 * 1024 * 1024)),
        )
        .route(
            "/moshi/bmad/images",
            post(moshi::bmad_images).layer(DefaultBodyLimit::max(20 * 1024 * 1024)),
        )
        .route("/homoji/catalog", get(homoji::get_catalog))
        .route(
            "/homoji/prs",
            get(homoji::list_homoji_prs).post(homoji::create_homoji_pr),
        )
        .route(
            "/homoji/prs/{owner}/{repo}/{number}",
            get(homoji::get_homoji_pr_status),
        )
        .route("/homoji/audit", get(homoji::list_homoji_audit))
        .route("/config/rum", get(health::rum_config));

    Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/metrics", get(homoji::metrics))
        .route("/atlassian-connect.json", get(jira::descriptor))
        .route("/", get(assets::index))
        .route("/index.html", get(assets::index))
        .route("/prs", get(assets::index))
        .route("/prs/{*rest}", get(assets::index))
        .route("/issues", get(assets::index))
        .route("/issues/{*rest}", get(assets::index))
        .route("/agents", get(assets::index))
        .route("/agents/{*rest}", get(assets::index))
        .route("/pipelines", get(assets::index))
        .route("/quota", get(assets::index))
        .route("/reports", get(assets::index))
        .route("/feature", get(assets::index))
        .route("/manifest.webmanifest", get(assets::manifest))
        .route("/sw.js", get(assets::service_worker))
        .route("/icon.svg", get(assets::icon_svg))
        .route("/assets/{*path}", get(assets::asset))
        .nest("/api", api_router)
        .with_state(state)
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(TraceLayer::new_for_http())
}
