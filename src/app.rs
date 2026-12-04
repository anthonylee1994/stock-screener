//! Web application wiring.

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::routes;
use crate::services::api::screener_service::ScreenerService;
use crate::utils::stock_database::StockDatabase;

/// Logging for the `update_stocks` binary; the server logs through Laravel.
pub fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_services(|app| {
            app.singleton(async |_app| {
                let database = StockDatabase::default();
                database.initialize()?;
                Ok(ScreenerService::new(
                    database,
                    std::env::var("API_TOKEN").ok(),
                ))
            });
        })
        .with_routing(|routing, _| {
            // Unprefixed, stateless routes keep the existing `/screener` and `/auth` URLs.
            routing.routes(routes::api::routes).health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}
