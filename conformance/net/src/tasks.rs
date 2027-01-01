//! Closures of Blood's as tasks, timers and servers of tokio: `tokio::spawn`, `spawn_blocking`, `interval` and `hyper`.

use crate::NetError;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::task::{AbortHandle, JoinHandle, JoinSet};

/// A task that gives a value of Blood's.
#[cfg_attr(blood, blood::expose(methods = [abort, is_finished]))]
pub type Task<T> = JoinHandle<T>;

/// `tokio::spawn`: the closure runs on a thread of the runtime.
#[cfg_attr(blood, blood::visible)]
pub async fn spawn_task<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    tokio::spawn(async move { work() })
}

/// The same after `ms`. A task that is stopped before drops the closure, which has not run then.
#[cfg_attr(blood, blood::visible)]
pub async fn spawn_after<T: Send + 'static>(ms: u64, work: Box<dyn FnOnce() -> T + Send>) -> Task<T> {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        work()
    })
}

/// `tokio::task::spawn_blocking`: a thread that may wait.
#[cfg_attr(blood, blood::visible)]
pub async fn spawn_blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    tokio::task::spawn_blocking(work)
}

/// `None` for a task that was stopped.
#[cfg_attr(blood, blood::visible)]
pub async fn join<T>(task: Task<T>) -> Option<T> {
    match task.await {
        Ok(value) => Some(value),
        Err(error) if error.is_cancelled() => None,
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}

/// Calls the closure for each of `list`, in tasks of their own that share it. What it gives, in the order of `list`.
#[cfg_attr(blood, blood::visible)]
pub async fn in_tasks(list: &[u64], f: Arc<dyn Fn(u64) -> u64 + Send + Sync>) -> Vec<u64> {
    let tasks: Vec<_> = list
        .iter()
        .map(|&x| {
            let f = f.clone();
            tokio::spawn(async move { f(x) })
        })
        .collect();
    let mut all = Vec::new();
    for task in tasks {
        all.push(task.await.expect("a number"));
    }
    all
}

/// `tokio::time::interval`: calls the closure every `ms` milliseconds while it gives `true`.
#[cfg_attr(blood, blood::visible)]
pub struct Ticker(JoinHandle<u64>);

impl Ticker {
    pub async fn start(ms: u64, mut tick: impl FnMut(u64) -> bool + Send + 'static) -> Ticker {
        Ticker(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(ms));
            let mut count = 0;
            loop {
                interval.tick().await;
                count += 1;
                if !tick(count) {
                    return count;
                }
            }
        }))
    }

    /// Waits for the end. How often it has called the closure.
    pub async fn join(self) -> u64 {
        self.0.await.expect("a count")
    }

    pub fn stop(self) {
        self.0.abort();
    }
}

/// An HTTP server whose answers a closure gives: from the method, the path and the body to a status and a body.
#[cfg_attr(blood, blood::visible)]
pub struct App {
    port: u16,
    task: AbortHandle,
}

impl App {
    pub async fn serve(
        handler: impl Fn(&str, &str, &[u8]) -> (u16, String) + Send + Sync + 'static,
    ) -> Result<App, NetError> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let handler = Arc::new(handler);
        let task = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                let handler = handler.clone();
                let answer = service_fn(move |request: Request<Incoming>| {
                    let handler = handler.clone();
                    async move {
                        let (head, body) = request.into_parts();
                        let body = body.collect().await?.to_bytes();
                        let (status, body) = handler(head.method.as_str(), head.uri.path(), &body);
                        let answer = Response::builder().status(status).body(Full::<Bytes>::from(body));
                        Ok::<_, hyper::Error>(answer.unwrap_or_else(|_| Response::new(Full::default())))
                    }
                });
                let http = hyper::server::conn::http1::Builder::new();
                connections.spawn(http.serve_connection(TokioIo::new(stream), answer));
            }
        });
        Ok(App { port, task: task.abort_handle() })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.task.abort();
    }
}
