//! Libraries for wasm32, where a pointer has 32 bits, a panic cannot unwind and Rust and Blood share one memory.
//! They are linked with the linker of the toolchain and called by `node`.

mod common;

use common::*;
use std::path::Path;
use std::process::Command;

/// Builds `source` for `target`, links every wrapper of it into a module and runs `tests/wasm/<name>.mjs` on that.
fn run_module(name: &str, target: &str, source: &str) {
    run_module_with(name, target, source, &[]);
}

/// What starts the operations, and what waits for them.
fn symbols_of_operations(view: &json::Json) -> Vec<String> {
    let of = |all: &json::Json, names: &[&str]| names.iter().map(|name| all[*name].str().to_string()).collect::<Vec<_>>();
    let started = view["functions"].list().iter().filter(|f| f.keys().contains(&"async")).map(|f| &f["async"]["start"]);
    let mut symbols: Vec<String> = started.filter(|start| **start != json::Json::Null).flat_map(|start| of(start, &["symbol", "wait"])).collect();
    if view.keys().contains(&"operations") {
        symbols.extend(of(&view["operations"], &["wait_for", "cancel", "first", "first_within"]));
    }
    symbols
}

/// With variables for the build, which the script gets as well.
fn run_module_with(name: &str, target: &str, source: &str, env: &[(&str, &str)]) {
    let dir = fresh_dir(name);
    let krate = write_crate(&dir, "wide", "", &[("src/lib.rs", source)]);
    let mut build = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir);
    let build = build.args(["--target", target]).envs(env.iter().copied()).output().unwrap();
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
            .arg("--export-if-defined=__blood_foreign_heap")
            .args(view["functions"].list().iter().map(|f| format!("--export={}", f["symbol"].str())))
            .args(symbols_of_operations(&view).iter().map(|symbol| format!("--export={symbol}")))
            .arg(dir.join("out/libblood_rust.a"))
            .arg("-o")
            .arg(&module)
            .output()
            .unwrap();
    assert!(linked.status.success(), "{}", stderr(&linked));
    let script = format!("{}/tests/wasm/{name}.mjs", env!("CARGO_MANIFEST_DIR"));
    let run = Command::new("node").arg("--no-warnings").arg(script).arg(&module).envs(env.iter().copied()).output().expect("run node");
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

/// Rust uses `malloc`, which is Blood's, if the crate brings no allocator.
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

/// A crate can bring its own allocator. Blood's is told that the memory is not its alone, and gets every list that it
/// will end as a copy in a block of `malloc`. `compiler/llvm/freestanding_tests.blood` in the fork has two allocators in one memory.
#[test]
fn own_allocator_in_the_same_memory() {
    let source = "
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::sync::atomic::{AtomicU32, Ordering};
        static LIVE: AtomicU32 = AtomicU32::new(0);
        struct Own;
        unsafe impl GlobalAlloc for Own {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 { LIVE.fetch_add(1, Ordering::Relaxed); unsafe { System.alloc(l) } }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(1, Ordering::Relaxed); unsafe { System.dealloc(p, l) } }
        }
        #[global_allocator] static OWN: Own = Own;
        #[blood::visible] pub fn live() -> u32 { LIVE.load(Ordering::Relaxed) }
        #[blood::visible] pub fn list(len: u32) -> Vec<u32> { (0..len).collect() }
        #[blood::visible] pub fn sum(list: Vec<u64>) -> u64 { list.iter().sum() }";
    run_module("own", "wasm32-unknown-unknown", source);
}

const PANICS: &str = "
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static ENDED: AtomicU32 = AtomicU32::new(0);
    struct Guard;
    impl Drop for Guard { fn drop(&mut self) { ENDED.fetch_add(1, Relaxed); } }
    #[blood::visible] pub fn guarded(n: u32) -> u32 { let _guard = Guard; assert!(n < 2); n }
    #[blood::visible] pub fn ended() -> u32 { ENDED.load(Relaxed) }";

/// `std` as it comes for wasm32 aborts.
#[test]
fn a_panic_ends_the_machine() {
    run_module("panics", "wasm32-unknown-unknown", PANICS);
}

/// With one that unwinds, what the panic leaves is dropped, and the wrapper says that there was one.
#[test]
#[ignore = "builds `std`, which needs the component rust-src"]
fn a_panic_with_a_std_that_unwinds() {
    let env = [("RUSTFLAGS", "-Cpanic=unwind"), ("CARGO_UNSTABLE_BUILD_STD", "std,panic_unwind")];
    run_module_with("panics", "wasm32-unknown-unknown", PANICS, &env);
}

/// Neither side has threads there, and a crate that asks for one is told so.
#[test]
fn a_thread_is_an_error() {
    let source = "
        #[blood::visible] pub fn has_threads() -> bool { std::thread::Builder::new().spawn(|| ()).is_ok() }";
    run_module("threads", "wasm32-unknown-unknown", source);
}

/// Operations go on while somebody waits, whoever it is for. Nobody has to have a thread.
#[test]
fn operations_without_threads() {
    let source = "
        use std::{cell::RefCell, future::{Future, poll_fn}, pin::{Pin, pin}, task::{Context, Poll, Waker}};
        thread_local!(static TASKS: RefCell<Vec<Pin<Box<dyn Future<Output = ()>>>>> = const { RefCell::new(Vec::new()) });
        #[blood::spawn] pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) { TASKS.with_borrow_mut(|tasks| tasks.push(Box::pin(future))) }
        #[blood::block_on] pub fn block_on<F: Future>(future: F) -> F::Output {
            let (mut future, mut context) = (pin!(future), Context::from_waker(Waker::noop()));
            loop {
                if let Poll::Ready(value) = future.as_mut().poll(&mut context) { return value; }
                let mut tasks = TASKS.take();
                tasks.retain_mut(|task| task.as_mut().poll(&mut context).is_pending());
                TASKS.with_borrow_mut(|all| all.append(&mut tasks));
            }
        }
        /// Ready when it has been asked so many times.
        #[blood::visible] pub async fn late(times: u64) -> u64 {
            let mut asked = 0;
            poll_fn(|_| if asked == times { Poll::Ready(()) } else { asked += 1; Poll::Pending }).await;
            times * 2
        }
        #[blood::visible] pub fn tasks() -> u64 { TASKS.with_borrow(|tasks| tasks.len() as u64) }";
    run_module("operations", "wasm32-wasip1", source);
}
