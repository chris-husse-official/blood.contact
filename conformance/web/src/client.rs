//! reqwest as it is.

#[cfg_attr(blood, blood::expose)]
pub use reqwest::Client;
#[cfg_attr(blood, blood::expose)]
pub use reqwest::RequestBuilder;
#[cfg_attr(blood, blood::expose)]
pub use reqwest::Response as Reply;

#[cfg_attr(blood, blood::expose(methods = [as_u16, is_success]))]
pub use reqwest::StatusCode;

/// A client that asks no proxy, not even one that the environment names.
#[cfg_attr(blood, blood::visible)]
pub fn client() -> reqwest::Result<Client> {
    Client::builder().no_proxy().build()
}
