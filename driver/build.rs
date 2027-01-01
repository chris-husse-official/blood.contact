//! Both tools belong to the toolchain they were built with: `blood-rustc` loads its rustc library,
//! `cargo-blood` runs its cargo.

use std::process::Command;

fn main() {
    let rustc = std::env::var("RUSTC").expect("cargo sets RUSTC");
    let out = Command::new(rustc).args(["--print", "sysroot"]).output().expect("run rustc");
    assert!(out.status.success(), "rustc --print sysroot failed");
    let sysroot = String::from_utf8(out.stdout).expect("sysroot is UTF-8");
    let sysroot = sysroot.trim();
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-env=BLOOD_SYSROOT={sysroot}");
    println!("cargo::rustc-link-arg-bins=-Wl,-rpath,{sysroot}/lib");
}
