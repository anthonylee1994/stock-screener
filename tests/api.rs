//! End-to-end checks against the real router and a temporary SQLite file.

use app::models::StockRow;
use app::services::api::screener_service::ScreenerService;
use app::utils::stock_database::StockDatabase;
use laravel::testing::prelude::*;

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
fn seed(app: &Application, name: &str) {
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

    app.swap(ScreenerService::new(database, Some(API_TOKEN.to_string())));
}

#[laravel::test]
async fn rejects_a_request_without_the_api_token(app: Application) {
    seed(&app, "no-token");

    app.get("/screener")
        .await
        .assert_status(401)
        .assert_json(json!({"error": "Unauthorized"}));
}

#[laravel::test]
async fn returns_the_full_page_sorted_by_total_score(app: Application) {
    seed(&app, "full-page");

    app.get(format!("/screener?api_token={API_TOKEN}"))
        .await
        .assert_ok()
        .assert_json_path("count", 3)
        .assert_json_path("limit", 100)
        .assert_json_path("offset", 0)
        .assert_json_path("has_more", false)
        .assert_json_path("next_offset", serde_json::Value::Null)
        .assert_json_path("data.0.ticker", "AAPL")
        .assert_json_path("data.1.ticker", "MSFT")
        .assert_json_path("data.2.ticker", "NVDA")
        .assert_json_path("data.0.name", "Apple Inc")
        .assert_json_path("data.0.fundamental.fundamental_score", 90.0)
        .assert_json_path("data.0.technical.technical_score", 80.0);
}

#[laravel::test]
async fn paginates_with_limit_and_offset(app: Application) {
    seed(&app, "paginate");

    app.get(format!("/screener?api_token={API_TOKEN}&limit=2"))
        .await
        .assert_json_path("has_more", true)
        .assert_json_path("next_offset", 2)
        .assert_json_count_at("data", 2);

    app.get(format!("/screener?api_token={API_TOKEN}&limit=2&offset=2"))
        .await
        .assert_json_path("has_more", false)
        .assert_json_path("data.0.ticker", "NVDA");
}

#[laravel::test]
async fn filters_by_potential_stock_search_and_ticker(app: Application) {
    seed(&app, "filters");

    app.get(format!(
        "/screener?api_token={API_TOKEN}&potential_stock=true"
    ))
    .await
    .assert_json_path("count", 2);

    app.get(format!("/screener?api_token={API_TOKEN}&search=microsoft"))
        .await
        .assert_json_path("data.0.ticker", "MSFT");

    app.get(format!("/screener?api_token={API_TOKEN}&tickers=nvda,aapl"))
        .await
        .assert_json_path("count", 2);
}

#[laravel::test]
async fn sorts_ascending_when_asked(app: Application) {
    seed(&app, "ascend");

    app.get(format!(
        "/screener?api_token={API_TOKEN}&order=total_score&ascend=true"
    ))
    .await
    .assert_json_path("data.0.ticker", "NVDA");
}

#[laravel::test]
async fn reports_whether_a_token_is_valid(app: Application) {
    seed(&app, "auth");

    app.post("/auth")
        .json(json!({"api_token": API_TOKEN}))
        .await
        .assert_json(json!({"authorized": true}));
}
