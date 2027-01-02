//! What cargo and the compiler do with a crate before the bridge sees it: `cfg`, a build script, procedural macros.

/// Nothing here calls it: see `crate_started`.
use registered as _;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[cfg_attr(blood, blood::visible)]
pub fn crate_variable() -> String {
    env!("SAID_BY_SCRIPT").to_string()
}

#[cfg(by_script)]
#[cfg_attr(blood, blood::visible)]
pub fn crate_chosen() -> bool {
    true
}

/// Blood would refuse two functions with one name.
#[cfg(not(by_script))]
#[cfg_attr(blood, blood::visible)]
pub fn crate_chosen() -> bool {
    false
}

#[cfg(unix)]
unsafe extern "C" {
    safe fn crate_twice(x: i32) -> i32;
}

/// In C where there is a compiler for it.
#[cfg(unix)]
#[cfg_attr(blood, blood::visible)]
pub fn crate_in_c(x: i32) -> i32 {
    crate_twice(x)
}

#[cfg(target_family = "wasm")]
#[cfg_attr(blood, blood::visible)]
pub fn crate_in_c(x: i32) -> i32 {
    2 * x
}

/// A part that only one target has, in a type that all have.
#[cfg_attr(blood, blood::visible)]
pub struct CrateTarget {
    pub bits: u32,
    #[cfg(windows)]
    pub handle: std::os::windows::io::RawHandle,
}

impl CrateTarget {
    pub fn here() -> CrateTarget {
        CrateTarget { bits: usize::BITS }
    }
    #[cfg(windows)]
    pub fn only_windows(&self) {}
}

/// The attribute of a macro below the mark, which sees what the macro makes.
#[cfg_attr(blood, blood::visible)]
#[plainmacros::plus(10)]
pub fn crate_plus(x: u32) -> u32 {
    x
}

/// The same above it.
#[plainmacros::plus(20)]
#[cfg_attr(blood, blood::visible)]
pub fn crate_plus_above(x: u32) -> u32 {
    x
}

/// Recursion without an end. Each call needs its own place on the stack.
#[cfg_attr(blood, blood::visible)]
pub fn crate_endless(depth: u64) -> u64 {
    let place = std::hint::black_box([depth; 8]);
    if depth == u64::MAX { 0 } else { crate_endless(depth + 1) + std::hint::black_box(place)[0] }
}

/// The same on a thread that Rust starts.
#[cfg_attr(blood, blood::visible)]
pub fn crate_endless_on_a_thread() -> u64 {
    std::thread::spawn(|| crate_endless(0)).join().unwrap_or(0)
}

/// What has run before `main`: a function of a crate that nobody calls adds 1, and one in a private module of this crate 10.
#[cfg_attr(blood, blood::visible)]
pub fn crate_started() -> u32 {
    plainlib::STARTED.load(std::sync::atomic::Ordering::Relaxed)
}

mod before_main {
    extern "C" fn start() {
        plainlib::STARTED.fetch_add(10, std::sync::atomic::Ordering::Relaxed);
    }

    #[used]
    #[unsafe(link_section = ".init_array")]
    static START: extern "C" fn() = start;

    #[cfg(target_os = "linux")]
    #[used]
    #[unsafe(link_section = "plainlib_names")]
    static NAME: &str = "a private module";
}

/// A list that crates have put together over the whole program.
#[cfg(target_os = "linux")]
#[cfg_attr(blood, blood::visible)]
pub fn crate_names() -> Vec<String> {
    let mut names: Vec<_> = plainlib::names().iter().map(|name| name.to_string()).collect();
    names.sort();
    names
}

/// A section of wasm is no list: the linker has none of these symbols there.
#[cfg(not(target_os = "linux"))]
#[cfg_attr(blood, blood::visible)]
pub fn crate_names() -> Vec<String> {
    Vec::new()
}
