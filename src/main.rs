use ai_healthcare::api::{AppState, build_router};
use ai_healthcare::storage::{DEFAULT_DATABASE_URL, Database};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    let db = Arc::new(Database::connect(&database_url).await?);
    let state = AppState {
        db,
        pending_2fa: Arc::new(Mutex::new(None)),
        ocr_semaphore: Arc::new(tokio::sync::Semaphore::new(1)),
    };

    let app = build_router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!("AI-Healthcare dashboard listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
