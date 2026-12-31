//! `std::io::Error` holds anything, so Blood gets what a program asks of one: its kind, and its text.

use std::io::ErrorKind;

/// The kinds that a program tells apart. More of Rust's can come at any time, so all others are `Other`.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoErrorKind {
    NotFound,
    PermissionDenied,
    ConnectionRefused,
    ConnectionReset,
    ConnectionAborted,
    NotConnected,
    AddrInUse,
    AddrNotAvailable,
    BrokenPipe,
    AlreadyExists,
    WouldBlock,
    InvalidInput,
    InvalidData,
    TimedOut,
    WriteZero,
    Interrupted,
    UnexpectedEof,
    Other,
}

/// What Blood gets instead of a `std::io::Error`.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct IoError {
    pub kind: IoErrorKind,
    pub message: String,
}

#[cfg_attr(blood, blood::expose(as = IoError))]
pub use std::io::Error;

macro_rules! kinds {
    ($($kind:ident),*) => {
        impl From<ErrorKind> for IoErrorKind {
            fn from(kind: ErrorKind) -> IoErrorKind {
                match kind { $(ErrorKind::$kind => IoErrorKind::$kind,)* _ => IoErrorKind::Other }
            }
        }
        impl From<IoErrorKind> for ErrorKind {
            fn from(kind: IoErrorKind) -> ErrorKind {
                match kind { $(IoErrorKind::$kind => ErrorKind::$kind,)* IoErrorKind::Other => ErrorKind::Other }
            }
        }
    };
}

kinds!(
    NotFound, PermissionDenied, ConnectionRefused, ConnectionReset, ConnectionAborted, NotConnected, AddrInUse,
    AddrNotAvailable, BrokenPipe, AlreadyExists, WouldBlock, InvalidInput, InvalidData, TimedOut, WriteZero,
    Interrupted, UnexpectedEof
);

impl From<&Error> for IoError {
    fn from(error: &Error) -> IoError {
        IoError { kind: error.kind().into(), message: error.to_string() }
    }
}

impl From<IoError> for Error {
    fn from(error: IoError) -> Error {
        Error::new(error.kind.into(), error.message)
    }
}
