//! Texts of the system, which need not be UTF-8: `OsString` is `std.path.OsPath`, as `PathBuf` is in the
//! crate `kept` (this one has it as an object), and a `CString` is its bytes.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, OsStr, OsString};
use std::io::IoSlice;

super::everywhere! { OsString: os os_maybe os_pair os_all os_lent os_asked os_kept os_awaited OsHolder os_held }
super::everywhere! { CString: c c_maybe c_pair c_all c_lent c_asked c_kept c_awaited CHolder c_held }

/// What is lent is a copy, in both directions.
#[cfg_attr(blood, blood::visible)]
pub fn os_longer<'a>(a: &'a OsStr, b: Option<&'a OsStr>) -> Option<&'a OsStr> {
    b.filter(|b| b.len() > a.len())
}

#[cfg_attr(blood, blood::visible)]
pub fn os_keys(all: BTreeMap<OsString, u64>) -> BTreeMap<OsString, u64> {
    all.into_iter().filter(|(_, size)| *size > 1).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn c_len(text: &CStr) -> u64 {
    text.to_bytes_with_nul().len() as u64
}

#[cfg_attr(blood, blood::visible)]
pub fn c_rest(text: &CStr) -> Option<&CStr> {
    (!text.is_empty()).then(|| &text[1..])
}

/// What `Write::write_vectored` takes.
#[cfg_attr(blood, blood::visible)]
pub fn io_written(all: &[IoSlice<'_>]) -> Vec<u8> {
    let mut to = Vec::new();
    let written = std::io::Write::write_vectored(&mut to, all).expect("a list never fails");
    assert_eq!(written, all.iter().map(|one| one.len()).sum::<usize>());
    to
}

/// A list of borrows is a list of copies.
#[cfg_attr(blood, blood::visible)]
pub fn os_lent_list(all: &[OsString]) -> Vec<&OsStr> {
    all.iter().rev().map(OsString::as_os_str).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn c_lent_list(all: &[CString]) -> Option<Vec<(&CStr, u32)>> {
    (!all.is_empty()).then(|| all.iter().map(|text| (text.as_c_str(), text.count_bytes() as u32)).collect())
}

/// A `Cow` is what it lends or owns, with a text that is not changed or is.
#[cfg_attr(blood, blood::visible)]
pub fn os_cow<'a>(text: Cow<'a, OsStr>, other: &'a OsStr, all: Vec<Cow<'_, OsStr>>) -> (Cow<'a, OsStr>, Vec<Cow<'a, OsStr>>) {
    let all = all.into_iter().map(|one| Cow::Owned(one.into_owned()));
    (text, [Cow::Borrowed(other)].into_iter().chain(all).collect())
}

#[cfg_attr(blood, blood::visible)]
pub fn c_cow(text: &CStr, ask: impl Fn(Cow<'_, CStr>) -> Cow<'static, CStr>) -> Option<Cow<'_, CStr>> {
    let answer = ask(text.into());
    if *answer == *text { Some(text.into()) } else { (!answer.is_empty()).then_some(answer) }
}
