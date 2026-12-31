//! Values of Blood's own types in the formats of `serde`.

use serde::Serialize;
use serde::de::DeserializeOwned;

pub mod model;
pub mod rows;
pub mod sample;

// The functions of a crate as they are, under names that say the format.
#[cfg_attr(blood, blood::expose)]
pub use serde_json::from_slice as from_json_bytes;
#[cfg_attr(blood, blood::expose)]
pub use serde_json::from_str as from_json;
#[cfg_attr(blood, blood::expose)]
pub use serde_json::to_string as to_json;
#[cfg_attr(blood, blood::expose)]
pub use serde_json::to_string_pretty as to_pretty_json;

/// Each of the other formats has an error of its own, which crosses as its text.
macro_rules! formats {
    ($($to:ident, $from:ident, $data:ty, $owned:ty, $write:expr, $read:expr;)*) => {$(
        #[cfg_attr(blood, blood::visible)]
        pub fn $to<T: Serialize>(value: &T) -> Result<$owned, String> {
            $write(value).map_err(|e| e.to_string())
        }

        #[cfg_attr(blood, blood::visible)]
        pub fn $from<T: DeserializeOwned>(data: &$data) -> Result<T, String> {
            $read(data).map_err(|e| e.to_string())
        }
    )*};
}

formats! {
    to_toml, from_toml, str, String, toml::to_string, toml::from_str;
    to_yaml, from_yaml, str, String, serde_yaml_ng::to_string, serde_yaml_ng::from_str;
    to_pairs, from_pairs, str, String, serde_urlencoded::to_string, serde_urlencoded::from_str;
    to_msgpack, from_msgpack, [u8], Vec<u8>, rmp_serde::to_vec_named, rmp_serde::from_slice;
    to_postcard, from_postcard, [u8], Vec<u8>, postcard::to_stdvec, postcard::from_bytes;
    to_bincode, from_bincode, [u8], Vec<u8>, bincode::serialize, bincode::deserialize;
}

/// One value as another type.
#[cfg_attr(blood, blood::visible)]
pub fn convert<T: Serialize, U: DeserializeOwned>(value: T) -> Result<U, serde_json::Error> {
    serde_json::from_value(serde_json::to_value(value)?)
}
#[cfg_attr(blood, blood::visible)]
pub fn q8<T: DeserializeOwned>(x: &str) -> Option<T> {
    serde_json::from_str(x).ok()
}

/// The value that the text starts with, and the rest of the text.
#[cfg_attr(blood, blood::visible)]
pub fn next_json<T: DeserializeOwned>(text: &str) -> Result<(T, &str), serde_json::Error> {
    let mut values = serde_json::Deserializer::from_str(text).into_iter();
    let value = values.next().unwrap_or_else(|| serde_json::from_str(""))?;
    Ok((value, &text[values.byte_offset()..]))
}
