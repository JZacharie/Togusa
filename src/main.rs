use togusa::config::{Config, LogFormat};
use togusa::routes::build_router;
use togusa::state::AppState;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env().map_err(|e| format!("Configuration error: {e}"))?;
    init_tracing(config.log_format);

    let addr = config.bind_addr().map_err(|e| format!("Bind error: {e}"))?;
    let owner = config.github_owner.clone();
    let has_token = config.has_server_token();
    let cache_ttl_secs = config.cache_ttl.as_secs();

    let state = AppState::new(config)?;
    let app = build_router(state);

    let listener = TcpListener::bind(addr).await?;
    tracing::info!(
        %addr,
        owner = %owner,
        token_configured = has_token,
        cache_ttl_secs,
        version = env!("CARGO_PKG_VERSION"),
        "togusa started"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("togusa shutdown complete");
    Ok(())
}

fn init_tracing(format: LogFormat) {
    let filter = EnvFilter::try_from_env("LOG_LEVEL")
        .or_else(|_| EnvFilter::try_from_default_env())
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info"));

    match format {
        LogFormat::Json => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .json()
                .with_current_span(false)
                .init();
        }
        LogFormat::Pretty => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .compact()
                .init();
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => tracing::info!("received SIGINT, draining connections"),
        _ = terminate => tracing::info!("received SIGTERM, draining connections"),
    }
}
