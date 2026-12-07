//! Web application wiring.

use std::sync::Arc;
use std::time::Duration;

use framework::appender::ConsoleAppender;
use framework::system::DefaultEnv;
use framework::system::System;
use framework::web::server::HttpServer;
use framework::web::server::HttpServerConfig;

use crate::routes;
use crate::services::api::screener_service::ScreenerService;
use crate::utils::stock_database::StockDatabase;

/// State every route handler is bound to.
pub type AppState = ScreenerService<StockDatabase>;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: &str = "8000";

/// Logging for the services and the `update_stocks` binary; request logging
/// goes through the framework appender.
pub fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

fn bind_address() -> String {
    let host = std::env::var("SERVER_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_owned());
    let port = std::env::var("SERVER_PORT").unwrap_or_else(|_| DEFAULT_PORT.to_owned());
    format!("{host}:{port}")
}

/// Opens the configured SQLite snapshot; the schema is created when missing.
fn state() -> Arc<AppState> {
    let database = StockDatabase::default();
    database.initialize().expect("stock database initializes");
    Arc::new(ScreenerService::new(
        database,
        std::env::var("API_TOKEN").ok(),
    ))
}

pub async fn run() {
    dotenvy::dotenv().ok();
    init_logging();

    let mut system = System::init(env!("CARGO_PKG_NAME"), DefaultEnv).await;
    let http_server = HttpServer::new(HttpServerConfig {
        bind_address: bind_address(),
        shutdown_delay: Duration::ZERO,
        ..Default::default()
    });
    system.add_metrics(http_server.metrics());

    let system = system.start_logger(ConsoleAppender);
    system.start_service(|token| http_server.start(routes::api::routes(state()), token));

    system.wait().await;
    system.shutdown_logger().await;
}
