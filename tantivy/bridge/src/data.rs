//! Values that Blood holds itself. What the crate keeps behind functions has a type of its own here.
//!
//! By hand: object-in-data.

#[cfg_attr(blood, blood::expose(data))]
pub use upstream::DocAddress;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::schema::OwnedValue;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::tokenizer::PreTokenizedString;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::tokenizer::Token;

#[cfg_attr(blood, blood::expose(as = FieldId))]
pub use upstream::schema::Field;

/// A field of a schema, by its number.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug)]
pub struct FieldId {
    pub id: u32,
}

impl From<&Field> for FieldId {
    fn from(f: &Field) -> FieldId {
        FieldId { id: f.field_id() }
    }
}

impl From<FieldId> for Field {
    fn from(f: FieldId) -> Field {
        Field::from_field_id(f.id)
    }
}

#[cfg_attr(blood, blood::expose(as = Time))]
pub use upstream::DateTime;

/// A time by the clock of the world, counted from 1970.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub nanoseconds: i64,
}

impl From<&DateTime> for Time {
    fn from(t: &DateTime) -> Time {
        Time { nanoseconds: t.into_timestamp_nanos() }
    }
}

impl From<Time> for DateTime {
    fn from(t: Time) -> DateTime {
        DateTime::from_timestamp_nanos(t.nanoseconds)
    }
}

#[cfg_attr(blood, blood::expose(as = FacetPath))]
pub use upstream::schema::Facet;

/// A place in a tree of topics, as `/book/novel`.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct FacetPath {
    pub path: String,
}

impl From<&Facet> for FacetPath {
    fn from(f: &Facet) -> FacetPath {
        FacetPath { path: f.to_path_string() }
    }
}

impl From<FacetPath> for Facet {
    fn from(f: FacetPath) -> Facet {
        Facet::from_text(&f.path).expect("a path that begins with `/`")
    }
}

#[cfg_attr(blood, blood::expose(as = IpAddress))]
pub use std::net::Ipv6Addr;

/// An address of a machine, one of four numbers as `::ffff:10.0.0.1`.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct IpAddress {
    pub text: String,
}

impl From<&Ipv6Addr> for IpAddress {
    fn from(a: &Ipv6Addr) -> IpAddress {
        IpAddress { text: a.to_string() }
    }
}

impl From<IpAddress> for Ipv6Addr {
    fn from(a: IpAddress) -> Ipv6Addr {
        a.text.parse().expect("an address of IPv6")
    }
}

#[cfg_attr(blood, blood::expose(as = TantivyFailure))]
pub use upstream::TantivyError;

/// The kinds that a program tells apart. Those of the crate hold errors of other crates.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TantivyErrorKind {
    OpenDirectory,
    OpenRead,
    OpenWrite,
    IndexAlreadyExists,
    LockFailure,
    Io,
    DataCorruption,
    FieldNotFound,
    InvalidArgument,
    ErrorInThread,
    Schema,
    IncompatibleIndex,
    Other,
}

#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct TantivyFailure {
    pub kind: TantivyErrorKind,
    pub message: String,
}

impl From<&TantivyError> for TantivyFailure {
    fn from(e: &TantivyError) -> TantivyFailure {
        use TantivyErrorKind::*;
        let kind = match e {
            TantivyError::OpenDirectoryError(_) => OpenDirectory,
            TantivyError::OpenReadError(_) => OpenRead,
            TantivyError::OpenWriteError(_) => OpenWrite,
            TantivyError::IndexAlreadyExists => IndexAlreadyExists,
            TantivyError::LockFailure(..) => LockFailure,
            TantivyError::IoError(_) => Io,
            TantivyError::DataCorruption(_) => DataCorruption,
            TantivyError::FieldNotFound(_) => FieldNotFound,
            TantivyError::InvalidArgument(_) => InvalidArgument,
            TantivyError::ErrorInThread(_) => ErrorInThread,
            TantivyError::SchemaError(_) => Schema,
            TantivyError::IncompatibleIndex(_) => IncompatibleIndex,
            _ => Other,
        };
        TantivyFailure { kind, message: e.to_string() }
    }
}
