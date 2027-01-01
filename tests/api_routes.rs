use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use togusa::{
    config::{Config, LogFormat},
    routes::build_router,
    state::AppState,
};
use std::time::Duration;
use tower::ServiceExt;

fn test_app() -> axum::Router {
    test_app_with_github("https://api.github.com", None)
}

fn test_app_with_github(github_api_base: &str, github_token: Option<&str>) -> axum::Router {
    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: github_api_base.into(),
        github_token: github_token.map(ToString::to_string),
        amaraki_url: "http://amaraki.amaraki.svc.cluster.local".into(),
        amaraki_api_key: None,
        amaraki_auth_user: "admin".into(),
        amaraki_auth_password: String::new(),
        moshi_url: "http://moshi.moshi.svc.cluster.local:8998".into(),
        data_dir: "/tmp/togusa-test".into(),
        cache_ttl: Duration::from_secs(10),
        http_timeout: Duration::from_secs(5),
        log_format: LogFormat::Pretty,
        rum_enabled: false,
        rum_client_token: None,
        rum_site: "o2-openobserve.p.zacharie.org".into(),
        rum_organization: "default".into(),
        rum_application_id: "togusa-web".into(),
        rum_service: "togusa".into(),
        rum_env: "test".into(),
        rum_api_version: "v1".into(),
        rum_insecure_http: false,
        homoji_target_repo: "JZacharie/Togusa".into(),
        homoji_base_branch: "main".into(),
        homoji_asset_dir: "assets/homoji".into(),
        homoji_catalog_path: None,
        openobserve_url: None,
        openobserve_org: "default".into(),
        openobserve_auth_header: None,
        harnesses_config_path: None,
        deepsic_api_key: None,
        mistral_api_key: None,
        github_oauth_enabled: false,
        github_oauth_client_id: None,
        github_oauth_client_secret: None,
        github_oauth_redirect_uri: None,
        github_oauth_base_url: "https://github.com".into(),
        github_oauth_allowed_emails: vec![],
        github_issue_target_repo: None,
        github_issue_creation_enabled: false,
    };
    let state = AppState::new(config).expect("AppState should initialize");
    build_router(state)
}

#[tokio::test]
async fn healthz_and_readyz_return_ok() {
    let app = test_app();

    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = app
        .oneshot(Request::builder().uri("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn atlassian_connect_descriptor_is_valid() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/atlassian-connect.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["key"], "org.zacharie.jira.pr-validator");
    assert_eq!(json["baseUrl"], "https://togusa.p.zacharie.org");
}

#[tokio::test]
async fn embedded_frontend_and_assets_are_served() {
    let app = test_app();

    for uri in [
        "/",
        "/prs",
        "/prs/JZacharie/jo3/1",
        "/issues",
        "/issues/JZacharie/jo3/2",
        "/agents",
        "/agents/job-123",
        "/pipelines",
        "/quota",
        "/reports",
        "/feature",
        "/assets/css/tokens.css",
        "/assets/js/app.js",
        "/assets/js/icons.js",
        "/assets/js/rum.js",
        "/icon.svg",
        "/assets/js/views/prs.js",
        "/assets/js/views/agents.js",
        "/assets/js/views/pipelines.js",
        "/assets/js/views/quota.js",
        "/assets/js/views/reports.js",
        "/assets/js/components/homoji_modal.js",
        "/api/agents/avatars/default",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "Expected 200 for {uri}");
    }
}

#[tokio::test]
async fn pr_mutation_without_token_returns_401() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prs/JZacharie/jo3/1/approve")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn empty_feature_description_returns_400() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/amaraki/feature")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"description":"   "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rum_config_endpoint_returns_openobserve_settings() {
    let app = test_app();
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/config/rum")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["enabled"], false);
    assert_eq!(json["site"], "o2-openobserve.p.zacharie.org");
    assert_eq!(json["organizationIdentifier"], "default");
    assert_eq!(json["service"], "togusa");
}

#[tokio::test]
async fn homoji_catalog_supports_search_and_category_filter() {
    let app = test_app();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/homoji/catalog?q=tachikoma")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["total"], 1);
    assert_eq!(json["items"][0]["id"], "tachikoma-deploy");
    assert_eq!(json["default_target_repo"], "JZacharie/Togusa");

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/homoji/catalog?category=security")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(json["total"].as_u64().unwrap() >= 2);
}

#[tokio::test]
async fn homoji_pr_requires_auth_and_records_audit() {
    let app = test_app();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/homoji/prs")
                .header("content-type", "application/json")
                .header("x-togusa-user", "alice")
                .body(Body::from(r#"{"homoji_id":"section9-shield"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let audit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/homoji/audit")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(audit_resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(audit_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let audit: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(audit["total"], 1);
    assert_eq!(audit["entries"][0]["status"], "unauthorized");
    assert_eq!(audit["entries"][0]["actor"], "alice");

    let metrics_resp = app
        .oneshot(Request::builder().uri("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(metrics_resp.status(), StatusCode::OK);
    let mbytes = axum::body::to_bytes(metrics_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let metrics = String::from_utf8(mbytes.to_vec()).unwrap();
    assert!(metrics.contains("homoji_pr_failed_total 1"));
}

#[tokio::test]
async fn homoji_pr_validates_inputs_and_unknown_asset() {
    let app = test_app_with_github("http://127.0.0.1:9", Some("fake-token"));

    let bad_reviewer = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/homoji/prs")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"homoji_id":"section9-shield","reviewers":["bad/login"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_reviewer.status(), StatusCode::BAD_REQUEST);

    let unknown = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/homoji/prs")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"homoji_id":"does-not-exist"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn homoji_pr_end_to_end_create_status_audit_and_metrics() {
    use axum::{Json, routing::{get, post}};
    use serde_json::json;

    let mock_gh = axum::Router::new()
        .route(
            "/repos/{owner}/{repo}/git/ref/heads/{branch}",
            get(|| async { Json(json!({ "object": { "sha": "abc123def456" } })) }),
        )
        .route(
            "/repos/{owner}/{repo}/git/refs",
            post(|| async { (StatusCode::CREATED, Json(json!({ "ref": "refs/heads/feat/homoji" }))) }),
        )
        .route(
            "/repos/{owner}/{repo}/contents/{*path}",
            get(|| async { (StatusCode::NOT_FOUND, Json(json!({ "message": "Not Found" }))) })
                .put(|| async { (StatusCode::CREATED, Json(json!({ "commit": { "sha": "commit123" } }))) }),
        )
        .route(
            "/repos/{owner}/{repo}/pulls",
            post(|| async {
                (
                    StatusCode::CREATED,
                    Json(json!({
                        "number": 42,
                        "html_url": "https://github.com/JZacharie/Togusa/pull/42",
                        "state": "open"
                    })),
                )
            }),
        )
        .route(
            "/repos/{owner}/{repo}/pulls/{number}/requested_reviewers",
            post(|| async { (StatusCode::CREATED, Json(json!({ "requested_reviewers": [] }))) }),
        )
        .route(
            "/repos/{owner}/{repo}/pulls/{number}",
            get(|| async {
                Json(json!({
                    "number": 42,
                    "html_url": "https://github.com/JZacharie/Togusa/pull/42",
                    "title": "feat(homoji): add Section 9 Shield",
                    "state": "closed",
                    "merged": true,
                    "updated_at": "2026-12-23T06:00:00Z"
                }))
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, mock_gh).await;
    });

    let app = test_app_with_github(&format!("http://{addr}"), Some("test-pat"));

    // Create homoji PR
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/homoji/prs")
                .header("content-type", "application/json")
                .header("x-togusa-user", "kusanagi")
                .body(Body::from(
                    r#"{"homoji_id":"section9-shield","description":"Add shield asset","reviewers":["JZacharie"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let created: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(created["pr_number"], 42);
    assert_eq!(created["pr_url"], "https://github.com/JZacharie/Togusa/pull/42");
    assert_eq!(created["status"], "open");
    assert_eq!(created["actor"], "kusanagi");
    assert!(created["reviewer_warning"].is_null());

    // Fetch live status (merged)
    let status_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/homoji/prs/JZacharie/Togusa/42")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let sbytes = axum::body::to_bytes(status_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let status: serde_json::Value = serde_json::from_slice(&sbytes).unwrap();
    assert_eq!(status["status"], "merged");

    // Verify tracked PR list reflects updated merged status
    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/homoji/prs")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let lbytes = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&lbytes).unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(list["prs"][0]["status"], "merged");

    // Verify audit log
    let audit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/homoji/audit")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let abytes = axum::body::to_bytes(audit_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let audit: serde_json::Value = serde_json::from_slice(&abytes).unwrap();
    assert_eq!(audit["entries"][0]["status"], "success");
    assert_eq!(audit["entries"][0]["pr_number"], 42);

    // Verify Prometheus metric
    let mresp = app
        .oneshot(Request::builder().uri("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mbytes = axum::body::to_bytes(mresp.into_body(), usize::MAX)
        .await
        .unwrap();
    let metrics = String::from_utf8(mbytes.to_vec()).unwrap();
    assert!(metrics.contains("homoji_pr_created_total 1"));
}

#[tokio::test]
async fn homoji_pr_propagates_github_error_and_records_failure() {
    use axum::{Json, routing::get};
    use serde_json::json;

    let mock_gh = axum::Router::new().route(
        "/repos/{owner}/{repo}/git/ref/heads/{branch}",
        get(|| async {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "message": "Reference does not exist" })),
            )
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, mock_gh).await;
    });

    let app = test_app_with_github(&format!("http://{addr}"), Some("test-pat"));
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/homoji/prs")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"homoji_id":"section9-shield"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let audit_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/homoji/audit")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(audit_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let audit: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(audit["entries"][0]["status"], "error");
}

#[tokio::test]
async fn bmad_endpoints_validate_required_payload_fields() {
    let app = test_app();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/moshi/bmad/interview")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"history":[]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/moshi/bmad/draft")
                .header("content-type", "application/json")
                .body(Body::from(r#"{}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/moshi/bmad/create")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"repo":"JZacharie/Togusa","title":"","body":""}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/moshi/bmad/attachments")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn t_p4_05_bmad_launch_creates_amaraki_mission_contract() {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    let mock_amaraki = Router::new().route(
        "/api/contracts",
        post(|Json(body): Json<Value>| async move {
            assert_eq!(body["competency"], "software-engineer");
            assert_eq!(body["sensitivity"], "standard");
            assert_eq!(body["skills"], json!(["mcp-git@1.2.0", "ruff-lint@1.0.0"]));
            assert_eq!(body["budget_cap_eur"], 0.75);
            Json(json!({
                "status": "accepted",
                "mission_id": body["mission_id"],
                "namespace": "s9-exec-standard"
            }))
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, mock_amaraki).await.unwrap();
    });

    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: "https://api.github.com".into(),
        github_token: None,
        amaraki_url: format!("http://{addr}"),
        amaraki_api_key: Some("test-key".into()),
        amaraki_auth_user: "admin".into(),
        amaraki_auth_password: String::new(),
        moshi_url: "http://moshi.local".into(),
        data_dir: "/tmp/togusa-test-p4-05".into(),
        cache_ttl: Duration::from_secs(10),
        http_timeout: Duration::from_secs(5),
        log_format: LogFormat::Pretty,
        rum_enabled: false,
        rum_client_token: None,
        rum_site: "o2-openobserve.p.zacharie.org".into(),
        rum_organization: "default".into(),
        rum_application_id: "togusa-web".into(),
        rum_service: "togusa".into(),
        rum_env: "test".into(),
        rum_api_version: "v1".into(),
        rum_insecure_http: false,
        homoji_target_repo: "JZacharie/Togusa".into(),
        homoji_base_branch: "main".into(),
        homoji_asset_dir: "assets/homoji".into(),
        homoji_catalog_path: None,
        openobserve_url: None,
        openobserve_org: "default".into(),
        openobserve_auth_header: None,
        harnesses_config_path: None,
        deepsic_api_key: None,
        mistral_api_key: None,
        github_oauth_enabled: false,
        github_oauth_client_id: None,
        github_oauth_client_secret: None,
        github_oauth_redirect_uri: None,
        github_oauth_base_url: "https://github.com".into(),
        github_oauth_allowed_emails: vec![],
        github_issue_target_repo: None,
        github_issue_creation_enabled: false,
    };
    let app = build_router(AppState::new(config).unwrap());

    // Invalid payload (missing acceptance_criteria and spec_markdown checkboxes) -> 400
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/bmad/int-42/launch")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"competency":"software-engineer","budget_cap_eur":0.75}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    // Valid payload -> 200 with mission_id
    let ok_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/bmad/int-42/launch")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_string(&json!({
                        "mission_id": "m-20261224-0042",
                        "competency": "software-engineer",
                        "skills": ["mcp-git@1.2.0", "ruff-lint@1.0.0"],
                        "sensitivity": "standard",
                        "budget_cap_eur": 0.75,
                        "spec_markdown": "## DoD\n- [ ] cargo test green\n- [ ] UAT signed",
                        "repo": "JZacharie/Togusa",
                        "title": "BMAD Mission"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(ok_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["mission_id"], "m-20261224-0042");
    assert_eq!(payload["contract"]["acceptance_criteria"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn t_p4_06_preprod_uat_gate_blocks_red_sit_and_agent_self_approval() {
    use axum::{Json, Router, routing::get};
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use tokio::net::TcpListener;

    let sit_green = Arc::new(AtomicBool::new(false));
    let sit_green_checks = sit_green.clone();

    let mock_github = Router::new()
        .route(
            "/repos/JZacharie/Togusa/pulls/7",
            get(|| async {
                Json(json!({
                    "number": 7,
                    "title": "Test PR",
                    "body": "Body",
                    "html_url": "https://github.com/JZacharie/Togusa/pull/7",
                    "state": "open",
                    "draft": false,
                    "mergeable": true,
                    "mergeable_state": "clean",
                    "head": { "ref": "feat/test", "sha": "abc123" },
                    "base": { "ref": "main" },
                    "additions": 10,
                    "deletions": 2,
                    "changed_files": 1,
                    "commits": 1,
                    "user": { "login": "JZacharie" }
                }))
            }),
        )
        .route(
            "/repos/JZacharie/Togusa/pulls/7/files",
            get(|| async {
                Json(json!([
                    { "filename": "src/routes/prs.rs", "status": "modified", "additions": 10, "deletions": 2 }
                ]))
            }),
        )
        .route(
            "/repos/JZacharie/Togusa/pulls/7/reviews",
            get(|| async { Json(json!([])) }),
        )
        .route(
            "/repos/JZacharie/Togusa/commits/abc123/check-runs",
            get(move || {
                let green = sit_green_checks.load(Ordering::SeqCst);
                async move {
                    let conclusion = if green { "success" } else { "failure" };
                    Json(json!({
                        "check_runs": [
                            { "name": "cargo-test-sit", "status": "completed", "conclusion": conclusion, "html_url": "https://ci.local/1" }
                        ]
                    }))
                }
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, mock_github).await.unwrap();
    });

    let app = test_app_with_github(&format!("http://{addr}"), Some("ghp_test"));

    // 1) Agent self-approval MUST be blocked -> 403 Forbidden
    let agent_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prs/JZacharie/Togusa/7/uat-approve")
                .header("content-type", "application/json")
                .header("x-actor-type", "agent")
                .body(Body::from(r#"{"approved_by":"agent-ishikawa","ux_notes":"auto"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(agent_resp.status(), StatusCode::FORBIDDEN);

    // 2) Red SIT check -> 409 Conflict
    let red_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prs/JZacharie--Togusa--7/uat-approve")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"approved_by":"joseph","ux_notes":"Looks good"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(red_resp.status(), StatusCode::CONFLICT);

    // 3) Green SIT check + human OIDC header -> 200 OK
    sit_green.store(true, Ordering::SeqCst);
    let ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/prs/JZacharie/Togusa/7/uat-approve")
                .header("content-type", "application/json")
                .header("x-oidc-user", "joseph@zacharie.org")
                .body(Body::from(r#"{"approved_by":"ignored","ux_notes":"UX validated on mobile & desktop"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(ok_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["approval"]["approved_by"], "joseph@zacharie.org");
    assert_eq!(payload["approval"]["sit_passed"], true);

    // 4) GET /uat reflects recorded approval
    let status_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/prs/JZacharie/Togusa/7/uat")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let sbytes = axum::body::to_bytes(status_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let spayload: Value = serde_json::from_slice(&sbytes).unwrap();
    assert_eq!(spayload["approved"], true);
}

#[tokio::test]
async fn t_p4_07_ld_scores_aggregates_openobserve_streams_and_handles_missing_config() {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    // 1) Without OPENOBSERVE_URL -> graceful unavailable payload (200)
    let app_unconfigured = test_app();
    let resp = app_unconfigured
        .oneshot(
            Request::builder()
                .uri("/api/reports/ld-scores")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(payload["telemetry_available"], false);

    // 2) With mock OpenObserve returning 3 streams -> computed metrics
    let mock_o2 = Router::new().route(
        "/api/default/_search",
        post(|Json(body): Json<Value>| async move {
            let sql = body["query"]["sql"].as_str().unwrap_or("");
            if sql.contains("antigravity_llm_usage") {
                Json(json!({
                    "hits": [
                        { "agent": "agent-ishikawa", "mission_id": "m-1", "cost_eur": 0.40, "status": "succeeded", "lead_time_min": 25.0 },
                        { "agent": "agent-ishikawa", "mission_id": "m-1", "cost_eur": 0.20, "status": "succeeded", "lead_time_min": 15.0 }
                    ]
                }))
            } else if sql.contains("antigravity_tool_calls") {
                Json(json!({
                    "hits": [
                        { "agent": "agent-ishikawa", "mission_id": "m-1", "call_count": 12 }
                    ]
                }))
            } else if sql.contains("ai_code_metrics") {
                Json(json!({
                    "hits": [
                        { "agent": "agent-ishikawa", "mission_id": "m-1", "sit_first_pass": true, "rework": false }
                    ]
                }))
            } else {
                Json(json!({ "hits": [] }))
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, mock_o2).await.unwrap();
    });

    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: "https://api.github.com".into(),
        github_token: None,
        amaraki_url: "http://amaraki.local".into(),
        amaraki_api_key: None,
        amaraki_auth_user: "admin".into(),
        amaraki_auth_password: String::new(),
        moshi_url: "http://moshi.local".into(),
        data_dir: "/tmp/togusa-test-p4-07".into(),
        cache_ttl: Duration::from_secs(10),
        http_timeout: Duration::from_secs(5),
        log_format: LogFormat::Pretty,
        rum_enabled: false,
        rum_client_token: None,
        rum_site: "o2-openobserve.p.zacharie.org".into(),
        rum_organization: "default".into(),
        rum_application_id: "togusa-web".into(),
        rum_service: "togusa".into(),
        rum_env: "test".into(),
        rum_api_version: "v1".into(),
        rum_insecure_http: false,
        homoji_target_repo: "JZacharie/Togusa".into(),
        homoji_base_branch: "main".into(),
        homoji_asset_dir: "assets/homoji".into(),
        homoji_catalog_path: None,
        openobserve_url: Some(format!("http://{addr}")),
        openobserve_org: "default".into(),
        openobserve_auth_header: None,
        harnesses_config_path: None,
        deepsic_api_key: None,
        mistral_api_key: None,
        github_oauth_enabled: false,
        github_oauth_client_id: None,
        github_oauth_client_secret: None,
        github_oauth_redirect_uri: None,
        github_oauth_base_url: "https://github.com".into(),
        github_oauth_allowed_emails: vec![],
        github_issue_target_repo: None,
        github_issue_creation_enabled: false,
    };
    let app = build_router(AppState::new(config).unwrap());

    let ok_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/reports/ld-scores?agent=ishikawa")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let ok_bytes = axum::body::to_bytes(ok_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let ok_payload: Value = serde_json::from_slice(&ok_bytes).unwrap();
    assert_eq!(ok_payload["telemetry_available"], true);
    let row = &ok_payload["scores"][0];
    assert_eq!(row["agent"], "agent-ishikawa");
    assert_eq!(row["mission_id"], "m-1");
    assert_eq!(row["cost_per_success_eur"], 0.3);
    assert_eq!(row["lead_time_min"], 20.0);
    assert_eq!(row["sit_first_pass_rate"], 1.0);
    assert_eq!(row["rework_rate"], 0.0);
    assert_eq!(row["tool_calls"], 12);
    assert_eq!(row["recommended_skill_tuning"], "Optimal — keep current skill profile");
}

#[tokio::test]
async fn harnesses_endpoints_expose_opencode_and_kirokli_and_allow_registration() {
    let app = test_app();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/harnesses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let harnesses = payload["harnesses"].as_array().unwrap();
    assert!(harnesses.iter().any(|h| h["name"] == "opencode" && h["repo_url"] == "https://github.com/earendil-works/pi"));
    assert!(harnesses.iter().any(|h| h["name"] == "kirokli" && h["repo_url"] == "https://kiro.dev/fr/cli/"));

    // Invalid harness name -> 400
    let bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/harnesses")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"name":"bad name!","repo_url":"https://example.com","entrypoint":"run"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // Valid custom harness registration -> 201
    let ok = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/harnesses")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"name":"custom-pi","display_name":"Custom Pi","repo_url":"https://github.com/earendil-works/pi","entrypoint":"togusa-harness-runner opencode --model {{model}}"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn secrets_endpoints_manage_deepsic_and_mistral_without_leaking_plaintext() {
    let app = test_app();

    // Update DEEPSIC_API_KEY
    let put_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/secrets/DEEPSIC_API_KEY")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"value":"ds-secret-token-4242"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(put_resp.status(), StatusCode::OK);
    let put_bytes = axum::body::to_bytes(put_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let put_str = String::from_utf8(put_bytes.to_vec()).unwrap();
    assert!(!put_str.contains("ds-secret-token-4242"));
    let put_json: serde_json::Value = serde_json::from_str(&put_str).unwrap();
    assert_eq!(put_json["secret"]["configured"], true);
    assert_eq!(put_json["secret"]["masked_preview"], "••••4242");

    // GET /api/secrets lists both DEEPSIC_API_KEY and MISTRAL_API_KEY without plaintext
    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/secrets")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_bytes = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let list_str = String::from_utf8(list_bytes.to_vec()).unwrap();
    assert!(!list_str.contains("ds-secret-token-4242"));
    let list_json: serde_json::Value = serde_json::from_str(&list_str).unwrap();
    let secrets = list_json["secrets"].as_array().unwrap();
    assert!(secrets.iter().any(|s| s["env_var"] == "DEEPSIC_API_KEY" && s["configured"] == true));
    assert!(secrets.iter().any(|s| s["env_var"] == "MISTRAL_API_KEY" && s["vault_path"] == "secret/togusa/mistral"));

    // Reject undeclared secret key -> 400
    let bad_resp = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/secrets/UNKNOWN_KEY")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"value":"abc12345"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn quota_overview_and_usage_track_puncode_free_llms_and_kirokli() {
    let app = test_app();

    // Record usage on puncode free LLM
    let free_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/quota/usage")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"provider_type":"free-llm","model_id":"puncode/qwen3-coder-free","tokens":250000,"requests":10}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(free_resp.status(), StatusCode::OK);

    // Record usage on kirokli
    let kiro_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/quota/usage")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"provider_type":"kirokli","tokens":50000,"requests":4}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(kiro_resp.status(), StatusCode::OK);

    // Fetch unified quota overview
    let overview_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/quota/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(overview_resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(overview_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let overview: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(overview["kirokli"]["used_tokens_5h"], 50000);
    assert_eq!(overview["kirokli"]["calls_5h"], 4);
    let free_llms = overview["free_llms"].as_array().unwrap();
    let qwen = free_llms
        .iter()
        .find(|m| m["id"] == "puncode/qwen3-coder-free")
        .unwrap();
    assert_eq!(qwen["used_tokens_24h"], 250000);
    assert_eq!(qwen["used_requests_24h"], 10);
    assert_eq!(qwen["remaining_percent"], 75.0);
}

#[tokio::test]
async fn launch_agent_with_opencode_harness_and_free_llm_injects_secret_refs() {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    let mock_amaraki = Router::new().route(
        "/api/v1/trigger",
        post(|Json(body): Json<Value>| async move {
            assert_eq!(body["agent"], "opencode-pi");
            assert_eq!(body["context"]["harness"]["name"], "opencode");
            assert_eq!(body["context"]["harness"]["repo_url"], "https://github.com/earendil-works/pi");
            assert_eq!(body["context"]["llm"]["model"], "puncode/qwen3-coder-free");
            assert_eq!(body["context"]["llm"]["provider_type"], "free-llm");
            let refs = body["context"]["secret_refs"].as_array().unwrap();
            assert!(refs.iter().any(|r| r["env_var"] == "DEEPSIC_API_KEY" && r["configured"] == true));
            assert!(refs.iter().any(|r| r["env_var"] == "MISTRAL_API_KEY" && r["configured"] == true));
            Json(json!({
                "status": "queued",
                "job_id": "job-opencode-99"
            }))
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, mock_amaraki).await.unwrap();
    });

    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: "https://api.github.com".into(),
        github_token: None,
        amaraki_url: format!("http://{addr}"),
        amaraki_api_key: Some("test-key".into()),
        amaraki_auth_user: "admin".into(),
        amaraki_auth_password: String::new(),
        moshi_url: "http://moshi.local".into(),
        data_dir: "/tmp/togusa-test-harness".into(),
        cache_ttl: Duration::from_secs(10),
        http_timeout: Duration::from_secs(5),
        log_format: LogFormat::Pretty,
        rum_enabled: false,
        rum_client_token: None,
        rum_site: "o2-openobserve.p.zacharie.org".into(),
        rum_organization: "default".into(),
        rum_application_id: "togusa-web".into(),
        rum_service: "togusa".into(),
        rum_env: "test".into(),
        rum_api_version: "v1".into(),
        rum_insecure_http: false,
        homoji_target_repo: "JZacharie/Togusa".into(),
        homoji_base_branch: "main".into(),
        homoji_asset_dir: "assets/homoji".into(),
        homoji_catalog_path: None,
        openobserve_url: None,
        openobserve_org: "default".into(),
        openobserve_auth_header: None,
        harnesses_config_path: None,
        deepsic_api_key: Some("ds-test-secret-0001".into()),
        mistral_api_key: Some("ms-test-secret-0002".into()),
        github_oauth_enabled: false,
        github_oauth_client_id: None,
        github_oauth_client_secret: None,
        github_oauth_redirect_uri: None,
        github_oauth_base_url: "https://github.com".into(),
        github_oauth_allowed_emails: vec![],
        github_issue_target_repo: None,
        github_issue_creation_enabled: false,
    };
    let app = build_router(AppState::new(config).unwrap());

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/agents/launch")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"harness":"opencode","model":"puncode/qwen3-coder-free","repo":"JZacharie/Togusa","instruction":"Implement feature X"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let body_str = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(!body_str.contains("ds-test-secret-0001"));
    assert!(!body_str.contains("ms-test-secret-0002"));
    let payload: Value = serde_json::from_str(&body_str).unwrap();
    assert_eq!(payload["ok"], true);
    assert_eq!(payload["harness"], "opencode");
    assert_eq!(payload["model"], "puncode/qwen3-coder-free");
    assert_eq!(payload["amaraki"]["job_id"], "job-opencode-99");
}

#[tokio::test]
async fn github_oauth_flow_and_private_issue_creation_e2e() {
    use axum::{
        Json, Router,
        routing::{get, post},
    };
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use tokio::net::TcpListener;

    let allow_cedric = Arc::new(AtomicBool::new(true));
    let allow_cedric_emails = allow_cedric.clone();

    let mock_github = Router::new()
        .route(
            "/login/oauth/access_token",
            post(|| async {
                Json(json!({
                    "access_token": "gho_mock_token_123",
                    "token_type": "bearer",
                    "scope": "read:user user:email"
                }))
            }),
        )
        .route(
            "/user",
            get(|| async {
                Json(json!({
                    "login": "choarau",
                    "name": "Cedric Hoarau",
                    "avatar_url": "https://avatars.githubusercontent.com/u/12345",
                    "email": null
                }))
            }),
        )
        .route(
            "/user/emails",
            get(move || {
                let is_cedric = allow_cedric_emails.load(Ordering::SeqCst);
                async move {
                    if is_cedric {
                        Json(json!([
                            { "email": "hoaruc@hotmail.com", "verified": true, "primary": true }
                        ]))
                    } else {
                        Json(json!([
                            { "email": "intruder@example.com", "verified": true, "primary": true }
                        ]))
                    }
                }
            }),
        )
        .route(
            "/repos/JZacharie/togusa-cedric-review/issues",
            post(|Json(body): Json<Value>| async move {
                (
                    StatusCode::CREATED,
                    Json(json!({
                        "number": 42,
                        "title": body["title"],
                        "body": body["body"],
                        "html_url": "https://github.com/JZacharie/togusa-cedric-review/issues/42",
                        "state": "open",
                        "user": { "login": "choarau" },
                        "labels": (body["labels"].as_array().cloned().unwrap_or_default())
                            .into_iter()
                            .map(|l| json!({ "name": l }))
                            .collect::<Vec<_>>()
                    })),
                )
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mock_base = format!("http://{addr}");
    tokio::spawn(async move {
        axum::serve(listener, mock_github).await.unwrap();
    });

    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa-cedric.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: mock_base.clone(),
        github_token: Some("ghp_server_token".into()),
        amaraki_url: "http://amaraki.amaraki.svc.cluster.local".into(),
        amaraki_api_key: None,
        amaraki_auth_user: "admin".into(),
        amaraki_auth_password: String::new(),
        moshi_url: "http://moshi.moshi.svc.cluster.local:8998".into(),
        data_dir: "/tmp/togusa-test".into(),
        cache_ttl: Duration::from_secs(10),
        http_timeout: Duration::from_secs(5),
        log_format: LogFormat::Pretty,
        rum_enabled: false,
        rum_client_token: None,
        rum_site: "o2-openobserve.p.zacharie.org".into(),
        rum_organization: "default".into(),
        rum_application_id: "togusa-web".into(),
        rum_service: "togusa".into(),
        rum_env: "test".into(),
        rum_api_version: "v1".into(),
        rum_insecure_http: false,
        homoji_target_repo: "JZacharie/Togusa".into(),
        homoji_base_branch: "main".into(),
        homoji_asset_dir: "assets/homoji".into(),
        homoji_catalog_path: None,
        openobserve_url: None,
        openobserve_org: "default".into(),
        openobserve_auth_header: None,
        harnesses_config_path: None,
        deepsic_api_key: None,
        mistral_api_key: None,
        github_oauth_enabled: true,
        github_oauth_client_id: Some("mock-client-id".into()),
        github_oauth_client_secret: Some("mock-client-secret".into()),
        github_oauth_redirect_uri: Some(
            "https://togusa-cedric.p.zacharie.org/api/auth/github/callback".into(),
        ),
        github_oauth_base_url: mock_base,
        github_oauth_allowed_emails: vec!["hoaruc@hotmail.com".into()],
        github_issue_target_repo: Some("JZacharie/togusa-cedric-review".into()),
        github_issue_creation_enabled: true,
    };
    let app = build_router(AppState::new(config).unwrap());

    // 1. Auth status unauthenticated
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let status: Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(status["oauthEnabled"], true);
    assert_eq!(status["authenticated"], false);
    assert_eq!(status["targetIssueRepo"], "JZacharie/togusa-cedric-review");

    // 2. Creating an issue without session fails with 401
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/issues")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"title":"Unauthorized issue"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 3. Invalid CSRF state fails with 400
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/github/callback?code=abc&state=bad-state")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // 4. Denied email fails with 403
    allow_cedric.store(false, Ordering::SeqCst);
    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/github/login")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::TEMPORARY_REDIRECT);
    let loc = login_resp
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    let bad_email_state = loc.split("state=").nth(1).unwrap().to_string();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/auth/github/callback?code=code1&state={bad_email_state}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 5. Allowed email succeeds and issues session cookie
    allow_cedric.store(true, Ordering::SeqCst);
    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/github/login")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let loc = login_resp
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap();
    let ok_state = loc.split("state=").nth(1).unwrap().to_string();
    let cb_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/auth/github/callback?code=code2&state={ok_state}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cb_resp.status(), StatusCode::SEE_OTHER);
    let set_cookie = cb_resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(set_cookie.contains("togusa_session="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("Secure"));
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

    // 6. Authenticated issue creation creates issue in JZacharie/togusa-cedric-review
    let create_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/issues")
                .header("content-type", "application/json")
                .header("cookie", &cookie_pair)
                .body(Body::from(
                    r#"{"title":"UX feedback drawer","body":"Improve spacing","labels":["ux","review"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let created: Value = serde_json::from_slice(
        &axum::body::to_bytes(create_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(created["number"], 42);
    assert_eq!(created["repo"], "JZacharie/togusa-cedric-review");
    assert_eq!(created["createdBy"], "choarau");
    assert_eq!(
        created["htmlUrl"],
        "https://github.com/JZacharie/togusa-cedric-review/issues/42"
    );

    // 7. Validation rejects empty title
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/issues")
                .header("content-type", "application/json")
                .header("cookie", &cookie_pair)
                .body(Body::from(r#"{"title":"   "}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    // 8. Logout invalidates session
    let logout_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header("cookie", &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_resp.status(), StatusCode::OK);

    let after_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/status")
                .header("cookie", &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let after: Value = serde_json::from_slice(
        &axum::body::to_bytes(after_resp.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(after["authenticated"], false);

    // 9. Metrics endpoint exposes OAuth and issue creation counters
    let metrics_resp = app
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_resp.status(), StatusCode::OK);
    let metrics_text = String::from_utf8(
        axum::body::to_bytes(metrics_resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(metrics_text.contains("togusa_oauth_login_total{status=\"success\"} 1"));
    assert!(metrics_text.contains("togusa_oauth_login_total{status=\"denied\"} 1"));
    assert!(metrics_text.contains("togusa_oauth_login_total{status=\"error\"} 1"));
    assert!(metrics_text.contains("togusa_oauth_logout_total 1"));
    assert!(metrics_text.contains("togusa_issue_create_total{status=\"success\"} 1"));
    assert!(metrics_text.contains("togusa_issue_create_total{status=\"unauthorized\"} 1"));
    assert!(metrics_text.contains("togusa_issue_create_total{status=\"error\"} 1"));
}
