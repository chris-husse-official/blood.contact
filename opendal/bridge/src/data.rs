//! What a file is, and what went wrong, as values of Blood's: the crate has them with private fields and a function for
//! each, and its public structs hold them.
//!
//! By hand: object-in-data.

use std::collections::HashMap;
use upstream::{Checksum, EntryMode, ErrorKind, MetadataBuilder};

#[cfg_attr(blood, blood::expose(as = OpendalError))]
pub use upstream::Error;

#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct OpendalError {
    pub kind: ErrorKind,
    /// What `Display` says: the kind, the operation, and what was asked for.
    pub message: String,
    /// Whether it may work when it is tried again.
    pub is_temporary: bool,
}

impl From<&Error> for OpendalError {
    fn from(e: &Error) -> OpendalError {
        OpendalError { kind: e.kind(), message: e.to_string(), is_temporary: e.is_temporary() }
    }
}

impl From<OpendalError> for Error {
    fn from(e: OpendalError) -> Error {
        Error::new(e.kind, e.message).with_temporary(e.is_temporary)
    }
}

#[cfg_attr(blood, blood::expose(as = Time))]
pub use upstream::raw::Timestamp;

/// A time by the clock of the world, as `std::time::UNIX_EPOCH` counts it.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub second: i64,
    pub nanosecond: i32,
}

impl From<&Timestamp> for Time {
    fn from(t: &Timestamp) -> Time {
        let t = t.into_inner();
        Time { second: t.as_second(), nanosecond: t.subsec_nanosecond() }
    }
}

impl From<Time> for Timestamp {
    fn from(t: Time) -> Timestamp {
        Timestamp::new(t.second, t.nanosecond).expect("a time between the years -9999 and 9999")
    }
}

#[cfg_attr(blood, blood::expose(as = About))]
pub use upstream::Metadata;

/// `Metadata`, one field for each of its functions.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct About {
    pub mode: EntryMode,
    pub content_length: u64,
    pub last_modified: Option<Timestamp>,
    pub etag: Option<String>,
    pub version: Option<String>,
    pub is_current: Option<bool>,
    pub is_deleted: bool,
    pub cache_control: Option<String>,
    pub content_disposition: Option<String>,
    pub content_encoding: Option<String>,
    pub content_language: Option<String>,
    pub content_md5: Option<String>,
    pub content_type: Option<String>,
    pub checksum: Option<Checksum>,
    pub user_metadata: Option<HashMap<String, String>>,
}

impl From<&Metadata> for About {
    fn from(m: &Metadata) -> About {
        let text = |of: Option<&str>| of.map(String::from);
        let pairs = |of: upstream::UserMetadata<'_>| of.into_iter().map(|(k, v)| (k.into(), v.into())).collect();
        About {
            mode: m.mode(),
            content_length: m.content_length(),
            last_modified: m.last_modified(),
            etag: text(m.etag()),
            version: text(m.version()),
            is_current: m.is_current(),
            is_deleted: m.is_deleted(),
            cache_control: text(m.cache_control()),
            content_disposition: text(m.content_disposition()),
            content_encoding: text(m.content_encoding()),
            content_language: text(m.content_language()),
            content_md5: text(m.content_md5()),
            content_type: text(m.content_type()),
            checksum: m.checksum(),
            user_metadata: m.user_metadata().map(pairs),
        }
    }
}

impl From<About> for Metadata {
    fn from(a: About) -> Metadata {
        let mut m = match a.mode {
            EntryMode::FILE => MetadataBuilder::file(a.content_length),
            EntryMode::DIR => MetadataBuilder::dir(),
            EntryMode::Unknown => MetadataBuilder::unknown(),
        };
        m.is_current(a.is_current).is_deleted(a.is_deleted);
        macro_rules! set { ($($name:ident)*) => { $(if let Some(x) = a.$name { m.$name(x); })* } }
        set!(last_modified etag version cache_control content_disposition content_encoding content_language);
        set!(content_md5 content_type checksum user_metadata);
        m.build()
    }
}

#[cfg_attr(blood, blood::expose(as = Found))]
pub use upstream::Entry;

/// What a list has of a file: `Entry`, which only the crate itself can make.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct Found {
    pub path: String,
    pub metadata: Metadata,
}

impl From<&Entry> for Found {
    fn from(e: &Entry) -> Found {
        Found { path: e.path().into(), metadata: e.metadata().clone() }
    }
}
