//! HTTP route handlers.

use std::collections::HashMap;
use std::sync::Arc;

use framework::exception::Exception;
use framework::http::StatusCode;
use framework::task::block_in_place;
use framework::web::request::Request;
use framework::web::response::Response;
use serde_json::{Value, json};

use crate::app::AppState;
use crate::services::api::screener_request::Payload;

/// Query parameters first, then a JSON body if one was sent, so the body wins.
fn get_request_payload(query: HashMap<String, String>, body: &[u8]) -> Payload {
    let mut payload = Payload::new();
    for (key, value) in query {
        payload.insert(key, Value::String(value));
    }
    if let Ok(Value::Object(body)) = serde_json::from_slice::<Value>(body) {
        payload.extend(body);
    }
    payload
}

/// A repeated query parameter keeps its last value; the framework rejects a
/// duplicate key when it deserializes straight into a map.
fn query_map(pairs: Vec<(String, String)>) -> HashMap<String, String> {
    pairs.into_iter().collect()
}

async fn request_payload(request: &mut Request) -> Result<Payload, Exception> {
    let query: Vec<(String, String)> = request.query()?;
    let body = request.body().await?;
    Ok(get_request_payload(query_map(query), &body))
}

fn json_response(value: &Value, status: StatusCode) -> Result<Response, Exception> {
    Response::json(value).map(|response| response.status(status))
}

pub async fn screener(state: Arc<AppState>, mut request: Request) -> Result<Response, Exception> {
    let payload = request_payload(&mut request).await?;
    if !state.is_authorized(&payload) {
        return json_response(&json!({"error": "Unauthorized"}), StatusCode::UNAUTHORIZED);
    }

    // SQLite is blocking, the framework runs it off the worker thread inside this action.
    match block_in_place(|| state.get_screener_response(&payload)) {
        Ok(response) => json_response(&response, StatusCode::OK),
        Err(error) => {
            tracing::error!("讀取 stocks table 失敗: {}", error);
            json_response(
                &json!({"error": "Internal Server Error"}),
                StatusCode::INTERNAL_SERVER_ERROR,
            )
        }
    }
}

pub async fn auth(state: Arc<AppState>, mut request: Request) -> Result<Response, Exception> {
    let payload = request_payload(&mut request).await?;
    json_response(
        &json!({"authorized": state.is_authorized(&payload)}),
        StatusCode::OK,
    )
}

/// Health check; the framework also answers `/health-check` on its own.
pub async fn up(_state: Arc<AppState>, _request: Request) -> Result<Response, Exception> {
    Ok(Response::empty().status(StatusCode::OK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_the_json_body_override_query_parameters() {
        let query = HashMap::from([
            ("limit".to_string(), "10".to_string()),
            ("sector".to_string(), "Technology".to_string()),
        ]);
        let body = br#"{"limit": 25}"#;

        let payload = get_request_payload(query, body);

        assert_eq!(payload["limit"], 25);
        assert_eq!(payload["sector"], "Technology");
    }

    #[test]
    fn keeps_the_last_value_of_a_repeated_query_parameter() {
        let pairs = vec![
            ("tickers".to_string(), "aapl".to_string()),
            ("tickers".to_string(), "nvda".to_string()),
        ];

        let payload = get_request_payload(query_map(pairs), b"");

        assert_eq!(payload["tickers"], "nvda");
    }

    #[test]
    fn ignores_a_body_that_is_not_a_json_object() {
        let query = HashMap::from([("limit".to_string(), "10".to_string())]);

        let payload = get_request_payload(query, b"not json");

        assert_eq!(payload["limit"], "10");
    }
}
