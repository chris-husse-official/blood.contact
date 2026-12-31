//! `conformance/shapes`: the parts of the wrapper contract that `geom` does not use.

mod common;

use common::*;
use std::path::Path;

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
}

/// Blood frees the buffers it gets with `free`, whatever allocator the crate or a dependency brings.
#[test]
fn crate_with_its_own_allocator() {
    let allocator = "
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::sync::atomic::{AtomicIsize, Ordering};
        pub static LIVE: AtomicIsize = AtomicIsize::new(0);
        struct Shifted;
        fn wider(l: Layout) -> Layout { Layout::from_size_align(l.size() + 64, 64).unwrap() }
        unsafe impl GlobalAlloc for Shifted {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 {
                LIVE.fetch_add(1, Ordering::Relaxed);
                unsafe { System.alloc(wider(l)).add(64) }
            }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
                LIVE.fetch_sub(1, Ordering::Relaxed);
                unsafe { System.dealloc(p.sub(64), wider(l)) }
            }
        }
        #[global_allocator] static SHIFTED: Shifted = Shifted;";
    let exposed = "
        #[blood::visible] pub fn count(len: u32) -> Vec<u32> { (0..len).collect() }
        #[blood::visible] pub fn places(len: u32) -> Vec<usize> { (0..len as usize).collect() }
        #[blood::visible] pub fn live() -> i64 { LIVE.load(std::sync::atomic::Ordering::Relaxed) as i64 }";
    let own = format!("{allocator}{exposed}");
    let shared = format!("use shifted::LIVE; {exposed}");
    for (name, dependency, source) in
        [("allocator", "", own), ("allocator-below", "shifted = { path = \"../shifted\" }", shared)]
    {
        let dir = fresh_dir(name);
        write_crate(&dir, "shifted", "", &[("src/lib.rs", allocator)]);
        let krate = write_crate(&dir, "own", dependency, &[("src/lib.rs", &source)]);
        let build = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
        assert!(build.status.success(), "{}", stderr(&build));
        let run = run_c("allocator", &dir.join("out"));
        assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
    }
}
