//! Its code in the wrappers, and its part of the view.

use crate::kinds::data::make::implement;

/// What `source` is in a stream: a list of bytes.
pub fn implementation(source: &str, name: &str) -> String {
    let (bytes, made) = match name {
        "path" => ("self.as_os_str().as_encoded_bytes()", "Self::from(rt::path::PathBuf::from(super::os_text::os_string(bytes)))"),
        "os_string" => ("self.as_encoded_bytes()", "Self::from(super::os_text::os_string(bytes))"),
        _ => ("self.to_bytes()", "Self::from(super::os_text::c_string(bytes))"),
    };
    implement(source, &format!("to.all({bytes});"), &format!("let bytes = <Vec<u8> as Data>::get(from); {made}"), "")
}

/// What is lent of it, in the wrappers.
pub fn borrowed(name: &str) -> &'static str {
    match name {
        "path" => "rt::path::Path",
        "os_string" => "rt::ffi::OsStr",
        _ => "rt::ffi::CStr",
    }
}

/// Only for a crate that has such a type.
pub const SOURCE: &str = r#"
    mod os_text {
        use super::rt;
        use self::rt::ffi::{CString, OsString};
        use self::rt::prelude::rust_2021::*;

        #[cfg(unix)]
        pub fn os_string(bytes: Vec<u8>) -> OsString {
            rt::os::unix::ffi::OsStringExt::from_vec(bytes)
        }

        /// Elsewhere not all bytes are one.
        #[cfg(not(unix))]
        pub fn os_string(bytes: Vec<u8>) -> OsString {
            match String::from_utf8(bytes) {
                Ok(text) => text.into(),
                Err(_) => rt::panic!("bytes from Blood that are no name on this system"),
            }
        }

        pub fn c_string(bytes: Vec<u8>) -> CString {
            match CString::new(bytes) {
                Ok(text) => text,
                Err(_) => rt::panic!("a 0 inside of a `CString` from Blood"),
            }
        }
    }
"#;

pub fn json() -> String {
    r#"{"kind": "os_path"}"#.into()
}
