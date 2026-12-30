//! `conformance/shapes`: the parts of the wrapper contract that `geom` does not use.

mod common;

use common::*;

#[test]
fn shapes_work_from_c() {
    let run = run_c("shapes", &built("shapes").join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// Owned text and lists, and errors as text. The C program counts every allocation of the library.
#[test]
fn owned_results_from_c() {
    let dir = built("shapes");
    let wrap = ["malloc", "calloc", "realloc", "free"].map(|f| format!("-Wl,--wrap={f}"));
    let run = run_c_with("owned", &dir.join("out"), &wrap.each_ref().map(|w| w.as_str()));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));

    let view = read_view(&dir.join("out"));
    let takes: Vec<_> =
        view["takes"].list().iter().map(|t| (t["of"]["kind"].str(), t["symbol"].str())).collect();
    let want =
        ["bool", "isize", "u32", "u64", "u8", "usize"].map(|t| (t, format!("__blood_shapes__0take_{t}")));
    assert_eq!(takes, want.each_ref().map(|(t, symbol)| (*t, symbol.as_str())));
}
