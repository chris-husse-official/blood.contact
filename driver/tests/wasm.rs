//! Libraries for wasm32, where a pointer has 32 bits, a panic cannot unwind and Rust and Blood share one memory.
//! They are linked with the linker of the toolchain and called by `node`.

mod common;

use common::*;
use std::path::Path;
use std::process::Command;

/// Builds `source` for `target`, links every wrapper of it into a module and runs `tests/wasm/<name>.mjs` on that.
fn run_module(name: &str, target: &str, source: &str) {
    let dir = fresh_dir(name);
    let krate = write_crate(&dir, "wide", "", &[("src/lib.rs", source)]);
    let mut build = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir);
    let build = build.args(["--target", target]).output().unwrap();
    assert!(build.status.success(), "{}", stderr(&build));
    let view = read_view(&dir.join("out"));
    assert_eq!(view["target"].str(), target);

    let module = dir.join("module.wasm");
    let sysroot = Path::new(env!("CARGO")).ancestors().nth(2).unwrap();
    let linked =
        Command::new(sysroot.join("lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"))
            // What is undefined comes from the script.
            .args([
                "-flavor",
                "wasm",
                "--no-entry",
                "--stack-first",
                "--allow-undefined",
                "--export=__stack_pointer",
            ])
            .args(view["functions"].list().iter().map(|f| format!("--export={}", f["symbol"].str())))
            .arg(dir.join("out/libblood_rust.a"))
            .arg("-o")
            .arg(&module)
            .output()
            .unwrap();
    assert!(linked.status.success(), "{}", stderr(&linked));
    let script = format!("{}/tests/wasm/{name}.mjs", env!("CARGO_MANIFEST_DIR"));
    let run = Command::new("node").arg("--no-warnings").arg(script).arg(&module).output().expect("run node");
    assert!(run.status.success(), "{}{}", stdout(&run), stderr(&run));
}

/// 64-bit numbers at a 32-bit `usize`: lists are widened, and what does not fit has status 2.
#[test]
fn numbers_that_need_64_bits() {
    let source = "
        #[blood::visible] pub fn places(len: u32) -> Vec<usize> { (0..len as usize).map(|i| usize::MAX - i).collect() }
        #[blood::visible] pub fn steps(len: u32) -> Vec<isize> { (0..len as isize).map(|i| isize::MIN + i).collect() }
        #[blood::visible] pub fn same(n: usize) -> usize { n }
        #[blood::visible] pub fn signed(n: isize) -> isize { n }
        #[blood::visible] pub struct Pair { pub size: usize, pub step: isize }
        #[blood::visible] pub fn turned(p: Pair) -> Pair { Pair { size: p.step as usize, step: p.size as isize } }
        #[blood::visible] pub fn length(text: &str) -> usize { text.len() }";
    run_module("numbers", "wasm32-wasip1", source);
}

/// Two allocators that both grow the memory of a module would hand out the same addresses. So Rust uses `malloc`,
/// which is Blood's.
#[test]
fn every_block_comes_from_malloc() {
    let source = "
        #[repr(align(64))] struct Wide([u8; 100]);
        #[blood::visible] pub fn sum(len: u32) -> u64 {
            let mut list = Vec::new();
            for i in 0..len { list.push(u64::from(i)); }
            let zeros = vec![0u64; len as usize];
            let wide = Box::new(Wide([1; 100]));
            assert!((&raw const *wide).addr() % 64 == 0 && zeros.iter().all(|&z| z == 0));
            list.iter().sum::<u64>() + u64::from(std::hint::black_box(&wide).0[99])
        }
        #[blood::visible] pub fn list(len: u32) -> Vec<u32> { (0..len).collect() }";
    run_module("malloc", "wasm32-unknown-unknown", source);
}

#[test]
fn own_allocator_is_refused() {
    let source = "
        use std::alloc::{GlobalAlloc, Layout, System};
        struct Own;
        unsafe impl GlobalAlloc for Own {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 { unsafe { System.alloc(l) } }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
        }
        #[global_allocator] static OWN: Own = Own;
        #[blood::visible] pub fn f() {}";
    for target in ["wasm32-wasip1", "wasm32-unknown-unknown"] {
        let dir = fresh_dir("own-allocator");
        let out = compile(&dir, "own", &["--target", target], source);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        for part in ["`own` has a `#[global_allocator]`", "share one memory", "not(target_family = \"wasm\")"]
        {
            assert!(stderr(&out).contains(part), "no `{part}` in\n{}", stderr(&out));
        }
    }
}
