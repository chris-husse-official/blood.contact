//! What cargo decides about a crate: its features, its workspace, what runs before `main`, and crates without `std`.

mod common;

use common::json::Json;
use common::*;
use std::path::Path;

/// Builds the crate in `source` with these options, and returns the view.
fn view_with(source: &Path, dir: &Path, options: &[&str]) -> Json {
    let out = blood_build_in(Path::new(CARGO_BLOOD), source, dir).args(options).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    read_view(&dir.join("out"))
}

/// The names of the functions, in the order of the view.
fn functions(view: &Json) -> Vec<String> {
    view["functions"].list().iter().map(|f| f["symbol"].str().rsplit("__").next().unwrap().to_string()).collect()
}

/// The features of the crate are those of its `Cargo.toml`, or those that the command names. They reach the
/// dependencies, and each choice gives a library of its own.
#[test]
fn features_are_chosen_as_with_cargo() {
    let dir = fresh_dir("features");
    let below = write_crate(&dir, "below", "", &[("src/lib.rs", "pub const LOUD: bool = cfg!(feature = \"loud\");")]);
    let krate = write_crate(
        &dir,
        "chosen",
        "below = { path = \"../below\" }",
        &[(
            "src/lib.rs",
            "#[cfg(feature = \"quiet\")] #[blood::visible] pub fn quiet() {}
             #[cfg(feature = \"loud\")] #[blood::visible] pub fn loud() { const { assert!(below::LOUD) } }
             #[cfg(feature = \"more\")] #[blood::visible] pub fn more() {}",
        )],
    );
    let add = |krate: &Path, features: &str| {
        let manifest = krate.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(manifest, format!("{text}[features]\n{features}\n")).unwrap();
    };
    add(&below, "loud = []");
    add(&krate, "default = [\"quiet\"]\nquiet = []\nloud = [\"below/loud\"]\nmore = []");
    for (options, want) in [
        (&[][..], &["quiet"][..]),
        (&["--features", "loud"], &["quiet", "loud"]),
        (&["--no-default-features"], &[]),
        (&["--no-default-features", "-F", "loud", "--features", "more"], &["loud", "more"]),
        (&["--all-features"], &["quiet", "loud", "more"]),
        (&[], &["quiet"]),
    ] {
        assert_eq!(functions(&view_with(&krate, &dir, options)), want, "{options:?}");
    }
    let unknown = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).args(["--features", "none"]).output().unwrap();
    assert!(!unknown.status.success() && stderr(&unknown).contains("none"), "{}", stderr(&unknown));
}

/// Cargo builds a dependency that lies inside of a workspace without being a member. It can inherit from it all the same.
#[test]
fn dependency_inside_of_a_workspace_that_does_not_know_it() {
    let dir = fresh_dir("no-member");
    let around = dir.join("around");
    std::fs::create_dir_all(around.join("inside/src")).unwrap();
    std::fs::write(around.join("Cargo.toml"), "[workspace]\n[workspace.package]\nedition = \"2024\"\n").unwrap();
    std::fs::write(around.join("inside/Cargo.toml"), "[package]\nname = \"inside\"\nversion = \"0.0.0\"\nedition.workspace = true\n").unwrap();
    std::fs::write(around.join("inside/src/lib.rs"), "").unwrap();
    let krate = write_crate(&dir, "outside", "inside = { path = \"../around/inside\" }", &[("src/lib.rs", "")]);
    let view = view_with(&krate, &dir, &[]);
    let sources: Vec<_> = view["sources"].list().iter().map(|s| s["path"].str()).collect();
    for file in ["../around/Cargo.toml", "../around/inside/Cargo.toml"] {
        assert!(sources.contains(&file), "no {file} in {sources:?}");
    }
}

/// The wrappers use `std`, and name it themselves.
#[test]
fn crate_without_std() {
    let source = "#![no_std]
        extern crate alloc;
        use alloc::{boxed::Box, string::{String, ToString}, vec::Vec};
        #[blood::visible] pub struct Bag(Vec<u32>);
        impl Bag {
            pub fn new() -> Bag { Bag(Vec::new()) }
            pub fn put(&mut self, n: u32) -> usize { self.0.push(n); self.0.len() }
            pub fn each(&self, mut f: impl FnMut(u32)) { self.0.iter().for_each(|&n| f(n)) }
            pub fn text(&self) -> String { self.0.iter().map(|n| n.to_string()).collect() }
        }
        #[blood::visible] pub enum Tree { Leaf, Node(Box<Tree>, Box<Tree>) }
        #[blood::visible] pub fn leaves(tree: Tree) -> u32 {
            match tree { Tree::Leaf => 1, Tree::Node(a, b) => leaves(*a) + leaves(*b) }
        }
        #[blood::visible] pub fn half(n: u32) -> Result<u32, String> {
            if n % 2 == 0 { Ok(n / 2) } else { Err(alloc::format!(\"{n} is odd\")) }
        }
        #[blood::visible] pub fn stops(n: u32) -> u32 { if n > 1 { panic!(\"{n} is too much\") } n }
        #[blood::visible] pub fn kept<T: Clone>(value: &T) -> T { value.clone() }";
    let dir = fresh_dir("no-std");
    let krate = write_crate(&dir, "bare", "", &[("src/lib.rs", source)]);
    view_with(&krate, &dir, &[]);
    let run = run_c("no_std", &dir.join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
    assert!(stderr(&run).contains("2 is too much"), "{}", stderr(&run));
}
