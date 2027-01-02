//! `cargo-blood import`: what it puts where, what it leaves alone, and what it says when something is missing.

mod common;

use common::json::Json;
use common::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const HOST: &str = "x86_64-unknown-linux-gnu";
const TOOLCHAIN: &str = "nightly-2026-02-03";
const GOOD: &str =
    "pub struct Top(u8); impl Top { pub fn new() -> Top { Top(7) } pub fn get(&self) -> u8 { self.0 } }
    pub fn wide(x: i128) -> i128 { x }";

/// A project that imports crates.
struct Project {
    /// What is removed in the end.
    dir: FreshDir,
    root: PathBuf,
    target: &'static str,
    profile: &'static str,
}

impl Project {
    fn new(name: &str) -> Project {
        let dir = fresh_dir("import-command");
        let root = dir.join(name);
        std::fs::create_dir(&root).unwrap();
        Project { dir, root, target: HOST, profile: "{}" }
    }

    /// Writes a local crate outside of the project.
    fn krate(&self, name: &str, dependencies: &str, text: &str) -> PathBuf {
        write_crate(&self.dir, name, dependencies, &[("src/lib.rs", text)])
    }

    fn out(&self) -> PathBuf {
        self.root.join(".blood/rust").join(self.target)
    }

    fn current(&self) -> PathBuf {
        self.out().join("current")
    }

    fn lock(&self) -> PathBuf {
        self.root.join("Cargo.lock")
    }

    fn request(&self) -> PathBuf {
        self.root.join("request.json")
    }

    /// The command for a request with these crates.
    fn command(&self, crates: &[String]) -> Command {
        let request = format!(
            "{{\"target\": \"{}\", \"profile\": {},\n \"crates\": [{}]}}\n",
            self.target,
            self.profile,
            crates.join(",\n  ")
        );
        std::fs::write(self.request(), request).unwrap();
        let mut command = Command::new(CARGO_BLOOD);
        command.arg("import").arg(self.request()).arg("--lock").arg(self.lock()).arg("--out").arg(self.out());
        command.current_dir(&self.root).stdin(Stdio::null()).env_remove("RUSTFLAGS").env_remove("BLOOD_CPU");
        // The tests have it, and users don't.
        command.env_remove("LD_LIBRARY_PATH");
        command
    }

    fn import(&self, crates: &[String]) -> Output {
        self.command(crates).output().unwrap()
    }

    fn good(&self, crates: &[String]) -> Output {
        let out = self.import(crates);
        assert!(out.status.success(), "{}", stderr(&out));
        out
    }

    /// The message of an import that fails with 1.
    fn refused(&self, crates: &[String]) -> String {
        let out = self.import(crates);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert_eq!(stdout(&out), "");
        for word in ["mark", "expose", "visible", "bridge", "cargo blood build"] {
            assert!(!stderr(&out).contains(word), "`{word}` in {}", stderr(&out));
        }
        stderr(&out)
    }

    fn view(&self, by: &str) -> Json {
        read_view(&self.current().join(by))
    }

    fn state(&self) -> Json {
        Json::parse(&std::fs::read_to_string(self.current().join("state.json")).unwrap())
    }

    /// Each file that was published, with its bytes.
    fn published(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, found: &mut Vec<(PathBuf, Vec<u8>)>) {
            for name in names(dir) {
                let path = dir.join(name);
                if path.is_dir() {
                    walk(&path, found);
                } else {
                    found.push((path.clone(), std::fs::read(&path).unwrap()));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.current(), &mut found);
        found
    }
}

/// An entry of the request for a local crate.
fn local(name: &str, path: &Path) -> String {
    format!(r#"{{"name": "{name}", "as": "{name}", "path": "{}"}}"#, path.display())
}

fn has_function(view: &Json, name: &str) -> bool {
    view["functions"].list().iter().any(|f| f["name"].str() == name)
}

#[test]
fn it_publishes_a_library_and_its_views() {
    let project = Project::new("project");
    let back = project.krate("back", "", GOOD);
    let front = project.krate("front", "", "pub fn twice(x: u32) -> u32 { x * 2 }");
    let renamed = format!(r#"{{"name": "front", "as": "other", "path": "{}"}}"#, front.display());
    let crates = [local("back", &back), renamed];
    let out = project.good(&crates);
    assert_eq!(stdout(&out), "back 0.0.0: 2 functions, 1 left out\nother 0.0.0: 1 functions, 0 left out\n");

    assert_eq!(names(&project.current()), ["back", "libblood_rust.a", "other", "state.json"]);
    assert_eq!(names(&project.out()), ["current", "work"]);
    assert_eq!(names(&project.root), [".blood", "Cargo.lock", "request.json"]);
    let library = digest(&project.current().join("libblood_rust.a"));
    for by in ["back", "other"] {
        assert_eq!(names(&project.current().join(by)), ["view.bview.json"]);
        assert_eq!(project.view(by)["lib_digest"].str(), library);
        assert_eq!(project.view(by)["target"].str(), HOST);
    }
    assert!(has_function(&project.view("back"), "get") && has_function(&project.view("other"), "twice"));

    let state = project.state();
    assert_eq!(state["schema_version"], Json::Number(1));
    assert_eq!(state["request"].str(), digest(&project.request()));
    assert_eq!(state["lock"].str(), digest(&project.lock()));
    let tools = project.dir.join("tools");
    std::fs::write(&tools, [CARGO_BLOOD, BLOOD_RUSTC].map(|f| std::fs::read(f).unwrap()).concat()).unwrap();
    assert_eq!(state["tools"].str(), digest(&tools));
    assert_eq!((state["cpu"].str(), state["rustflags"].str()), ("", ""));
    assert_eq!((state["versions"]["back"].str(), state["versions"]["other"].str()), ("0.0.0", "0.0.0"));
    let sources: Vec<_> =
        state["sources"].list().iter().map(|s| (s["path"].str(), s["digest"].str())).collect();
    for file in ["back/Cargo.toml", "back/src/lib.rs", "front/Cargo.toml", "front/src/lib.rs"] {
        let path = project.dir.canonicalize().unwrap().join(file);
        assert!(sources.contains(&(path.to_str().unwrap(), &*digest(&path))), "no {file} in {sources:?}");
    }
    assert_eq!(sources.len(), 4, "{sources:?}");

    // What the state says is what the next one was made with.
    let out = project
        .command(&crates)
        .env("BLOOD_CPU", "x86-64-v2")
        .env("RUSTFLAGS", "-Cdebuginfo=0")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let state = project.state();
    assert_eq!((state["cpu"].str(), state["rustflags"].str()), ("x86-64-v2", "-Cdebuginfo=0"));
    // And back: cargo still has the first library, whose views are gone.
    project.good(&crates);
    assert_eq!(project.view("back")["lib_digest"].str(), digest(&project.current().join("libblood_rust.a")));
}

#[test]
fn another_request_and_another_source_count() {
    let project = Project::new("project");
    let back = project.krate("back", "", GOOD);
    project.good(&[local("back", &back)]);
    std::fs::write(back.join("src/lib.rs"), "pub fn new_one() {}").unwrap();
    project.good(&[local("back", &back)]);
    assert!(has_function(&project.view("back"), "new_one") && !has_function(&project.view("back"), "get"));
    let required = local("back", &back).replace('}', r#", "require": ["missing"]}"#);
    assert!(project.refused(&[required]).contains("missing"));
}

/// Cargo has compiled it before, as a crate that another one needs.
#[test]
fn a_crate_that_is_named_later_says_what_it_needs() {
    let project = Project::new("project");
    let back = project.krate(
        "back",
        "",
        "#[cfg_attr(blood, blood::visible)] pub fn bad(x: i128) {} pub struct Thing;",
    );
    let front = project.krate(
        "front",
        &format!("back = {{ path = {back:?} }}"),
        "pub fn one(_: &back::Thing) {} pub fn two() {}",
    );
    project.good(&[local("front", &front)]);
    let message = project.import(&[local("front", &front), local("back", &back)]);
    assert_eq!(message.status.code(), Some(1), "{}", stderr(&message));
    assert!(stderr(&message).contains("bad"), "{}", stderr(&message));
}

#[test]
fn the_lock_is_kept() {
    let project = Project::new("project");
    let crates = [local("back", &project.krate("back", "", GOOD))];
    project.good(&crates);
    let before = std::fs::read(project.lock()).unwrap();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    std::fs::File::options().write(true).open(project.lock()).unwrap().set_modified(old).unwrap();
    project.good(&crates);
    assert_eq!(std::fs::read(project.lock()).unwrap(), before);
    assert_eq!(project.lock().metadata().unwrap().modified().unwrap(), old);
}

/// What needs another lock fails before it builds anything, and says what would change it.
#[test]
fn a_locked_import_leaves_the_lock_as_it_is() {
    let project = Project::new("project");
    let back = project.krate("back", "", GOOD);
    let front = project.krate("front", "", "pub fn one() {}");
    let (one, two) = ([local("back", &back)], [local("back", &back), local("front", &front)]);
    let message = format!(
        "{} would have to change, and this command may not do that: run `blood check` to bring it up to date\n",
        project.lock().display()
    );
    let refused = |crates: &[String], flags: &[&str]| {
        let out = project.command(crates).args(flags).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(stderr(&out).ends_with(&message), "{}", stderr(&out));
        assert!(!stderr(&out).contains("Compiling"), "{}", stderr(&out));
    };
    for flags in [&["--locked"][..], &["--offline", "--locked"]] {
        refused(&one, flags);
        assert!(!project.lock().exists() && !project.current().exists());
    }

    project.good(&one);
    let (lock, before) = (std::fs::read(project.lock()).unwrap(), project.published());
    for flags in [&["--locked"][..], &["--offline", "--locked"]] {
        refused(&two, flags);
        assert_eq!(std::fs::read(project.lock()).unwrap(), lock);
        assert!(project.published() == before, "the last good import has changed");
    }

    // What the lock has already is no change to it.
    std::fs::write(back.join("src/lib.rs"), "pub fn new_one() {}").unwrap();
    let out = project.command(&one).args(["--offline", "--locked"]).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(has_function(&project.view("back"), "new_one"));
    assert_eq!(std::fs::read(project.lock()).unwrap(), lock);
}

#[test]
fn nothing_is_written_beside_a_local_crate() {
    let project = Project::new("project");
    let back = project.krate("back", "", GOOD);
    let all = || (names(&back), names(&back.join("src")));
    let before = all();
    project.good(&[local("back", &back)]);
    assert_eq!(all(), before);
}

#[test]
fn a_folder_with_a_space_and_an_umlaut() {
    // The second one is an `a` and a mark for it.
    for name in ["mein Projekt ä", "mein Projekt a\u{308}"] {
        let project = Project::new(name);
        let outside = project.dir.join("nebenan ö");
        std::fs::create_dir(&outside).unwrap();
        let back = write_crate(&outside, "back", "", &[("src/lib.rs", GOOD)]);
        project.good(&[local("back", &back)]);
        assert!(has_function(&project.view("back"), "get"));
        let sources = &project.state()["sources"];
        assert!(
            sources.list().iter().any(|s| Path::new(s["path"].str()).ends_with("nebenan ö/back/src/lib.rs"))
        );
    }
}

/// A failed import says `text`, and the one before it stays.
fn assert_fails_and_keeps(change: impl Fn(&Path), texts: &[&str]) {
    let project = Project::new("project");
    let back = project.krate("back", "", GOOD);
    project.good(&[local("back", &back)]);
    let (before, lock) = (project.published(), std::fs::read(project.lock()).unwrap());
    change(&back);
    let message = project.refused(&[local("back", &back)]);
    for text in texts {
        assert!(message.contains(text), "no `{text}` in {message}");
    }
    assert!(project.published() == before, "the last good import has changed");
    assert_eq!(std::fs::read(project.lock()).unwrap(), lock);
    assert_eq!(names(&project.out()), ["current", "work"]);
}

#[test]
fn a_crate_that_does_not_compile() {
    let change =
        |krate: &Path| std::fs::write(krate.join("src/lib.rs"), "pub fn f() -> u8 { \"text\" }").unwrap();
    assert_fails_and_keeps(change, &["error[E0308]: mismatched types", "could not compile `back`"]);
}

#[test]
fn a_build_script_that_fails() {
    let script = "fn main() { eprintln!(\"libfoo is not installed\"); std::process::exit(1) }";
    assert_fails_and_keeps(
        |krate| std::fs::write(krate.join("build.rs"), script).unwrap(),
        &["libfoo is not installed"],
    );
}

#[test]
fn a_crate_for_a_newer_rust() {
    let needs = format!("`back` needs a newer Rust than {TOOLCHAIN}");
    let says = |krate: &Path| {
        let manifest = krate.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(manifest, text.replace("edition", "rust-version = \"1.99\"\nedition")).unwrap();
    };
    assert_fails_and_keeps(says, &[&needs, "1.99"]);
    let uses = |krate: &Path| {
        std::fs::write(krate.join("src/lib.rs"), "pub fn f() { std::intrinsics::breakpoint() }").unwrap()
    };
    assert_fails_and_keeps(uses, &[&needs, "core_intrinsics"]);
}

/// A `CARGO_HOME` that has this one crate in place of crates.io.
fn home_with(dir: &Path, name: &str, text: &str) -> PathBuf {
    let (home, registry) = (dir.join("cargo-home"), dir.join("registry"));
    // Cargo's place for a name of four letters or more.
    let index = registry.join("index").join(&name[..2]).join(&name[2..4]);
    for dir in [&home, &index] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let package = format!("{name}-0.0.0");
    std::fs::rename(write_crate(dir, name, "", &[("src/lib.rs", text)]), dir.join(&package)).unwrap();
    let archive = registry.join(format!("{package}.crate"));
    let packed =
        Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(dir).arg(&package).status().unwrap();
    assert!(packed.success());
    let sum = stdout(&Command::new("sha256sum").arg(&archive).output().unwrap());
    let sum = sum.split(' ').next().unwrap();
    let line = format!(
        r#"{{"name": "{name}", "vers": "0.0.0", "deps": [], "cksum": "{sum}", "features": {{}}, "yanked": false}}"#
    );
    std::fs::write(index.join(name), line + "\n").unwrap();
    let source = format!(
        "[source.crates-io]\nreplace-with = \"here\"\n[source.here]\nlocal-registry = \"{}\"\n",
        registry.display()
    );
    std::fs::write(home.join("config.toml"), source).unwrap();
    home
}

#[test]
fn a_crate_that_may_need_a_newer_rust() {
    let text = "pub fn f(x: &mut [u8]) { x.in_a_later_version() }";
    let may = format!("does not compile with Rust {TOOLCHAIN}: it may need a newer one");
    let project = Project::new("project");
    let home = home_with(&project.dir, "front", text);
    let crates = [r#"{"name": "front", "as": "front", "version": "0.0.0"}"#.to_string()];
    let out = project.command(&crates).env("CARGO_HOME", &home).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("error[E0599]"), "{}", stderr(&out));
    assert!(stderr(&out).contains(&format!("`front` {may}")), "{}", stderr(&out));
    // The user's own crate has a mistake.
    let said = project.refused(&[local("back", &project.krate("back", "", text))]);
    assert!(said.contains("error[E0599]") && !said.contains(&may), "{said}");
}

#[test]
fn without_a_network() {
    let project = Project::new("project");
    let home = project.dir.join("cargo-home");
    std::fs::create_dir(&home).unwrap();
    let crates = [r#"{"name": "jiff", "as": "jiff", "version": "0.2"}"#.to_string()];
    let says = "`jiff` is not on this machine yet, and a network is needed to get it";
    let offline = project.command(&crates).arg("--offline").env("CARGO_HOME", &home).output().unwrap();
    assert_eq!(offline.status.code(), Some(1));
    assert!(stderr(&offline).contains(says), "{}", stderr(&offline));
    // Nobody listens there.
    let mut unplugged = project.command(&crates);
    unplugged
        .env("CARGO_HOME", &home)
        .env("CARGO_NET_RETRY", "0")
        .env("CARGO_HTTP_PROXY", "http://127.0.0.1:1");
    let unplugged = unplugged.output().unwrap();
    assert_eq!(unplugged.status.code(), Some(1));
    assert!(stderr(&unplugged).contains(says), "{}", stderr(&unplugged));
    assert!(!project.current().exists() && !project.lock().exists());
}

#[test]
fn no_toolchain() {
    let mut project = Project::new("project");
    let home = project.dir.join("rustup-home");
    std::fs::create_dir(&home).unwrap();
    let crates = [local("back", &project.krate("back", "", GOOD))];
    let needs = format!("this package uses Rust crates, which needs Rust {TOOLCHAIN}\n");
    let command = format!("  rustup toolchain install {TOOLCHAIN} --profile minimal");
    let out = project.command(&crates).env("RUSTUP_HOME", &home).output().unwrap();
    assert_eq!((out.status.code(), stderr(&out)), (Some(3), format!("{needs}{command}\n")));
    assert!(!home.join("toolchains").exists() || names(&home.join("toolchains")).is_empty());

    project.target = "wasm32-wasip1";
    let out = project.command(&crates).env("RUSTUP_HOME", &home).output().unwrap();
    assert_eq!(
        (out.status.code(), stderr(&out)),
        (Some(3), format!("{needs}{command} --target wasm32-wasip1\n"))
    );

    let out = project.command(&crates).env("PATH", &home).output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    let first = "this package uses Rust crates, which needs rustup: https://rustup.rs";
    assert_eq!(stderr(&out).lines().next(), Some(first));
    assert!(!project.root.join(".blood").exists());
}

/// The toolchain is there, and the library of Rust's for the target is not.
#[test]
fn no_target() {
    let mut project = Project::new("project");
    project.target = "wasm32-wasip2";
    let out = project.import(&[local("back", &project.krate("back", "", GOOD))]);
    assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
    assert!(stderr(&out).ends_with("--profile minimal --target wasm32-wasip2\n"), "{}", stderr(&out));
}

#[test]
fn the_profile_reaches_cargo() {
    let mut project = Project::new("project");
    let crates = [local("back", &project.krate("back", "", GOOD))];
    let profile = |project: &Project| {
        let manifest = std::fs::read_to_string(project.out().join("work/crate/Cargo.toml")).unwrap();
        let (_, profile) = manifest.split_once("[profile.release]\n").expect("a profile");
        profile.to_string()
    };
    project.good(&crates);
    assert_eq!(profile(&project), "panic = \"unwind\"\n");
    project.profile = r#"{"lto": "thin", "opt_level": 2, "codegen_units": 1}"#;
    project.good(&crates);
    let all = "panic = \"unwind\"\nlto = \"thin\"\nopt-level = 2\ncodegen-units = 1\n";
    assert_eq!(profile(&project), all);
}

#[test]
fn on_wasm() {
    let mut project = Project::new("project");
    project.target = "wasm32-wasip1";
    project.good(&[local("back", &project.krate("back", "", GOOD))]);
    assert_eq!(project.view("back")["target"].str(), "wasm32-wasip1");
    assert!(has_function(&project.view("back"), "get"));
    assert!(project.current().join("libblood_rust.a").is_file());
}

/// Nothing can be left out to help: the whole library would use the allocator. The crate that has it can be one that the
/// project does not name.
#[test]
fn an_allocator_on_wasm() {
    let mut project = Project::new("project");
    project.target = "wasm32-wasip1";
    let source = "
        use std::alloc::{GlobalAlloc, Layout, System};
        struct Own;
        unsafe impl GlobalAlloc for Own {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 { unsafe { System.alloc(l) } }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
        }
        #[global_allocator] static OWN: Own = Own;
        pub fn one() -> u8 { 1 }";
    let back = project.krate("back", "", source);
    let needs_back = format!("back = {{ path = {back:?} }}");
    let front = project.krate("front", &needs_back, "pub fn two() -> u8 { back::one() + 1 }");
    for krate in [local("back", &back), local("front", &front)] {
        let message = project.refused(&[krate]);
        for part in ["`back` cannot be used on wasm", "global allocator of its own", "share one memory"] {
            assert!(message.contains(part), "no `{part}` in {message}");
        }
        for part in ["#[", "cfg"] {
            assert!(!message.contains(part), "`{part}` in {message}");
        }
    }
    assert!(!project.current().exists());
}

/// A cache for rustc can give a library other paths of its sources than those that it has. The import reads the sources: for
/// the package to add, and for what is hidden.
#[test]
fn no_cache_comes_between() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new("project");
    let back = project.krate("back", "", "pub struct Thing(u8);");
    let source = "
        pub mod open { pub fn shown() {} }
        #[doc(hidden)] pub use open::shown as hidden;
        pub fn take(x: back::Thing) { drop(x) }";
    let front = project.krate("front", &format!("back = {{ path = {back:?} }}\n"), source);
    let cache = project.dir.join("cache");
    std::fs::write(&cache, "#!/bin/sh\nexec \"$@\" --remap-path-prefix=\"$PWD\"=/proc/self/cwd\n").unwrap();
    std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = project.command(&[local("front", &front)]).env("BLOOD_RUSTC_CACHE", &cache).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let view = project.view("front");
    assert!(has_function(&view, "shown") && !has_function(&view, "hidden"), "{:?}", view["functions"]);
    let why = view["skipped"].find("item", "take")["reason"].str();
    assert_eq!(why, "needs the type `Thing` of the crate `back`: add `back` to `crates`");
}
