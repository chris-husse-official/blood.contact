//! A handler of axum is any `async` function of values that it can take from a request. A handler of Blood's is a function
//! of the whole request, which gives the values by axum's own extractors: `Json<T>`, `Query<T>` and the path.

use crate::server::Route;
use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Query, RawPathParams};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::IntoResponse;
use axum::routing;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::Arc;

#[cfg_attr(blood, blood::expose(methods = []))]
pub type Response = axum::response::Response;

/// A request that is there as a whole.
#[cfg_attr(blood, blood::visible)]
pub struct Request {
    parts: Parts,
    params: RawPathParams,
    body: Bytes,
}

impl Request {
    async fn whole(request: axum::extract::Request) -> Result<Self, Response> {
        let (mut parts, body) = request.into_parts();
        let params = RawPathParams::from_request_parts(&mut parts, &()).await.map_err(IntoResponse::into_response)?;
        // At most 2 MB, as for every extractor of axum.
        let body = Bytes::from_request(axum::extract::Request::new(body), &()).await.map_err(IntoResponse::into_response)?;
        Ok(Self { parts, params, body })
    }

    pub fn method(&self) -> &str {
        self.parts.method.as_str()
    }

    pub fn path(&self) -> &str {
        self.parts.uri.path()
    }

    /// The part of the path that the route calls `{name}`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(key, _)| *key == name).map(|(_, value)| value)
    }

    /// A header that is a text.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.parts.headers.get(name)?.to_str().ok()
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The body as axum's `Json<T>`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, JsonRejection> {
        Json::from_bytes(&self.body).map(|Json(value)| value)
    }

    /// What follows the `?` as axum's `Query<T>`.
    pub fn query<T: DeserializeOwned>(&self) -> Result<T, QueryRejection> {
        Query::try_from_uri(&self.parts.uri).map(|Query(value)| value)
    }
}

fn status(code: u16) -> StatusCode {
    StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}

/// An answer that is a text.
#[cfg_attr(blood, blood::visible)]
pub fn text(code: u16, body: String) -> Response {
    (status(code), body).into_response()
}

/// An answer that is axum's `Json<T>`.
#[cfg_attr(blood, blood::visible)]
pub fn json<T: Serialize>(code: u16, value: &T) -> Response {
    (status(code), Json(value)).into_response()
}

macro_rules! routes {
    ($($method:ident),*) => {$(
        /// A route whose requests with this method `handler` answers. It runs on the threads of the runtime, for several
        /// requests at once, and may wait.
        #[cfg_attr(blood, blood::visible)]
        pub fn $method(handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Route {
            let handler = Arc::new(handler);
            routing::$method(move |request| async move {
                match Request::whole(request).await {
                    Ok(request) => handler(request),
                    Err(refused) => refused,
                }
            })
        }
    )*};
}

routes!(get, post, put, delete);
