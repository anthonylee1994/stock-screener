//! End-to-end checks against the real router and a temporary SQLite file.

use std::sync::Arc;

use app::models::StockRow;
use app::services::api::screener_service::ScreenerService;
use app::testing::TestServer;
use app::testing::client;
use app::testing::get;
use app::testing::post_json;
use app::utils::stock_database::StockDatabase;
use framework::http::HttpRequest;
use framework::http::HttpResponse;
use framework::http::Method;
use framework::json;
use serde_json::Value;
use serde_json::json;

const API_TOKEN: &str = "test-token";

fn stock(ticker: &str, company: &str, total_score: f64, potential: bool) -> StockRow {
    StockRow {
        company: Some(company.to_string()),
        sector: Some("Technology".to_string()),
        market_cap: Some(3_000_000_000_000.0),
        volume: Some(10_000_000.0),
        price: Some(100.0),
        change: Some(2.0),
        fundamental_score: Some(90.0),
        technical_score: Some(80.0),
        total_score: Some(total_score),
        potential_stock: Some(potential),
        ..StockRow::with_ticker(ticker)
    }
}

/// Each test gets its own database file so the suite can run in parallel.
async fn start_server(name: &str) -> TestServer {
    let path = std::env::temp_dir()
        .join("stock-screener-tests")
        .join(format!("api-{name}.sqlite"));
    let _ = std::fs::remove_file(&path);
    let database = StockDatabase::new(&path);
    database.initialize().expect("database initializes");
    database
        .replace_scored_stocks(vec![
            stock("AAPL", "Apple Inc", 90.0, true),
            stock("MSFT", "Microsoft Corp", 80.0, false),
            stock("NVDA", "NVIDIA Corp", 70.0, true),
        ])
        .expect("stocks are stored");

    TestServer::start(Arc::new(ScreenerService::new(
        database,
        Some(API_TOKEN.to_string()),
    )))
    .await
}

fn json_body(response: &HttpResponse) -> Value {
    json::from_json(response.text().expect("response is text")).expect("response is json")
}

#[tokio::test(flavor = "multi_thread")]
async fn rejects_a_request_without_the_api_token() {
    let mut server = start_server("no-token").await;
    let client = client();

    let response = get(&client, server.url("/screener"))
        .await
        .expect("request succeeds");

    assert_eq!(response.status, 401);
    assert_eq!(json_body(&response), json!({"error": "Unauthorized"}));
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn returns_the_full_page_sorted_by_total_score() {
    let mut server = start_server("full-page").await;
    let client = client();

    let response = get(
        &client,
        server.url(&format!("/screener?api_token={API_TOKEN}")),
    )
    .await
    .expect("request succeeds");

    assert_eq!(response.status, 200);
    let body = json_body(&response);
    assert_eq!(body["count"], 3);
    assert_eq!(body["limit"], 100);
    assert_eq!(body["offset"], 0);
    assert_eq!(body["has_more"], false);
    assert_eq!(body["next_offset"], Value::Null);
    assert_eq!(body["data"][0]["ticker"], "AAPL");
    assert_eq!(body["data"][1]["ticker"], "MSFT");
    assert_eq!(body["data"][2]["ticker"], "NVDA");
    assert_eq!(body["data"][0]["name"], "Apple Inc");
    assert_eq!(body["data"][0]["fundamental"]["fundamental_score"], 90.0);
    assert_eq!(body["data"][0]["technical"]["technical_score"], 80.0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn paginates_with_limit_and_offset() {
    let mut server = start_server("paginate").await;
    let client = client();

    let first = get(
        &client,
        server.url(&format!("/screener?api_token={API_TOKEN}&limit=2")),
    )
    .await
    .expect("request succeeds");
    let first = json_body(&first);
    assert_eq!(first["has_more"], true);
    assert_eq!(first["next_offset"], 2);
    assert_eq!(first["data"].as_array().expect("data is an array").len(), 2);

    let second = get(
        &client,
        server.url(&format!("/screener?api_token={API_TOKEN}&limit=2&offset=2")),
    )
    .await
    .expect("request succeeds");
    let second = json_body(&second);
    assert_eq!(second["has_more"], false);
    assert_eq!(second["data"][0]["ticker"], "NVDA");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filters_by_potential_stock_search_and_ticker() {
    let mut server = start_server("filters").await;
    let client = client();

    let potential = get(
        &client,
        server.url(&format!(
            "/screener?api_token={API_TOKEN}&potential_stock=true"
        )),
    )
    .await
    .expect("request succeeds");
    assert_eq!(json_body(&potential)["count"], 2);

    let search = get(
        &client,
        server.url(&format!("/screener?api_token={API_TOKEN}&search=microsoft")),
    )
    .await
    .expect("request succeeds");
    assert_eq!(json_body(&search)["data"][0]["ticker"], "MSFT");

    let tickers = get(
        &client,
        server.url(&format!(
            "/screener?api_token={API_TOKEN}&tickers=nvda,aapl"
        )),
    )
    .await
    .expect("request succeeds");
    assert_eq!(json_body(&tickers)["count"], 2);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sorts_ascending_when_asked() {
    let mut server = start_server("ascend").await;
    let client = client();

    let response = get(
        &client,
        server.url(&format!(
            "/screener?api_token={API_TOKEN}&order=total_score&ascend=true"
        )),
    )
    .await
    .expect("request succeeds");

    assert_eq!(json_body(&response)["data"][0]["ticker"], "NVDA");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_whether_a_token_is_valid() {
    let mut server = start_server("auth").await;
    let client = client();

    let response = post_json(
        &client,
        server.url("/auth"),
        &json!({"api_token": API_TOKEN}).to_string(),
    )
    .await
    .expect("request succeeds");

    assert_eq!(json_body(&response), json!({"authorized": true}));
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn keeps_the_last_value_of_a_repeated_query_parameter() {
    let mut server = start_server("repeated").await;
    let client = client();

    let response = get(
        &client,
        server.url(&format!(
            "/screener?api_token=wrong&api_token={API_TOKEN}&tickers=msft&tickers=nvda,aapl"
        )),
    )
    .await
    .expect("request succeeds");

    let body = json_body(&response);
    assert_eq!(response.status, 200);
    assert_eq!(body["count"], 2);
    assert_eq!(body["data"][0]["ticker"], "AAPL");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_cors_preflight_and_health_checks() {
    let mut server = start_server("cors").await;
    let client = client();

    let preflight = HttpRequest::new(Method::OPTIONS, server.url("/screener")).expect("valid url");
    let preflight = client.execute(preflight).await.expect("request succeeds");
    assert_eq!(preflight.status, 204);
    assert_eq!(preflight.headers["access-control-allow-origin"], "*");
    assert_eq!(preflight.headers["access-control-allow-methods"], "*");
    assert_eq!(preflight.headers["access-control-allow-headers"], "*");

    let screener = get(
        &client,
        server.url(&format!("/screener?api_token={API_TOKEN}")),
    )
    .await
    .expect("request succeeds");
    assert_eq!(screener.headers["access-control-allow-origin"], "*");

    let up = get(&client, server.url("/up"))
        .await
        .expect("request succeeds");
    assert_eq!(up.status, 200);

    let health = get(&client, server.url("/health-check"))
        .await
        .expect("request succeeds");
    assert_eq!(health.status, 200);
    server.shutdown().await;
}
