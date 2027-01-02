//! What a build script can add to a crate: a source, a `cfg`, a variable, and a library in C.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(by_script)");
    println!("cargo::rustc-cfg=by_script");
    println!("cargo::rustc-env=SAID_BY_SCRIPT=said by the script");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let source = "#[cfg_attr(blood, blood::visible)] pub fn crate_generated(x: u32) -> u32 { x + 7 }";
    std::fs::write(out.join("generated.rs"), source).unwrap();
    // `cc` compiles for this machine only.
    if std::env::var("CARGO_CFG_TARGET_FAMILY").is_ok_and(|family| family == "unix") {
        std::fs::write(out.join("twice.c"), "int crate_twice(int x) { return 2 * x; }\n").unwrap();
        run(Command::new("cc").args(["-O1", "-fPIC", "-c", "twice.c", "-o", "twice.o"]).current_dir(&out));
        run(Command::new("ar").args(["crs", "libtwice.a", "twice.o"]).current_dir(&out));
        println!("cargo::rustc-link-search=native={}", out.display());
        println!("cargo::rustc-link-lib=static=twice");
    }
}

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|e| panic!("cannot run {command:?}: {e}"));
    assert!(status.success(), "{command:?}: {status}");
}
