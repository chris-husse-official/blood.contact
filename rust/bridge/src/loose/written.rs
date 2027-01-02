//! A value of Blood that Rust writes.

use serde::Serialize;
use serde_json::Error;

#[cfg_attr(blood, blood::visible)]
// site: written
pub fn written<T: Serialize>(value: &T) -> Result<String, Error> { // site-part: bound "T: Serialize"
    serde_json::to_string(value)
}
// site: end
