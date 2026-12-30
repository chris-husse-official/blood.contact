//! What the view says, and what the exposed types of other crates look like in it.

mod common;

use common::json::Json;
use common::*;
use std::fs;
use std::path::Path;

/// Builds the crate in `source` with every output under `dir`, and returns the view.
fn view_of(source: &Path, dir: &Path) -> Json {
    let out = blood_build_in(Path::new(CARGO_BLOOD), source, dir).output().unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    read_view(&dir.join("out"))
}

/// The `path`s of the view's sources, after checking that each names a file with that digest.
fn sources(out: &Path, view: &Json) -> Vec<String> {
    let sources = view["sources"].list().iter().map(|source| {
        let path = source["path"].str().to_string();
        assert!(!path.starts_with('/'), "{path}");
        assert_eq!(source["digest"].str(), digest(&out.join(&path)), "{path}");
        path
    });
    let sources: Vec<String> = sources.collect();
    assert!(sources.is_sorted_by(|a, b| a < b), "not sorted, or one twice: {sources:?}");
    sources
}

/// The reasons of the skipped items.
fn skipped<'a>(view: &'a Json, item: &str) -> &'a str {
    view["skipped"].find("item", item)["reason"].str()
}

fn has_function(view: &Json, symbol: &str) -> bool {
    view["functions"].list().iter().any(|f| f["symbol"].str() == symbol)
}

#[test]
fn digests_are_blake3() {
    let file = fresh_dir("digest").join("file");
    // From the test vectors of BLAKE3 and its paper's `b3sum`.
    fs::write(&file, "").unwrap();
    assert_eq!(digest(&file), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
    fs::write(&file, "abc").unwrap();
    assert_eq!(digest(&file), "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
}

#[test]
fn view_geom() {
    let out = built("geom");
    let view = read_view(&out);
    let keys = [
        "schema_version",
        "crate",
        "rustc",
        "target",
        "lib_digest",
        "sources",
        "types",
        "functions",
        "skipped",
    ];
    assert_eq!(view.keys(), keys);
    assert_eq!(view["schema_version"], Json::Number(1));
    assert_eq!(view["crate"].str(), "geom");
    assert!(view["rustc"].str().starts_with("rustc 1.95.0-nightly ("), "{:?}", view["rustc"]);
    assert_eq!(view["lib_digest"].str(), digest(&out.join("libblood_rust.a")));

    let name = view["functions"].find("symbol", "__blood_geom__Polygon__name");
    assert_eq!(name["borrows"], Json::Number(0));
    assert_eq!(name["result"]["kind"].str(), "str");

    assert_eq!(view["skipped"].list().len(), 1);
    assert_eq!(skipped(&view, "Polygon::debug_dump"), "marked `blood::skip`");

    let sources = sources(&out, &view);
    let ends: Vec<_> = sources.iter().map(|s| s.rsplit_once("/conformance/").unwrap().1).collect();
    assert_eq!(ends, ["Cargo.lock", "Cargo.toml", "geom/Cargo.toml", "geom/src/lib.rs"]);
}

#[test]
fn expose_plainlib() {
    let dir = fresh_dir("expose");
    let build = blood_build(Path::new(CARGO_BLOOD), "expose", &dir).output().unwrap();
    assert!(build.status.success(), "{}", stderr(&build));
    let out = dir.join("out");
    let view = read_view(&out);

    let bump = view["functions"].find("symbol", "__blood_expose__Counter__bump");
    assert_eq!(bump["owner"].str(), "Counter");
    assert!(has_function(&view, "__blood_expose__add_all"));
    assert_eq!(view["types"].find("name", "Counter")["kind"].str(), "object");
    assert_eq!(view["types"].find("name", "Span")["kind"].str(), "struct");
    let moment = view["types"].find("name", "Moment");
    assert_eq!(moment.keys(), ["name", "kind", "size"]);
    assert_eq!((moment["kind"].str(), &moment["size"]), ("inline", &Json::Number(16)));

    assert_eq!(skipped(&view, "Counter::add_all"), "generic: expose it through a free function");
    assert_eq!(skipped(&view, "Counter::words"), "the result `Vec<String>` cannot cross to Blood");
    assert_eq!(skipped(&view, "Moment::reset"), "not in the list of `blood::expose`");
    assert_eq!(view["skipped"].list().len(), 3);
    // What the list leaves out was the user's choice; the rest has to be said.
    let messages = stderr(&build);
    for want in ["`Counter::add_all`: generic: expose it through a free function", "`Counter::words`"] {
        assert!(messages.contains(want), "no {want} in\n{messages}");
    }
    assert!(!messages.contains("reset"), "{messages}");

    let sources = sources(&out, &view);
    let ends: Vec<_> = sources.iter().map(|s| s.rsplit_once("/conformance/").unwrap().1).collect();
    let want = [
        "Cargo.lock",
        "Cargo.toml",
        "expose/Cargo.toml",
        "expose/src/lib.rs",
        "plainlib/Cargo.toml",
        "plainlib/src/lib.rs",
    ];
    assert_eq!(ends, want);

    let run = run_c("expose", &out);
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// A crate from the registry: exposed the same way, and not among the sources.
#[test]
fn expose_ropey() {
    let out = built("rope");
    let view = read_view(&out);
    let names: Vec<_> = view["functions"].list().iter().map(|f| f["name"].str()).collect();
    assert_eq!(names, ["from_str", "len_chars", "insert"]);
    assert_eq!(skipped(&view, "Rope::remove"), "not in the list of `blood::expose`");
    let sources = sources(&out, &view);
    let ends: Vec<_> = sources.iter().map(|s| s.rsplit_once("/conformance/").unwrap().1).collect();
    assert_eq!(ends, ["Cargo.lock", "Cargo.toml", "rope/Cargo.toml", "rope/src/lib.rs"]);
    let run = run_c("rope", &out);
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

/// The view as `blood-rustc` leaves it for a crate of one file.
fn compiled(source: &str) -> Json {
    let dir = fresh_dir("compiled");
    let out = compile(&dir, "good", &[], source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

/// Every method of these types either crosses or is listed with its reason, and the wrappers compile.
#[test]
fn expose_without_a_list_accounts_for_every_method() {
    let view = compiled(
        "#[blood::expose] pub use std::time::Duration;
         #[blood::expose] pub use std::fs::File;",
    );
    assert_eq!(view["types"].find("name", "Duration")["kind"].str(), "inline");
    assert!(has_function(&view, "__blood_good__Duration__from_millis"));
    assert_eq!(skipped(&view, "Duration::as_millis"), "the result `u128` cannot cross to Blood");
    assert_eq!(
        skipped(&view, "Duration::from_weeks"),
        "unstable: it needs the feature `duration_constructors`"
    );
    assert_eq!(skipped(&view, "File::open"), "generic: expose it through a free function");
    assert!(skipped(&view, "File::set_permissions").contains("`Permissions`"));
}

/// Such an enum is opaque like any other type that may grow, and `Copy` puts its bytes inline.
#[test]
fn non_exhaustive_copy_enum_is_inline() {
    let view = compiled(
        "#[blood::visible] #[derive(Clone, Copy)] #[non_exhaustive] pub enum E { A, B }
         impl E { pub fn is_a(self) -> bool { matches!(self, E::A) } }",
    );
    assert_eq!(view["types"].find("name", "E")["kind"].str(), "inline");
}

/// Everything local that can change the library, wherever it lies.
#[test]
fn sources_of_every_kind() {
    let dir = fresh_dir("sources");
    write_crate(
        &dir,
        "dependency",
        "",
        &[("src/lib.rs", "pub const TEXT: &str = include_str!(\"../../shared text.txt\");")],
    );
    fs::write(dir.join("shared text.txt"), "shared").unwrap();
    // Tells cargo what it reads: one file outside the package and a directory.
    let build_script = r#"fn main() {
        println!("cargo::rerun-if-changed=../schema.txt");
        println!("cargo::rerun-if-changed=data");
        let out = std::env::var("OUT_DIR").unwrap();
        std::fs::write(format!("{out}/generated.rs"), "pub const N: u8 = 1;").unwrap();
    }"#;
    fs::write(dir.join("schema.txt"), "schema").unwrap();
    let krate = write_crate(
        &dir,
        "consumer",
        "dependency = { path = \"../dependency\" }",
        &[
            ("build.rs", build_script),
            ("src/lib.rs", "mod inner; include!(concat!(env!(\"OUT_DIR\"), \"/generated.rs\"));"),
            (
                "src/inner.rs",
                "#[blood::visible] pub fn n() -> usize { dependency::TEXT.len() + crate::N as usize }",
            ),
            ("unused.txt", "not read by anything"),
        ],
    );
    fs::create_dir_all(krate.join("data/deep")).unwrap();
    fs::write(krate.join("data/deep/table.csv"), "1").unwrap();
    fs::create_dir(krate.join(".cargo")).unwrap();
    // Without an override this would make the paths that cargo reports relative.
    fs::write(krate.join(".cargo/config.toml"), "[build]\ndep-info-basedir = \"..\"\n").unwrap();
    // The directory of the view does not exist yet, and one above it is a link.
    fs::create_dir_all(dir.join("real/deeper")).unwrap();
    std::os::unix::fs::symlink("real/deeper", dir.join("link")).unwrap();
    let build = || {
        let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
            .args(["--out"])
            .arg(dir.join("link/out"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", stderr(&out));
        read_view(&dir.join("link/out"))
    };
    let view = build();
    let want = [
        "../../../consumer/.cargo/config.toml",
        "../../../consumer/Cargo.lock",
        "../../../consumer/Cargo.toml",
        "../../../consumer/build.rs",
        "../../../consumer/data/deep/table.csv",
        "../../../consumer/src/inner.rs",
        "../../../consumer/src/lib.rs",
        "../../../dependency/Cargo.toml",
        "../../../dependency/src/lib.rs",
        "../../../schema.txt",
        "../../../shared text.txt",
    ];
    assert_eq!(sources(&dir.join("link/out"), &view), want);

    // An edit shows, and only there.
    let old = view["sources"].find("path", "../../../shared text.txt")["digest"].str().to_string();
    fs::write(dir.join("shared text.txt"), "changed").unwrap();
    assert_ne!(digest(&dir.join("shared text.txt")), old);
    assert_eq!(sources(&dir.join("link/out"), &build()), want);
}

/// Cargo reruns such a script when any file of the package changes, so each of them is a source.
#[test]
fn build_script_that_does_not_say_what_it_reads() {
    let dir = fresh_dir("silent-script");
    let build_script = r#"fn main() { println!("cargo::rustc-env=N={}", include_str!("n.txt")); }"#;
    let files = [
        ("build.rs", build_script),
        ("n.txt", "1"),
        ("read-at-run-time.txt", "2"),
        (".hidden", ""),
        ("src/lib.rs", "#[blood::visible] pub fn n() -> usize { env!(\"N\").len() }"),
    ];
    let krate = write_crate(&dir, "silent", "", &files);
    write_crate(&krate, "nested", "", &[("src/lib.rs", "")]);
    let out = krate.join("rust-out");
    // Built twice: the second time the output is in the package too.
    for _ in 0..2 {
        let run = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir)
            .arg("--out")
            .arg(&out)
            .env("CARGO_TARGET_DIR", krate.join("target"))
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", stderr(&run));
        assert_eq!(
            sources(&out, &read_view(&out)),
            [
                "../Cargo.lock",
                "../Cargo.toml",
                "../build.rs",
                "../n.txt",
                "../read-at-run-time.txt",
                "../src/lib.rs"
            ]
        );
    }
}

/// A path dependency can take settings from the root of a workspace that the consumer is not in.
#[test]
fn workspace_of_a_dependency() {
    let dir = fresh_dir("other-workspace");
    fs::create_dir_all(dir.join("other/member/src")).unwrap();
    fs::write(
        dir.join("other/Cargo.toml"),
        "[workspace]\nmembers = [\"member\"]\n[workspace.package]\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("other/member/Cargo.toml"),
        "[package]\nname = \"member\"\nversion = \"0.0.0\"\nedition.workspace = true\n",
    )
    .unwrap();
    fs::write(dir.join("other/member/src/lib.rs"), "").unwrap();
    let krate =
        write_crate(&dir, "consumer", "member = { path = \"../other/member\" }", &[("src/lib.rs", "")]);
    let view = view_of(&krate, &dir);
    let sources = sources(&dir.join("out"), &view);
    assert!(sources.contains(&"../other/Cargo.toml".to_string()), "{sources:?}");
    assert!(sources.contains(&"../other/member/Cargo.toml".to_string()), "{sources:?}");
}

/// A file saved while cargo runs may or may not be in the library. The view must not call it built.
#[test]
fn edit_during_the_build_is_built() {
    let dir = fresh_dir("edit");
    // The script runs when rustc has already read the dependency, and edits it once.
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=build.rs");
        println!("cargo::rustc-check-cfg=cfg(edited)");
        if dependency::EDITED {
            println!("cargo::rustc-cfg=edited");
        } else {
            std::fs::write("../dependency/src/lib.rs", "pub const EDITED: bool = true;").unwrap();
        }
    }"#;
    write_crate(&dir, "dependency", "", &[("src/lib.rs", "pub const EDITED: bool = false;")]);
    let krate = write_crate(
        &dir,
        "consumer",
        "[build-dependencies]\ndependency = { path = \"../dependency\" }",
        &[("build.rs", script), ("src/lib.rs", "#[cfg(edited)] #[blood::visible] pub fn new() {}")],
    );
    let view = view_of(&krate, &dir);
    assert!(has_function(&view, "__blood_consumer__new"), "{view:?}");
    sources(&dir.join("out"), &view);

    // A script that does so at every run never settles.
    let script = r#"fn main() {
        println!("cargo::rerun-if-changed=no-such-file");
        std::fs::write("src/lib.rs", "").unwrap();
    }"#;
    let krate = write_crate(&dir, "restless", "", &[("build.rs", script), ("src/lib.rs", "")]);
    let out = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("src/lib.rs"), "{}", stderr(&out));
    assert!(stderr(&out).contains("changes"), "{}", stderr(&out));
}
