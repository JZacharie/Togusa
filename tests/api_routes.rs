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
