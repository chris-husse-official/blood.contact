//! `reqwest` as it is: its own types and methods, with values of Blood's own as JSON.

use crate::NetError;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::net::TcpListener;
use tokio::task::{AbortHandle, JoinSet};

#[cfg_attr(blood, blood::expose)]
pub use reqwest::Client as Http;
#[cfg_attr(blood, blood::expose)]
pub use reqwest::RequestBuilder;
#[cfg_attr(blood, blood::expose)]
pub use reqwest::Response;

/// Not even a proxy that the environment names is asked.
#[cfg_attr(blood, blood::visible)]
pub fn http() -> Result<Http, reqwest::Error> {
    Http::builder().no_proxy().build()
}

/// `Http::post` takes any `IntoUrl`.
#[cfg_attr(blood, blood::visible)]
pub fn post(http: &Http, url: &str) -> RequestBuilder {
    http.post(url)
}

/// A whole exchange, as an `async` function that is generic itself.
#[cfg_attr(blood, blood::visible)]
pub async fn exchange<Q: Serialize + Sync, A: DeserializeOwned>(
    http: &Http,
    url: &str,
    question: &Q,
) -> Result<A, reqwest::Error> {
    // On a multi-threaded runtime, what follows an `.await` may run on another thread.
    tokio::task::yield_now().await;
    let response = http.post(url).json(question).send().await?;
    tokio::task::yield_now().await;
    response.error_for_status()?.json().await
}

/// The answer read as two types at once, and as one of them again.
#[cfg_attr(blood, blood::visible)]
pub async fn exchange_as_two<Q: Serialize + Sync, A: DeserializeOwned, B: DeserializeOwned>(
    http: &Http,
    url: &str,
    questions: &[Q],
) -> Result<(A, B, A), reqwest::Error> {
    let send = || async { http.post(url).json(questions).send().await?.error_for_status() };
    let (first, second) = tokio::try_join!(send(), send())?;
    Ok((first.json().await?, second.json().await?, send().await?.json().await?))
}

/// Answers each request with the body that it has.
#[cfg_attr(blood, blood::visible)]
pub struct Echo {
    port: u16,
    task: AbortHandle,
}

impl Echo {
    pub async fn listen() -> Result<Echo, NetError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let task = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                let answer = service_fn(async |request: hyper::Request<hyper::body::Incoming>| {
                    let kind = request.headers().get("content-type").cloned();
                    let is_json = kind.is_some_and(|kind| kind == "application/json");
                    let body = request.into_body().collect().await?.to_bytes();
                    let status = if is_json { 200 } else { 415 };
                    let answer = hyper::Response::builder().status(status).body(Full::<Bytes>::new(body));
                    Ok::<_, hyper::Error>(answer.expect("a valid status"))
                });
                let http = hyper::server::conn::http1::Builder::new();
                connections.spawn(http.serve_connection(TokioIo::new(stream), answer));
            }
        });
        Ok(Echo { port, task: task.abort_handle() })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for Echo {
    fn drop(&mut self) {
        self.task.abort();
    }
}
