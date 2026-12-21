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
    let config = Config {
        host: "127.0.0.1".into(),
        port: 8080,
        base_url: "https://togusa.p.zacharie.org".into(),
        github_owner: "JZacharie".into(),
        github_api_base: "https://api.github.com".into(),
        github_token: None,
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
