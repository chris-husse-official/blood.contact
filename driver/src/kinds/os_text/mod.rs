//! Texts of the system, which need not be UTF-8: `PathBuf` and `OsString` are Blood's `std.path.OsPath`, and a `CString` is a list
//! of its bytes. They cross in a stream, as data of any size does, and a `&Path`, a `&OsStr` or a `&CStr` as a copy.

pub mod make;
pub mod take;
