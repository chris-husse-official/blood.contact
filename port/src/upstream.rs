//! `upstream.tests`: every test of the crate, made from its source and from what cargo lists.

use crate::blood;
use crate::port::Upstream;
use crate::rust::{Found, Target, doc_test, public, relative};
use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Names that a crate shares with std's lists and iterators, or that a bridge writes in another way: that a test uses one
/// says little about it.
const COMMON: &[&str] = &["contains", "iter", "len", "new", "take"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// `None` if the tool could not find the text of the test. Then its file is not known either.
    pub found: Option<Found>,
}

/// Fetches the source if it isn't there, runs the crate's own tests, and lists them.
pub fn list(upstream: &Upstream, work: &Path) -> Result<Vec<Entry>, String> {
    let source = fetch(upstream, work)?;
    let package = source.join(&upstream.path);
    let target = work.join("upstream-target");
    let cargo = |last: &[&str], name: &str| {
        let log = work.join(name);
        // Both streams in one file: cargo says on one of them which target the names on the other belong to.
        let file = File::create(&log).map_err(|error| format!("{}: {error}", log.display()))?;
        let status = Command::new("cargo")
            .current_dir(&package)
            .env("CARGO_TARGET_DIR", &target)
            .arg("test")
            .args(&upstream.test)
            .args(last)
            .stdin(Stdio::null())
            .stderr(file.try_clone().map_err(|error| error.to_string())?)
            .stdout(file)
            .status()
            .map_err(|error| format!("cargo: {error}"))?;
        if !status.success() {
            return Err(format!("the crate's own tests don't pass here, see {}", log.display()));
        }
        std::fs::read_to_string(&log).map_err(|error| format!("{}: {error}", log.display()))
    };
    cargo(&[], "upstream-run.txt")?;
    entries(&cargo(&["--", "--list"], "upstream-list.txt")?, &package)
}

/// The source at the commit of `port.toml`.
fn fetch(upstream: &Upstream, work: &Path) -> Result<PathBuf, String> {
    let dir = work.join(format!("upstream-{}", upstream.commit));
    if !dir.join(".git/fetched").is_file() {
        std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        for args in [
            &["init", "-q"][..],
            &["fetch", "-q", "--depth", "1", &upstream.repository, &upstream.commit],
            &["checkout", "-q", "FETCH_HEAD"],
        ] {
            let status = Command::new("git").arg("-C").arg(&dir).args(args).stdin(Stdio::null()).status();
            if !status.map_err(|error| format!("git: {error}"))?.success() {
                return Err(format!("git {} failed in {}", args.join(" "), dir.display()));
            }
        }
        std::fs::write(dir.join(".git/fetched"), "").map_err(|error| error.to_string())?;
    }
    Ok(dir)
}

/// The tests in what `cargo test -- --list` writes. `package` is the directory of the crate.
fn entries(said: &str, package: &Path) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = Vec::new();
    // The target that the names belong to, and what stands before a name of an integration test.
    let mut target: Option<(Target, String)> = None;
    for line in said.lines() {
        if let Some(run) = line.trim_start().strip_prefix("Running ") {
            let file = run.trim_start_matches("unittests ").split(" (").next().unwrap();
            let before = if run.starts_with("unittests ") { String::new() } else { format!("{file} - ") };
            target = Some((Target::read(&package.join(file))?, before));
        } else if line.trim_start().starts_with("Doc-tests ") {
            target = None;
        } else if let Some(name) = line.strip_suffix(": test") {
            entries.push(match &target {
                Some((target, before)) => {
                    Entry { name: format!("{before}{name}"), found: target.find(name, package) }
                }
                None => Entry { name: name.to_string(), found: documented(name, package) },
            });
        }
    }
    if entries.is_empty() {
        return Err("cargo lists no tests".to_string());
    }
    let mut api = public(&blood::files(&package.join("src"), "rs")?)?;
    api.retain(|name| !COMMON.contains(&name.as_str()));
    for found in entries.iter_mut().filter_map(|e| e.found.as_mut()) {
        found.calls.retain(|name| api.contains(name));
    }
    Ok(entries)
}

/// `src/map.rs - map::IndexMap (line 86)`, with ` - compile` and the like behind it for one that doesn't run.
///
/// The line is that of the block, except in a `/*!` comment, where rustdoc says the one before, and in a file that the source
/// takes in, as `#![doc = include_str!("../README.md")]`, whose lines rustdoc counts on from there.
fn documented(name: &str, package: &Path) -> Option<Found> {
    let file = name.split(" - ").next()?;
    let line: usize = name.rsplit_once("(line ")?.1.split(')').next()?.parse().ok()?;
    // In a workspace with several packages rustdoc says the path from there.
    let path = package
        .ancestors()
        .map(|dir| dir.join(file))
        .find(|path| path.starts_with(package) && path.exists())?;
    let source = std::fs::read_to_string(&path).ok()?;
    let here = relative(&path, package);
    let comment = || source.trim_start().starts_with("/*!").then(|| doc_test(&source, &here, line + 1))?;
    let taken_in = || {
        source.lines().enumerate().take(line).find_map(|(above, text)| {
            let taken = text.split('"').find(|part| part.ends_with(".md"))?;
            let taken = path.parent()?.join(taken).canonicalize().ok()?;
            let base = package.canonicalize().ok()?;
            doc_test(&std::fs::read_to_string(&taken).ok()?, &relative(&taken, &base), line - above)
        })
    };
    doc_test(&source, &here, line).or_else(comment).or_else(taken_in)
}

pub fn write(crate_name: &str, upstream: &Upstream, entries: &[Entry]) -> String {
    let mut text = format!(
        "# The tests of {} {}. Made by `just port-list {crate_name}`, never by hand.\n# commit {}\n# For each: how many assertions, whether one of them is that it panics, where it is, what it calls of the crate, its name.\n",
        upstream.name, upstream.version, upstream.commit
    );
    for entry in entries {
        match &entry.found {
            Some(f) => writeln!(
                text,
                "{}\t{}\t{}:{}\t{}\t{}",
                f.assertions,
                if f.panics { "panics" } else { "-" },
                f.file,
                f.line,
                f.calls.iter().map(String::as_str).collect::<Vec<_>>().join(","),
                entry.name
            ),
            None => writeln!(text, "?\t-\t?\t\t{}", entry.name),
        }
        .unwrap();
    }
    text
}

/// The commit, and the tests.
pub fn read(text: &str) -> Result<(String, Vec<Entry>), String> {
    let commit = text.lines().find_map(|l| l.strip_prefix("# commit ")).ok_or("no line `# commit`")?;
    let mut entries = Vec::new();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.starts_with('#')) {
        let bad = || format!("line {}: not `assertions, panics, place, calls, name`", i + 1);
        let [count, panics, place, calls, name] = line.splitn(5, '\t').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        let found = match place.rsplit_once(':') {
            Some((file, line)) => Some(Found {
                file: file.to_string(),
                line: line.parse().map_err(|_| bad())?,
                assertions: count.parse().map_err(|_| bad())?,
                panics: panics == "panics",
                calls: calls.split(',').filter(|c| !c.is_empty()).map(str::to_string).collect(),
            }),
            None => None,
        };
        entries.push(Entry { name: name.to_string(), found });
    }
    Ok((commit.to_string(), entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    #[test]
    fn what_cargo_lists_becomes_entries_and_comes_back() {
        let dir = directory(
            "upstream",
            &[
                (
                    "src/lib.rs",
                    "//! ```\n//! assert!(true);\n//! ```\npub fn f() {} fn g() {} mod tests { #[test] fn t() { assert!(f()); g(); } }",
                ),
                ("tests/x.rs", "#[test] #[should_panic] fn t() {}"),
            ],
        );
        let said = "   Compiling a\n     Running unittests src/lib.rs (/t/a)\ntests::t: test\nmade::u: test\n\n2 tests, 0 benchmarks\n     Running tests/x.rs (/t/x)\nt: test\n   Doc-tests a\nsrc/lib.rs - (line 1): test\nsrc/lib.rs - f (line 9) - compile: test\n";
        let found = entries(said, &dir).unwrap();
        let upstream = Upstream {
            name: "a".into(),
            version: "1.0.0".into(),
            commit: "c0".into(),
            ..Upstream::default()
        };
        let text = write("a", &upstream, &found);
        assert_eq!(
            text.lines().skip(3).collect::<Vec<_>>(),
            [
                "1\t-\tsrc/lib.rs:4\tf\ttests::t",
                "?\t-\t?\t\tmade::u",
                "1\tpanics\ttests/x.rs:1\t\ttests/x.rs - t",
                "1\t-\tsrc/lib.rs:1\t\tsrc/lib.rs - (line 1)",
                "?\t-\t?\t\tsrc/lib.rs - f (line 9) - compile",
            ]
        );
        assert_eq!(read(&text).unwrap(), ("c0".to_string(), found));
    }

    #[test]
    fn doc_tests_are_found_in_a_block_comment_and_in_a_file_that_is_taken_in() {
        let dir = directory(
            "documented",
            &[
                (
                    "src/lib.rs",
                    "/*!\nText\n\n```\nassert!(a);\n```\n*/\n\n#![doc = include_str!(\"../README.md\")]\n",
                ),
                ("README.md", "# A\n\n```rust\nassert!(a);\nassert!(b);\n```\n"),
            ],
        );
        let place = |line| {
            let found = documented(&format!("src/lib.rs - (line {line})"), &dir)?;
            Some((found.file, found.line, found.assertions))
        };
        assert_eq!(place(3), Some(("src/lib.rs".to_string(), 4, 1)));
        assert_eq!(place(11), Some(("README.md".to_string(), 3, 2)));
        assert_eq!(place(12), None);
    }

    #[test]
    fn a_doc_test_of_a_package_in_a_workspace_is_found() {
        let dir = directory(
            "workspace",
            &[("one/src/lib.rs", "//! ```\n//! assert!(true);\n//! ```\n"), ("src/lib.rs", "")],
        );
        let found = documented("one/src/lib.rs - (line 1)", &dir.join("one")).unwrap();
        assert_eq!((found.file.as_str(), found.line, found.assertions), ("src/lib.rs", 1, 1));
        assert_eq!(documented("src/lib.rs - (line 2)", &dir.join("one")), None);
    }

    #[test]
    fn a_line_changed_by_hand_is_refused() {
        assert_eq!(
            read("# commit a\n3 src/a.rs:4 b").unwrap_err(),
            "line 2: not `assertions, panics, place, calls, name`"
        );
        assert!(read("3\t-\tsrc/a.rs:4\tb,c").is_err());
    }
}
