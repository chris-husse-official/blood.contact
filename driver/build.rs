//! Both tools work with exactly one toolchain, which `cargo-blood` looks for when it runs.

fn main() {
    const FILE: &str = "../rust-toolchain.toml";
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={FILE}");
    let text = std::fs::read_to_string(FILE).expect("rust-toolchain.toml");
    let channel = text.lines().find_map(|l| l.strip_prefix("channel = \"")?.strip_suffix('"'));
    println!("cargo::rustc-env=BLOOD_TOOLCHAIN={}", channel.expect("a channel in rust-toolchain.toml"));
    println!("cargo::rustc-env=BLOOD_HOST={}", std::env::var("TARGET").expect("cargo sets TARGET"));
}
