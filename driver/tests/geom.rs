//! `cargo blood build` on `conformance/geom`: what it produces, and when it builds again.

mod common;

use common::*;
use std::path::Path;
use std::process::Command;

#[test]
fn geom_builds_lib_and_wrappers() {
    let dir = built("geom");
    let nm = Command::new("nm")
        .args(["-g", "--defined-only"])
        .arg(dir.join("out/libblood_rust.a"))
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
    let view = std::fs::read_to_string(built("geom").join("out/view.bview.json")).unwrap();
    for want in [
        r#""crate": "geom""#,
        r#""target": "x86_64-unknown-linux-gnu""#,
        r#"{"name": "Point", "kind": "struct", "fields": [{"name": "x", "type": {"kind": "f64"}}, {"name": "y", "type": {"kind": "f64"}}]}"#,
        r#"{"name": "GeomError", "kind": "enum", "variants": [{"name": "TooFewPoints", "fields": [{"name": "have", "type": {"kind": "u64"}}]}, {"name": "EmptyName", "fields": []}]}"#,
        r#"{"name": "DropCounter", "kind": "object", "size": 8, "drop": "__blood_geom__DropCounter__drop", "send": true, "sync": true}"#,
        r#"{"owner": "Polygon", "name": "name", "symbol": "__blood_geom__Polygon__name", "params": [{"name": "self", "type": {"kind": "ref", "mut": false, "to": {"kind": "named", "name": "Polygon"}}}], "result": {"kind": "str"}, "error": null, "borrows": [[{"param": 0}]]}"#,
        r#"{"owner": null, "name": "midpoint", "symbol": "__blood_geom__midpoint", "params": [{"name": "a", "type": {"kind": "named", "name": "Point"}}, {"name": "b", "type": {"kind": "named", "name": "Point"}}], "result": {"kind": "named", "name": "Point"}, "error": null, "borrows": null}"#,
    ] {
        assert!(view.contains(want), "no {want} in\n{view}");
    }
    assert!(!view.contains("__debug_dump"), "skipped, but has a wrapper in\n{view}");
}

/// The test directories take gigabytes when they stay.
#[test]
fn test_directories_are_removed() {
    let dir = fresh_dir("removed");
    std::fs::write(dir.join("file"), "").unwrap();
    let path = dir.to_path_buf();
    drop(dir);
    assert!(!path.exists());

    let failed = std::panic::catch_unwind(|| {
        let dir = fresh_dir("removed-after-a-failure");
        std::panic::panic_any(dir.to_path_buf());
    });
    let path = failed.unwrap_err().downcast::<std::path::PathBuf>().unwrap();
    assert!(path.is_absolute() && !path.exists());
}

/// Every wrapper of `geom`, called from C as Blood will call it.
#[test]
fn geom_works_from_c() {
    let run = run_c("geom", &built("geom").join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// `geom` is built in a workspace that asks for `panic = "abort"`.
#[test]
fn panic_is_status_2() {
    let run = run_c("panic", &built("geom").join("out"));
    assert_eq!(stdout(&run), "status 2, then 1\n", "{}", stderr(&run));
    assert_eq!(run.status.code(), Some(0));
}

#[test]
fn driver_change_rebuilds() {
    let dir = fresh_dir("driver-change");
    let (cargo_blood, driver) = (dir.join("cargo-blood"), dir.join("blood-rustc"));
    // Another process writes them. A program can't start while it is open for writing, and what another test starts in
    // the meantime would keep a file of this process open.
    let shell = |script: &str, from: &str, to: &Path| {
        assert!(Command::new("sh").args(["-c", script, "sh", from]).arg(to).status().unwrap().success());
    };
    shell("cp \"$1\" \"$2\"", CARGO_BLOOD, &cargo_blood);
    shell("cp \"$1\" \"$2\"", BLOOD_RUSTC, &driver);
    let compiles = || {
        let out = blood_build(&cargo_blood, "geom", &dir).output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        stderr(&out).contains("Compiling geom")
    };
    assert!(compiles(), "the first build");
    assert!(!compiles(), "nothing changed");
    // The same program at the same path, but another file: bytes after the end of an ELF are ignored.
    shell("printf %s \"$1\" >> \"$2\"", "changed", &driver);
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

/// The directory is checked again when the build is done: a file that has appeared meanwhile survives.
#[test]
fn file_that_appears_during_the_build_survives() {
    let dir = fresh_dir("late-file");
    let build_script =
        r#"fn main() { std::fs::write(std::env::var("LATE_FILE").unwrap(), "mine").unwrap(); }"#;
    let files = [("build.rs", build_script), ("src/lib.rs", "#[blood::visible] pub fn one() -> u8 { 1 }")];
    let krate = write_crate(&dir, "late", "", &files);
    std::fs::create_dir(dir.join("out")).unwrap();
    std::fs::write(dir.join("out/view.bview.json"), "earlier").unwrap();
    let late = dir.join("out/notes.txt");
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).env("LATE_FILE", &late).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("notes.txt"), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(late).unwrap(), "mine");
    assert_eq!(std::fs::read_to_string(dir.join("out/view.bview.json")).unwrap(), "earlier");
    assert_eq!(names(&dir), ["build", "late", "out", "target"], "a temporary directory is left");
}

/// A link stays a link, and the directory it names gets the output.
#[test]
fn symlinked_out_dir_is_followed() {
    let dir = fresh_dir("symlink");
    std::fs::create_dir_all(dir.join("elsewhere/real")).unwrap();
    std::os::unix::fs::symlink("elsewhere/real", dir.join("out")).unwrap();
    for _ in 0..2 {
        let out = blood_build(Path::new(CARGO_BLOOD), "geom", &dir).output().unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(std::fs::read_link(dir.join("out")).unwrap(), Path::new("elsewhere/real"));
        assert_eq!(names(&dir.join("elsewhere")), ["real"]);
        assert_eq!(names(&dir.join("elsewhere/real")), ["libblood_rust.a", "view.bview.json"]);
    }
}

#[test]
fn current_directory_is_no_out_dir() {
    for out_dir in [".", "..", "no-such/.."] {
        let dir = fresh_dir("dot");
        let run = Command::new(CARGO_BLOOD)
            .args(["blood", "build", "--out", out_dir])
            .current_dir(&dir)
            .output()
            .unwrap();
        // There is no crate here, so this message can only come from before the build.
        assert!(stderr(&run).contains("`--out` needs a directory of its own"), "{}", stderr(&run));
        assert!(names(&dir).is_empty());
    }
}

/// Cargo runs the driver only on members of the workspace, so there would be no wrappers.
#[test]
fn package_outside_the_workspace() {
    let dir = fresh_dir("outside");
    write_crate(&dir, "outsider", "", &[("src/lib.rs", "pub fn three() -> u8 { 3 }")]);
    let krate = write_crate(&dir, "inside", "outsider = { path = \"../outsider\" }", &[("src/lib.rs", "")]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).args(["-p", "outsider"]).output().unwrap();
    assert!(!out.status.success());
    let message = stderr(&out);
    assert!(message.contains("`outsider` is not a member of this workspace"), "{message}");
    assert!(!message.contains("cargo clean"), "{message}");
}

/// All have one library and one view in cargo's directory, and each CPU is a library of its own. So a build must not
/// write there while another has yet to read what it wrote.
#[test]
fn builds_at_once_do_not_mix() {
    let dir = fresh_dir("at-once");
    let krate = write_crate(&dir, "twice", "", &[("src/lib.rs", "#[blood::visible] pub fn one() -> u8 { 1 }")]);
    let run = |n: usize| {
        // `--out` can be there more than once: each has one of its own too.
        blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
            .arg("--out")
            .arg(dir.join(format!("out-{n}")))
            .env("BLOOD_CPU", ["generic", "x86-64-v2", "x86-64-v3"][n % 3])
            .output()
            .unwrap()
    };
    let run = &run;
    std::thread::scope(|threads| {
        let all: Vec<_> = (0..9).map(|n| threads.spawn(move || run(n))).collect();
        for one in all {
            let out = one.join().unwrap();
            assert!(out.status.success(), "{}", stderr(&out));
        }
    });
}

/// The same, without luck: a build waits for the one that has the lock.
#[test]
fn a_build_waits_for_another() {
    let dir = fresh_dir("waits");
    let krate = write_crate(&dir, "waits", "", &[("src/lib.rs", "#[blood::visible] pub fn one() -> u8 { 1 }")]);
    std::fs::create_dir(dir.join("build")).unwrap();
    let other = std::fs::File::create(dir.join("build/blood-build.lock")).unwrap();
    other.lock().unwrap();
    let mut build = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir);
    let mut build = build.stderr(std::process::Stdio::piped()).spawn().unwrap();
    let mut said = std::io::BufReader::new(build.stderr.take().unwrap());
    let mut line = String::new();
    std::io::BufRead::read_line(&mut said, &mut line).unwrap();
    assert!(line.contains("waiting for another `cargo blood build`"), "{line}");
    assert!(!dir.join("out").exists());
    drop(other);
    std::io::copy(&mut said, &mut std::io::sink()).unwrap();
    assert!(build.wait().unwrap().success());
    assert!(dir.join("out/view.bview.json").exists());
}
