//! axum's router and tokio's listener as they are. `serve` is a function of our own, because what `axum::serve` gives is a
//! builder of a type that has no name.

use axum::routing::MethodRouter;
use std::future::IntoFuture;

#[cfg_attr(blood, blood::expose)]
pub use std::net::SocketAddr;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::TcpListener;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::Signal;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::SignalKind;
#[cfg_attr(blood, blood::expose)]
pub use tokio::signal::unix::signal;
#[cfg_attr(blood, blood::expose)]
pub use tokio_util::sync::CancellationToken;

/// The state of a handler is Blood's, so axum has none.
#[cfg_attr(blood, blood::expose)]
pub type Router = axum::Router<()>;
#[cfg_attr(blood, blood::expose(methods = [merge]))]
pub type Route = MethodRouter<()>;

/// Serves until `stop` is cancelled, and then until every request that has come is answered.
#[cfg_attr(blood, blood::visible)]
pub async fn serve(listener: TcpListener, router: Router, stop: CancellationToken) -> std::io::Result<()> {
    axum::serve(listener, router).with_graceful_shutdown(stop.cancelled_owned()).into_future().await
}
