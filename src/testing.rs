//! Test server for the end-to-end tests: the real router on a loopback port.

use std::sync::Arc;
use std::time::Duration;

use framework::exception::Exception;
use framework::http::APPLICATION_JSON;
use framework::http::HttpClient;
use framework::http::HttpClientConfig;
use framework::http::HttpRequest;
use framework::http::HttpResponse;
use framework::http::Method;
use framework::system::CancellationToken;
use framework::web::server::HttpServer;
use framework::web::server::HttpServerConfig;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::sleep;
use tokio::time::timeout;

use crate::app::AppState;
use crate::routes;

pub struct TestServer {
    pub url: String,
    shutdown_signal: CancellationToken,
    task: JoinHandle<()>,
}

impl TestServer {
    pub async fn start(state: Arc<AppState>) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("failed to bind");
        let url = format!(
            "http://{}",
            listener.local_addr().expect("failed to get local address")
        );
        let shutdown_signal = CancellationToken::new();
        let server = HttpServer::new(HttpServerConfig::default());
        let task = tokio::spawn(server.start_with_listener(
            listener,
            routes::api::routes(state),
            shutdown_signal.clone(),
        ));
        let server = TestServer {
            url,
            shutdown_signal,
            task,
        };

        timeout(Duration::from_secs(5), async {
            let client = client();
            loop {
                assert!(
                    !server.task.is_finished(),
                    "http server exited before becoming ready"
                );
                if let Ok(response) = get(&client, server.url("/health-check")).await
                    && response.status == 200
                {
                    return;
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("http server did not start");

        server
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    pub async fn shutdown(&mut self) {
        self.shutdown_signal.cancel();
        timeout(Duration::from_secs(5), &mut self.task)
            .await
            .expect("http server did not stop")
            .expect("http server task failed");
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown_signal.cancel();
        self.task.abort();
    }
}

pub fn client() -> HttpClient {
    HttpClient::new(HttpClientConfig {
        timeout: Duration::from_secs(5),
        ..Default::default()
    })
}

pub async fn get(client: &HttpClient, url: String) -> Result<HttpResponse, Exception> {
    client.execute(HttpRequest::new(Method::GET, url)?).await
}

pub async fn post_json(
    client: &HttpClient,
    url: String,
    body: &str,
) -> Result<HttpResponse, Exception> {
    let mut request = HttpRequest::new(Method::POST, url)?;
    request.body(body.to_owned(), APPLICATION_JSON);
    client.execute(request).await
}
