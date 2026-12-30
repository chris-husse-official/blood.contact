//! `cargo blood build` on `conformance/geom`: what it produces, and when it builds again.

mod common;

use common::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The tests that only read the build share it.
fn geom() -> &'static Path {
    static GEOM: OnceLock<PathBuf> = OnceLock::new();
    GEOM.get_or_init(|| built("geom"))
}

#[test]
fn geom_builds_lib_and_wrappers() {
    let nm = Command::new("nm")
        .args(["-g", "--defined-only"])
        .arg(geom().join("libblood_rust.a"))
        .output()
        .unwrap();
    let symbols = stdout(&nm);
    let wrappers: Vec<&str> = symbols
        .lines()
        .filter_map(|l| l.split_once(" T "))
        .map(|(_, s)| s)
        .filter(|s| s.starts_with("__blood_"))
        .collect();
    for want in ["__blood_geom__Polygon__new", "__blood_geom__midpoint", "__blood_geom__Polygon__drop"] {
        assert!(wrappers.contains(&want), "no {want} in {wrappers:?}");
    }
    assert!(!wrappers.iter().any(|s| s.contains("debug_dump")), "skipped, but in {wrappers:?}");
}

#[test]
fn view_describes_geom() {
    let view = std::fs::read_to_string(geom().join("view.bview.json")).unwrap();
    for want in [
        r#""crate": "geom""#,
        r#""target": "x86_64-unknown-linux-gnu""#,
        r#"{"name": "Point", "kind": "struct", "fields": [{"name": "x", "type": {"kind": "f64"}}, {"name": "y", "type": {"kind": "f64"}}]}"#,
        r#"{"name": "GeomError", "kind": "enum", "variants": [{"name": "TooFewPoints", "fields": [{"name": "have", "type": {"kind": "u64"}}]}, {"name": "EmptyName", "fields": []}]}"#,
        r#"{"name": "DropCounter", "kind": "object", "size": 8, "drop": "__blood_geom__DropCounter__drop"}"#,
        r#"{"owner": "Polygon", "name": "name", "symbol": "__blood_geom__Polygon__name", "params": [{"name": "self", "type": {"kind": "ref", "mut": false, "to": {"kind": "named", "name": "Polygon"}}}], "result": {"kind": "str"}, "error": null, "borrows": 0}"#,
        r#"{"owner": null, "name": "midpoint", "symbol": "__blood_geom__midpoint", "params": [{"name": "a", "type": {"kind": "named", "name": "Point"}}, {"name": "b", "type": {"kind": "named", "name": "Point"}}], "result": {"kind": "named", "name": "Point"}, "error": null, "borrows": null}"#,
    ] {
        assert!(view.contains(want), "no {want} in\n{view}");
    }
    assert!(!view.contains("debug_dump"));
}

/// Every wrapper of `geom`, called from C as Blood will call it.
#[test]
fn geom_works_from_c() {
    let run = run_c("geom", geom());
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// `geom` is built in a workspace that asks for `panic = "abort"`.
#[test]
fn panic_is_status_2() {
    let run = run_c("panic", geom());
    assert_eq!(stdout(&run), "status 2, then 1\n", "{}", stderr(&run));
    assert_eq!(run.status.code(), Some(0));
}

#[test]
fn driver_change_rebuilds() {
    let dir = fresh_dir("driver-change");
    let (cargo_blood, driver) = (dir.join("cargo-blood"), dir.join("blood-rustc"));
    std::fs::copy(CARGO_BLOOD, &cargo_blood).unwrap();
    std::fs::copy(BLOOD_RUSTC, &driver).unwrap();
    let compiles = || {
        let out = blood_build(&cargo_blood, "geom", &dir).output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        stderr(&out).contains("Compiling geom")
    };
    assert!(compiles(), "the first build");
    assert!(!compiles(), "nothing changed");
    // The same program at the same path, but another file: bytes after the end of an ELF are ignored.
    std::fs::OpenOptions::new().append(true).open(&driver).unwrap().write_all(b"changed").unwrap();
    assert!(compiles(), "the driver changed");
    assert!(!compiles(), "nothing changed since");
}

#[test]
fn missing_out_dir_is_restored() {
    let dir = fresh_dir("missing-out");
    let files = [dir.join("out/libblood_rust.a"), dir.join("out/view.bview.json")];
    let build = || {
        let out = blood_build(Path::new(CARGO_BLOOD), "geom", &dir).output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        files.each_ref().map(|f| std::fs::read(f).unwrap())
    };
    let first = build();
    files.iter().for_each(|f| std::fs::remove_file(f).unwrap());
    std::fs::remove_dir(dir.join("out")).unwrap();
    assert!(build() == first, "the restored pair differs");
    // Replacing an existing pair works too, and leaves nothing else behind.
    assert!(build() == first);
    let names = |d: &Path| {
        let mut names: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        names
    };
    assert_eq!(names(&dir), ["build", "out", "target"]);
    assert_eq!(names(&dir.join("out")), ["libblood_rust.a", "view.bview.json"]);
}

/// With `--target` cargo uses other directories, and by default it builds in the target directory. A compiler
/// cache in the user's configuration must stay out of it: it would restore a library without its view.
#[test]
fn target_and_cargo_configuration() {
    let dir = fresh_dir("target");
    let out = blood_build(Path::new(CARGO_BLOOD), "geom", &dir)
        .args(["--target", "x86_64-unknown-linux-gnu"])
        .env("CARGO_BUILD_BUILD_DIR", dir.join("target"))
        .env("CARGO_BUILD_RUSTC_WRAPPER", "/no/such/cache")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(dir.join("out/libblood_rust.a").exists() && dir.join("out/view.bview.json").exists());
}

/// `--out` replaces the whole directory, so it must not be one that holds anything else.
#[test]
fn foreign_out_dir_is_left_alone() {
    let dir = fresh_dir("foreign-out");
    std::fs::create_dir(dir.join("out")).unwrap();
    std::fs::write(dir.join("out/notes.txt"), "mine").unwrap();
    let out = blood_build(Path::new(CARGO_BLOOD), "geom", &dir).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("notes.txt"), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(dir.join("out/notes.txt")).unwrap(), "mine");
}
