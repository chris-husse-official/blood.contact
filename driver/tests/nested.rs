//! `conformance/nested`: data of any size, at the edges that Blood never reaches.

mod common;

use common::*;

#[test]
fn wrong_streams_from_c() {
    let run = run_c("nested", &built("nested").join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}
