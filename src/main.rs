use std::sync::Arc;

use app::api::router;
use app::config::AppConfig;
use app::db::{Store, connect};
use app::service::TodoService;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let config = AppConfig::from_env();
    let pool = connect(&config.database_url)
        .await
        .expect("the database must open at start-up");
    let service = Arc::new(TodoService::new(Store::new(pool)));

    let listener = tokio::net::TcpListener::bind(&config.bind_addr)
        .await
        .expect("the listen address must be free at start-up");
    info!(addr = %config.bind_addr, "todo list app listening");
    axum::serve(listener, router(service))
        .await
        .expect("the server must run");
}
