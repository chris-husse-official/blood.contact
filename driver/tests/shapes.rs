//! `conformance/shapes`: the parts of the wrapper contract that `geom` does not use.

mod common;

use common::*;

#[test]
fn shapes_work_from_c() {
    let run = run_c("shapes", &built("shapes").join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}
