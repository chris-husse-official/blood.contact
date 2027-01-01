//! Shared by the test files: fresh directories, the two tools, and C programs linked to a built crate.
#![allow(dead_code)] // each test file uses its own part

pub mod json;

use json::Json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

pub const BLOOD_RUSTC: &str = env!("CARGO_BIN_EXE_blood-rustc");
pub const CARGO_BLOOD: &str = env!("CARGO_BIN_EXE_cargo-blood");

/// A directory that is removed with everything in it when this is dropped, also when the test fails.
pub struct FreshDir(PathBuf);

impl std::ops::Deref for FreshDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for FreshDir {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl Drop for FreshDir {
    fn drop(&mut self) {
        let removed = std::fs::remove_dir_all(&self.0);
        // A second panic would hide why the test has failed.
        if !std::thread::panicking() {
            removed.unwrap_or_else(|e| panic!("cannot remove {}: {e}", self.0.display()));
        }
    }
}

/// A directory no other test or test run uses.
pub fn fresh_dir(name: &str) -> FreshDir {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{now}-{n}"));
    std::fs::create_dir_all(&dir).unwrap();
    FreshDir(dir)
}

/// `cargo blood build -p <krate>` in `conformance/`, with every output under `dir`.
pub fn blood_build(cargo_blood: &Path, krate: &str, dir: &Path) -> Command {
    let mut command = blood_build_in(cargo_blood, &manifest_dir().join("../conformance"), dir);
    command.args(["-p", krate]);
    command
}

/// `cargo blood build` in the directory `source`, with every output under `dir`.
pub fn blood_build_in(cargo_blood: &Path, source: &Path, dir: &Path) -> Command {
    let mut command = Command::new(cargo_blood);
    command
        .args(["blood", "build", "--out"])
        .arg(dir.join("out"))
        .current_dir(source)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        // Set, because the user's cargo configuration may name a directory that outlives the test.
        .env("CARGO_BUILD_BUILD_DIR", dir.join("build"))
        .stdin(Stdio::null());
    command
}

/// Writes a crate of its own, outside every workspace, to `dir/<name>`.
pub fn write_crate(dir: &Path, name: &str, dependencies: &str, files: &[(&str, &str)]) -> PathBuf {
    let krate = dir.join(name);
    std::fs::create_dir_all(krate.join("src")).unwrap();
    let manifest = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\
         [workspace]\n[dependencies]\n{dependencies}\n"
    );
    std::fs::write(krate.join("Cargo.toml"), manifest).unwrap();
    files.iter().for_each(|(file, text)| std::fs::write(krate.join(file), text).unwrap());
    krate
}

/// The names in a directory, sorted.
pub fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap();
    let mut names: Vec<_> = entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

pub fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A built conformance crate. The library and the view are in `out`. With `BLOOD_BUILT=1`, as the gates set it after
/// `just build`, they are copies of what that has built with this very driver, if it has. Otherwise they are built from nothing.
pub fn built(krate: &str) -> FreshDir {
    let from = manifest_dir().join("../e2e").join(krate).join("rust-out");
    if std::env::var("BLOOD_BUILT").is_ok_and(|set| set == "1") && from.is_dir() {
        let dir = fresh_dir(krate);
        std::fs::create_dir(dir.join("out")).unwrap();
        for file in ["libblood_rust.a", "view.bview.json"] {
            std::fs::copy(from.join(file), dir.join("out").join(file))
                .unwrap_or_else(|e| panic!("no {file} of `{krate}`, run `just build`: {e}"));
        }
        return dir;
    }
    built_anew(krate)
}

/// Like `built`, always from nothing: for what a view says about where it is.
pub fn built_anew(krate: &str) -> FreshDir {
    let dir = fresh_dir(krate);
    let out = blood_build(Path::new(CARGO_BLOOD), krate, &dir).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    dir
}

/// The view in the output directory `out`.
pub fn read_view(out: &Path) -> Json {
    Json::parse(&std::fs::read_to_string(out.join("view.bview.json")).unwrap())
}

/// The BLAKE3 of a file as the view gives it. `digests_are_blake3` checks the tool against known values.
pub fn digest(file: &Path) -> String {
    let out = Command::new(BLOOD_RUSTC).arg("--digest").arg(file).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    stdout(&out).trim().to_string()
}

/// Compiles `source` as a consumer crate named `krate` with nothing but `blood-rustc`, into `dir`. The edition is 2024
/// unless the options name one.
pub fn compile(dir: &Path, krate: &str, options: &[&str], source: &str) -> Output {
    let file = dir.join(format!("{krate}.rs"));
    std::fs::write(&file, source).unwrap();
    // For `tools/same.py`: everything that the tests compile.
    if let Some(record) = std::env::var_os("BLOOD_RECORD") {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        (krate, options, source).hash(&mut hasher);
        let path = Path::new(&record).join(format!("{:016x}", hasher.finish()));
        // An option with a path is about a library that is gone when the test ends.
        if !options.iter().any(|o| o.contains('/')) {
            std::fs::write(path, [&[krate, &options.join("\u{1f}")], &[source][..]].concat().join("\n"))
                .unwrap();
        }
    }
    let edition =
        if options.iter().any(|o| o.starts_with("--edition")) { None } else { Some("--edition=2024") };
    Command::new(BLOOD_RUSTC)
        .arg("rustc")
        .args(edition)
        .args(["--crate-type=staticlib", "--cfg", "blood_driver=\"test\""])
        .args(["--crate-name", krate, "--out-dir"])
        .arg(dir)
        .args(options)
        .arg(&file)
        .output()
        .unwrap()
}

/// Compiles `tests/c/<name>.c` against the library in `lib_dir` and runs it.
pub fn run_c(name: &str, lib_dir: &Path) -> Output {
    run_c_with(name, lib_dir, &[])
}

pub fn run_c_with(name: &str, lib_dir: &Path, options: &[&str]) -> Output {
    let dir = fresh_dir(name);
    let exe = dir.join(name);
    let cc = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-g", "-o"])
        .arg(&exe)
        .arg(format!("{}/tests/c/{name}.c", env!("CARGO_MANIFEST_DIR")))
        .arg(lib_dir.join("libblood_rust.a"))
        .args(["-lpthread", "-ldl", "-lm"])
        .args(options)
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
