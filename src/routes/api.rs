use std::sync::Arc;

use framework::http::Method;
use framework::web::router::Router;

use crate::app::AppState;
use crate::config::cors;
use crate::controllers::screener_controller as screener;

/// Unprefixed, stateless routes keep the existing `/screener` and `/auth` URLs.
/// The CORS interceptor wraps every route, including the preflight ones.
pub fn routes(state: Arc<AppState>) -> Router {
    Router::state(state)
        .intercept(cors::cors)
        .route(Method::GET, "/screener", screener::screener)
        .route(Method::OPTIONS, "/screener", cors::preflight)
        .route(Method::POST, "/auth", screener::auth)
        .route(Method::OPTIONS, "/auth", cors::preflight)
        .route(Method::GET, "/up", screener::up)
        .into()
}
