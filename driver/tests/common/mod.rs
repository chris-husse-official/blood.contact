//! Shared by the test files: fresh directories, the two tools, and C programs linked to a built crate.
#![allow(dead_code)] // each test file uses its own part

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

pub const BLOOD_RUSTC: &str = env!("CARGO_BIN_EXE_blood-rustc");
pub const CARGO_BLOOD: &str = env!("CARGO_BIN_EXE_cargo-blood");

/// A directory no other test or test run uses. `cargo clean` removes it.
pub fn fresh_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{now}-{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `cargo blood build -p <krate>` in `conformance/`, with every output under `dir`.
pub fn blood_build(cargo_blood: &Path, krate: &str, dir: &Path) -> Command {
    let mut command = Command::new(cargo_blood);
    command
        .args(["blood", "build", "-p", krate, "--out"])
        .arg(dir.join("out"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../conformance"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        // Set, because the user's cargo configuration may name a directory that outlives the test.
        .env("CARGO_BUILD_BUILD_DIR", dir.join("build"))
        .stdin(Stdio::null());
    command
}

/// Builds a conformance crate from nothing and returns the directory with the library and the view.
pub fn built(krate: &str) -> PathBuf {
    let dir = fresh_dir(krate);
    let out = blood_build(Path::new(CARGO_BLOOD), krate, &dir).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    dir.join("out")
}

/// Compiles `tests/c/<name>.c` against the library in `lib_dir` and runs it.
pub fn run_c(name: &str, lib_dir: &Path) -> Output {
    let exe = fresh_dir(name).join(name);
    let cc = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-g", "-o"])
        .arg(&exe)
        .arg(format!("{}/tests/c/{name}.c", env!("CARGO_MANIFEST_DIR")))
        .arg(lib_dir.join("libblood_rust.a"))
        .args(["-lpthread", "-ldl", "-lm"])
        .output()
        .unwrap();
    assert!(cc.status.success(), "{}", stderr(&cc));
    Command::new(exe).output().unwrap()
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}
