//! The tests that a port has in Blood.

use crate::count::{Helper, assertions, body, calls};
use crate::lex::{Kind, Language, Token, closing, lex};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
    pub assertions: usize,
    pub calls: BTreeSet<String>,
    /// What a line `// Differs: ..` above the test says.
    pub differs: Option<String>,
    /// `@skip` and the like, which keep a test from running.
    pub skipped: bool,
}

/// Files with functions for all tests, which know nothing of the crate. What they assert is not counted.
pub fn is_support(file: &Path) -> bool {
    file.file_name().is_some_and(|name| name.to_string_lossy().starts_with("support"))
}

/// The tests in the files below `dir`, sorted by file. No directory means no tests.
pub fn tests(dir: &Path) -> Result<Vec<Test>, String> {
    let mut found = Vec::new();
    let mut files = files(dir, "blood")?;
    files.sort();
    for group in files.chunk_by(|a, b| a.parent() == b.parent()) {
        found.extend(directory(group)?);
    }
    Ok(found)
}

/// All files below `dir` with this extension.
pub fn files(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(dir) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries {
            let path = entry.map_err(|error| format!("{}: {error}", dir.display()))?.path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|e| e == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Copies files to their places in `package`, whose other Blood files below `src` go away. What is there already and equal
/// stays as it is, so that Blood need not look at it again.
pub fn mirror(package: &Path, files: &[(PathBuf, PathBuf)]) -> std::io::Result<()> {
    for old in self::files(&package.join("src"), "blood").into_iter().flatten() {
        if !files.iter().any(|(to, _)| package.join(to) == old) {
            std::fs::remove_file(old)?;
        }
    }
    files.iter().try_for_each(|(to, from)| put(&package.join(to), &std::fs::read(from)?))
}

/// Writes a file, unless it is as it should be.
pub fn put(path: &Path, text: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, text)
}

/// Files of one directory use each other's functions.
fn directory(files: &[PathBuf]) -> Result<Vec<Test>, String> {
    let sources = files
        .iter()
        .map(|f| std::fs::read_to_string(f).map_err(|error| format!("{}: {error}", f.display())))
        .collect::<Result<Vec<_>, _>>()?;
    let mut tokens: Vec<Token> = Vec::new();
    let mut starts = Vec::new();
    for source in &sources {
        starts.push(tokens.len());
        tokens.extend(lex(source, Language::Blood));
    }
    let ends = starts.iter().skip(1).copied().chain([tokens.len()]);
    let ranges: Vec<_> = starts.iter().copied().zip(ends).collect();
    let mut helpers = Vec::new();
    for (file, &(start, end)) in files.iter().zip(&ranges) {
        for at in start..end.saturating_sub(1) {
            if tokens[at].is("fn") && tokens[at + 1].kind == Kind::Word {
                // A name from a support file hides what `is_assertion` would see in it, and counts nothing.
                let body = if is_support(file) { 0..0 } else { body(&tokens, at + 2).unwrap_or(0..0) };
                helpers.push(Helper { name: tokens[at + 1].text, body });
            }
        }
    }
    let mut found = Vec::new();
    for ((file, source), &(start, end)) in files.iter().zip(&sources).zip(&ranges) {
        let lines: Vec<_> = source.lines().collect();
        for at in start..end.saturating_sub(1) {
            if !(tokens[at].is("test") && tokens[at + 1].kind == Kind::Text) {
                continue;
            }
            let open =
                if tokens.get(at + 2).is_some_and(|t| t.is("(")) { closing(&tokens, at + 2) } else { at + 2 };
            let Some(body) = body(&tokens, open) else { continue };
            let line = tokens[at].line;
            let above: Vec<_> = lines[..line - 1]
                .iter()
                .rev()
                .map(|l| l.trim())
                .take_while(|l| l.starts_with("//") || l.starts_with('@'))
                .collect();
            // The words of a note may go on in the next lines.
            let note = above.iter().rev().skip_while(|l| !l.starts_with("// Differs:"));
            let note: Vec<_> = note.filter_map(|l| l.strip_prefix("//")).map(|l| l.trim()).collect();
            let note = note.join(" ");
            found.push(Test {
                name: unquoted(tokens[at + 1].text),
                file: file.clone(),
                line,
                assertions: assertions(&tokens, body.clone(), &helpers),
                calls: calls(&tokens, body, &helpers),
                differs: note.strip_prefix("Differs:").map(|n| n.trim().to_string()),
                skipped: above
                    .iter()
                    .any(|l| l.starts_with("@skip") || l.starts_with("@target") || l.starts_with("@tag")),
            });
        }
    }
    Ok(found)
}

fn unquoted(text: &str) -> String {
    let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
    inner.replace("$$", "$").replace("\\\"", "\"").replace("\\\\", "\\")
}

/// The file that holds the translation of the tests in a file of Rust's.
pub fn place(rust: &str) -> String {
    let path = rust.strip_prefix("src/").unwrap_or(rust).trim_start_matches("../");
    let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
    let (dir, name) = stem.rsplit_once('/').map_or(("", stem), |(dir, name)| (dir, name));
    let name = if name == "tests" { name.to_string() } else { format!("{name}_tests") };
    if dir.is_empty() { format!("{name}.blood") } else { format!("{dir}/{name}.blood") }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// Writes files below a new directory of its own.
    pub fn directory(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("port-{name}-{now}"));
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::testing::directory;
    use super::*;

    #[test]
    fn a_file_is_named_like_the_one_in_rust() {
        for (rust, blood) in [
            ("src/map/tests.rs", "map/tests.blood"),
            ("src/map/slice.rs", "map/slice_tests.blood"),
            ("src/lib.rs", "lib_tests.blood"),
            ("tests/quick.rs", "tests/quick_tests.blood"),
            ("tests/tests.rs", "tests/tests.blood"),
            ("src/../README.md", "README_tests.blood"),
        ] {
            assert_eq!(place(rust), blood);
        }
    }

    #[test]
    fn a_mirror_has_the_files_it_is_given() {
        let dir =
            directory("mirror", &[("from/a.blood", "a"), ("to/src/old.blood", "x"), ("to/src/b.blood", "b")]);
        let (from, to) = (dir.join("from/a.blood"), dir.join("to"));
        mirror(&to, &[("src/m/a.blood".into(), from.clone()), ("src/b.blood".into(), from)]).unwrap();
        assert_eq!(files(&to, "blood").unwrap(), [to.join("src/b.blood"), to.join("src/m/a.blood")]);
        assert_eq!(std::fs::read_to_string(to.join("src/b.blood")).unwrap(), "a");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tests_with_their_assertions_and_notes() {
        let dir = directory(
            "blood",
            &[
                ("src/support_tests.blood", "pub fn trapped() { assert 1 == 1 }"),
                (
                    "src/map/shared_tests.blood",
                    "fn check(x: u64) needs { std.test.Asserts } fails { E } { assert x == 1; std.test.assert_eq(\"x\", x, 1) }",
                ),
                (
                    "src/map/tests.blood",
                    "test \"a::b\" {\n  check(1); check(2)\n  assert trapped() == \"assert\"\n}\n\n// Differs: two\n// checks in one.\ntest \"c $$\" (seed: u64) { let assert .Some(a) = f(); assert a && b; if b { assert false } }\n@skip(\"later\")\ntest \"d\" { }\n",
                ),
            ],
        );
        let found = tests(&dir.join("src")).unwrap();
        let brief: Vec<_> = found
            .iter()
            .map(|t| (t.name.as_str(), t.line, t.assertions, t.differs.as_deref(), t.skipped))
            .collect();
        assert_eq!(
            brief,
            [
                ("a::b", 1, 3, None, false),
                ("c $", 8, 1, Some("two checks in one."), false),
                ("d", 10, 0, None, true)
            ]
        );
    }
}
