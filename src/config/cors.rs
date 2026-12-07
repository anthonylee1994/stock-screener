//! CORS for the API routes. The framework has no CORS support, so an
//! interceptor adds the headers and `OPTIONS` routes answer the preflight.

use std::sync::Arc;

use framework::exception::Exception;
use framework::http::HeaderName;
use framework::http::HeaderValue;
use framework::web::request::Request;
use framework::web::response::Response;
use framework::web::router::Next;

use crate::app::AppState;

const ALLOW_ORIGIN: HeaderName = HeaderName::from_static("access-control-allow-origin");
const ALLOW_METHODS: HeaderName = HeaderName::from_static("access-control-allow-methods");
const ALLOW_HEADERS: HeaderName = HeaderName::from_static("access-control-allow-headers");
const MAX_AGE: HeaderName = HeaderName::from_static("access-control-max-age");
const ANY: HeaderValue = HeaderValue::from_static("*");
const NO_MAX_AGE: HeaderValue = HeaderValue::from_static("0");

pub async fn cors(
    _state: Arc<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, Exception> {
    let response = next.run(request).await?;
    Ok(with_cors_headers(response))
}

pub async fn preflight(_state: Arc<AppState>, _request: Request) -> Result<Response, Exception> {
    Ok(with_cors_headers(Response::empty()))
}

fn with_cors_headers(response: Response) -> Response {
    response
        .header(ALLOW_ORIGIN, ANY)
        .header(ALLOW_METHODS, ANY)
        .header(ALLOW_HEADERS, ANY)
        .header(MAX_AGE, NO_MAX_AGE)
}
