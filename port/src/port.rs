//! A crate's directory: what is in its files, and what is wrong with them.

use crate::blood::{self, Test};
use crate::toml::{self, Table};
use crate::upstream::{self, Entry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Upstream {
    pub name: String,
    pub version: String,
    pub repository: String,
    pub commit: String,
    /// The directory of the crate in the repository.
    pub path: String,
    /// What `cargo test` is called with.
    pub test: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Gap,
    Internal,
    RustOnly,
    Target,
}

#[derive(Debug, Clone)]
pub struct Exclusion {
    pub kind: Kind,
    pub tests: Vec<String>,
    /// The name of a gap, for `Kind::Gap`.
    pub gap: String,
    /// Parts of what Blood says about the tests in `pending/`.
    pub stops: Vec<String>,
    /// Why there is no translation.
    pub untranslated: Option<String>,
}

pub struct Port {
    pub name: String,
    pub dir: PathBuf,
    pub upstream: Upstream,
    pub entries: Vec<Entry>,
    pub exclusions: Vec<Exclusion>,
    pub passing: Vec<Test>,
    pub pending: Vec<Test>,
    /// The functions of the bridge that are written by hand, each with the gap that made it necessary.
    pub by_hand: Vec<(String, String)>,
    pub errors: Vec<String>,
}

/// What the bridge can't do: a name, and what is said about it.
pub type Gaps = BTreeMap<String, Table>;

pub fn gaps(root: &Path) -> Result<Gaps, String> {
    let tables = read_toml(&root.join("gaps.toml"))?;
    let mut gaps = Gaps::new();
    for table in tables.into_iter().skip(1) {
        for key in ["what", "needs"] {
            if table.text(key).is_none_or(str::is_empty) {
                return Err(format!("gaps.toml:{}: `{}` has no `{key}`", table.line, table.name));
            }
        }
        if table.text("given_up").is_some() != table.text("again").is_some() {
            return Err(format!(
                "gaps.toml:{}: `{}` needs both `given_up` (why) and `again` (when to look again)",
                table.line, table.name
            ));
        }
        let (name, line) = (table.name.clone(), table.line);
        if gaps.insert(name.clone(), table).is_some() {
            return Err(format!("gaps.toml:{line}: `{name}` is there twice"));
        }
    }
    Ok(gaps)
}

fn read_toml(path: &Path) -> Result<Vec<Table>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    toml::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn upstream(dir: &Path) -> Result<Upstream, String> {
    let path = dir.join("port.toml");
    let tables = read_toml(&path)?;
    let table =
        tables.iter().find(|t| t.name == "upstream").ok_or(format!("{}: no `[upstream]`", path.display()))?;
    let get = |key: &str| {
        table.text(key).map(str::to_string).ok_or(format!("{}: no `{key}` in `[upstream]`", path.display()))
    };
    get("licence")?;
    Ok(Upstream {
        name: get("name")?,
        version: get("version")?,
        repository: get("repository")?,
        commit: get("commit")?,
        path: get("path").unwrap_or_default(),
        test: table.list("test").to_vec(),
    })
}

/// The directories below `root` that hold a port.
pub fn all(root: &Path) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))?;
    let mut names: Vec<_> = entries
        .flatten()
        .filter(|e| e.path().join("port.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

/// The lines `By hand: <gap>.` in the bridges of crates whose own tests are not ported: the file of each, and the gap. One
/// with `//!` is for all that is in its file, and what stands in brackets behind the name says more.
pub fn others_by_hand(root: &Path, gaps: &Gaps) -> Result<Vec<(String, String)>, String> {
    let entries = std::fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))?;
    let dirs = entries.flatten().map(|e| e.path());
    let dirs = dirs.filter(|d| d.join("bridge/src").is_dir() && !d.join("port.toml").is_file());
    let mut found = Vec::new();
    for dir in dirs {
        for file in blood::files(&dir.join("bridge/src"), "rs")? {
            let path = file.display().to_string();
            let source = std::fs::read_to_string(&file).map_err(|error| format!("{path}: {error}"))?;
            for line in source.lines().map(str::trim) {
                let is_doc = line.starts_with("///") || line.starts_with("//!");
                let Some((_, said)) = line.split_once("By hand: ").filter(|_| is_doc) else { continue };
                let gap = said.split(['.', '(']).next().unwrap_or("").trim_end();
                // A reason in words, where nothing is missing that could be built.
                if gap.contains(' ') {
                    continue;
                }
                if !gaps.contains_key(gap) {
                    return Err(format!("{path}: it names the gap `{gap}`, which gaps.toml does not have"));
                }
                found.push((path.clone(), gap.to_string()));
            }
        }
    }
    Ok(found)
}

impl Port {
    /// Reads and checks the port of `name`. An error means that a file cannot be read at all.
    pub fn read(root: &Path, name: &str, gaps: &Gaps) -> Result<Port, String> {
        let dir = root.join(name);
        let upstream = upstream(&dir)?;
        let listed = dir.join("upstream.tests");
        let text = std::fs::read_to_string(&listed)
            .map_err(|error| format!("{}: {error}: run `just port-list {name}`", listed.display()))?;
        let (commit, entries) =
            upstream::read(&text).map_err(|error| format!("{}: {error}", listed.display()))?;
        let mut port = Port {
            name: name.to_string(),
            upstream,
            entries,
            exclusions: Vec::new(),
            passing: blood::tests(&dir.join("src"))?,
            pending: blood::tests(&dir.join("pending"))?,
            by_hand: by_hand(&dir.join("bridge/src"))?,
            errors: Vec::new(),
            dir,
        };
        if commit != port.upstream.commit {
            port.errors.push(format!("upstream.tests is of the commit {commit}, and port.toml names another: run `just port-list {name}`"));
        }
        let path = port.dir.join("exclusions.toml");
        for table in if path.is_file() { read_toml(&path)? } else { Vec::new() } {
            if table.name.is_empty() && table.values.is_empty() {
                continue;
            }
            match exclusion(&table) {
                Ok(exclusion) => port.exclusions.push(exclusion),
                Err(error) => port.errors.push(format!("exclusions.toml:{}: {error}", table.line)),
            }
        }
        port.check(gaps);
        Ok(port)
    }

    pub fn count(&self, kind: Kind) -> usize {
        self.exclusions.iter().filter(|e| e.kind == kind).map(|e| e.tests.len()).sum()
    }

    fn check(&mut self, gaps: &Gaps) {
        let mut errors = Vec::new();
        let known: BTreeMap<_, _> = self.entries.iter().map(|e| (e.name.as_str(), e)).collect();
        if known.len() != self.entries.len() {
            errors.push("upstream.tests names a test twice".to_string());
        }
        let mut excluded = BTreeMap::new();
        for exclusion in &self.exclusions {
            if exclusion.kind == Kind::Gap && !gaps.contains_key(&exclusion.gap) {
                errors.push(format!("exclusions.toml: gaps.toml has no `{}`", exclusion.gap));
            }
            for name in &exclusion.tests {
                if !known.contains_key(name.as_str()) {
                    errors.push(format!("exclusions.toml: Rust has no test `{name}`"));
                }
                if excluded.insert(name.as_str(), exclusion).is_some() {
                    errors.push(format!("exclusions.toml: `{name}` is there twice"));
                }
            }
        }
        let mut seen = BTreeSet::new();
        for (test, pending) in
            self.passing.iter().map(|t| (t, false)).chain(self.pending.iter().map(|t| (t, true)))
        {
            let place = format!(
                "{}:{}",
                test.file.strip_prefix(&self.dir).unwrap_or(&test.file).display(),
                test.line
            );
            let Some(entry) = known.get(test.name.as_str()) else {
                errors.push(format!("{place}: Rust has no test `{}`", test.name));
                continue;
            };
            if !seen.insert(test.name.as_str()) {
                errors.push(format!("{place}: a second test `{}`", test.name));
            }
            if test.skipped {
                errors.push(format!(
                    "{place}: `{}` is marked not to run: a test that can't pass belongs in `pending/`",
                    test.name
                ));
            }
            match (excluded.get(test.name.as_str()), pending) {
                (Some(_), false) => {
                    errors.push(format!("{place}: `{}` is in exclusions.toml, and also in `src/`", test.name))
                }
                (None, true) => errors.push(format!(
                    "{place}: `{}` is pending, and exclusions.toml has no gap for it",
                    test.name
                )),
                (Some(e), true) if e.kind != Kind::Gap || e.untranslated.is_some() => {
                    errors.push(format!(
                        "{place}: `{}` is translated, and exclusions.toml says that it can't be",
                        test.name
                    ));
                }
                _ => {}
            }
            errors.extend(compare(
                entry,
                test,
                &place,
                &self.dir.join(if pending { "pending" } else { "src" }),
            ));
        }
        for entry in &self.entries {
            let translated = seen.contains(entry.name.as_str());
            match excluded.get(entry.name.as_str()) {
                None if !translated => errors.push(format!("no test for `{}`{}", entry.name, at(entry))),
                Some(e) if e.kind == Kind::Gap && e.untranslated.is_none() && !translated => {
                    errors.push(format!(
                        "`{}` has a gap, and no translation in `pending/`{}",
                        entry.name,
                        at(entry)
                    ));
                }
                _ => {}
            }
        }
        for (function, gap) in &self.by_hand {
            if gap.is_empty() {
                errors.push(format!(
                    "bridge: `{function}` is written by hand, and no line `By hand: <gap>.` above it says why"
                ));
            } else if !gaps.contains_key(gap) {
                errors.push(format!(
                    "bridge: `{function}` names the gap `{gap}`, which gaps.toml does not have"
                ));
            }
        }
        let has_licence = std::fs::read_dir(&self.dir).is_ok_and(|mut entries| {
            entries.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("LICENSE")))
        });
        if !has_licence {
            errors.push(
                "no licence of the upstream crate (`LICENSE*`): a translated test is a derived work"
                    .to_string(),
            );
        }
        self.errors.extend(errors);
    }
}

fn at(entry: &Entry) -> String {
    entry.found.as_ref().map_or(String::new(), |f| format!(" ({}:{})", f.file, f.line))
}

fn compare(entry: &Entry, test: &Test, place: &str, dir: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    if test.differs.as_ref().is_some_and(String::is_empty) {
        errors.push(format!("{place}: `// Differs:` says nothing"));
    }
    let Some(found) = &entry.found else {
        if test.differs.is_none() {
            errors.push(format!("{place}: the assertions of `{}` in Rust could not be counted: say above it in `// Differs: ..` how they were compared", entry.name));
        }
        return errors;
    };
    if found.assertions != test.assertions && test.differs.is_none() {
        errors.push(format!(
            "{place}: `{}` has {} assertions, and in Rust {}{}: say why above it in `// Differs: ..`",
            entry.name,
            test.assertions,
            found.assertions,
            at(entry)
        ));
    }
    let note = test.differs.as_deref().unwrap_or("");
    for name in found.calls.iter().filter(|name| !is_called(name, &test.calls)) {
        if !note.split(|c: char| c != '_' && !c.is_alphanumeric()).any(|word| word == name) {
            errors.push(format!(
                "{place}: `{}` calls `{name}` in Rust{}, and not here: say why above it in `// Differs: ..`",
                entry.name,
                at(entry)
            ));
        }
    }
    let expected = blood::place(&found.file);
    if test.file.strip_prefix(dir).is_ok_and(|f| f != Path::new(&expected)) {
        errors.push(format!("{place}: `{}` belongs in `{expected}`, after its file in Rust", entry.name));
    }
    errors
}

/// Whether one of the `calls` has the name, or has it in a longer one, as a function of the bridge does: `set_drain`,
/// `get_disjoint_mut_2`.
fn is_called(name: &str, calls: &BTreeSet<String>) -> bool {
    let in_name = |call: &String| {
        let mut starts = call.match_indices(name).map(|(at, _)| at);
        starts.any(|at| {
            let (before, after) = (&call[..at], &call[at + name.len()..]);
            (before.is_empty() || before.ends_with('_')) && (after.is_empty() || after.starts_with('_'))
        })
    };
    calls.iter().any(in_name)
}

fn exclusion(table: &Table) -> Result<Exclusion, String> {
    let kind = match table.name.as_str() {
        "gap" => Kind::Gap,
        "internal" => Kind::Internal,
        "rust-only" => Kind::RustOnly,
        "target" => Kind::Target,
        name => return Err(format!("`{name}` is none of `gap`, `internal`, `rust-only`, `target`")),
    };
    let tests = table.list("tests").to_vec();
    if tests.is_empty() {
        return Err("no `tests`".to_string());
    }
    let mut exclusion = Exclusion {
        kind,
        tests,
        gap: String::new(),
        stops: table.list("stops").to_vec(),
        untranslated: None,
    };
    if kind == Kind::Gap {
        exclusion.gap = table.text("gap").ok_or("no `gap`")?.to_string();
        exclusion.untranslated = table.text("untranslated").map(str::to_string);
        if exclusion.stops.is_empty() == exclusion.untranslated.is_none() {
            return Err("a gap needs either `stops`, with what Blood says about the tests in `pending/`, or `untranslated`, with why there are none".to_string());
        }
    } else if table.text("why").is_none_or(str::is_empty) {
        return Err("no `why`".to_string());
    }
    let keys: &[&str] =
        if kind == Kind::Gap { &["gap", "tests", "stops", "untranslated"] } else { &["tests", "why"] };
    if let Some(key) = table.values.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(format!("`{key}` means nothing here"));
    }
    Ok(exclusion)
}

/// What is marked `blood::visible` in the Rust files of a bridge, with the gap in its documentation, or without.
fn by_hand(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let mut found = Vec::new();
    for file in blood::files(dir, "rs")? {
        let source =
            std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let lines: Vec<_> = source.lines().map(str::trim).collect();
        for (i, _) in
            lines.iter().enumerate().filter(|(_, l)| l.starts_with("#[") && l.contains("blood::visible"))
        {
            let above = lines[..i].iter().rev().take_while(|l| l.starts_with("///") || l.starts_with("#["));
            let gap = above
                .filter_map(|l| l.strip_prefix("/// By hand: "))
                .next()
                .unwrap_or("")
                .trim_end_matches('.')
                .to_string();
            let item = lines[i + 1..]
                .iter()
                .find(|l| !l.starts_with('#') && !l.starts_with("//"))
                .copied()
                .unwrap_or("");
            // A file of the crate's tests is no function of the crate, so no gap is the reason for it.
            if item.starts_with("pub const ") && item.contains("= include_str!(") {
                continue;
            }
            let words = item.split(|c: char| c != '_' && !c.is_alphanumeric());
            let name = words
                .skip_while(|w| !["fn", "struct", "enum", "type", "trait"].contains(w))
                .nth(1)
                .unwrap_or(item);
            found.push((name.to_string(), gap));
        }
        found.extend(methods_by_hand(&lines));
    }
    Ok(found)
}

/// The methods with a line `By hand: <gap>.` of the bridge's own traits, which `traits = [..]` gives to many types at once.
fn methods_by_hand(lines: &[&str]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(gap) = line.strip_prefix("/// By hand: ") else { continue };
        let item = lines[i + 1..].iter().find(|l| !l.starts_with("///"));
        if let Some(name) = item.and_then(|l| l.strip_prefix("fn ")) {
            let name: String = name.chars().take_while(|c| *c == '_' || c.is_alphanumeric()).collect();
            found.push((name, gap.trim_end_matches('.').to_string()));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    const PORT: &str = "[upstream]\nname = \"a\"\nversion = \"1.0.0\"\nrepository = \"r\"\ncommit = \"c0\"\nlicence = \"MIT\"\n";
    const TESTS: &str = "# commit c0\n2\t-\tsrc/m.rs:3\tsort\tm::one\n1\tpanics\tsrc/m.rs:9\t\tm::two\n1\t-\tsrc/m.rs:12\t\tm::three\n?\t-\t?\t\tm::four\n";
    const ONE: &str = "test \"m::one\" { assert a.map_sort(); assert b }\n";
    const TWO: &str = "test \"m::two\" { assert panics() }\n";
    const EXCLUDED: &str = "[[gap]]\ngap = \"g\"\nstops = [\"no method\"]\ntests = [\"m::three\"]\n[[internal]]\nwhy = \"calls the private `x`\"\ntests = [\"m::four\"]\n";
    const THREE: &str = "test \"m::three\" { assert c }\n";
    const GAPS: &str = "[g]\nwhat = \"w\"\nneeds = \"n\"\n";
    const BRIDGE: &str =
        "/// Text.\n///\n/// By hand: g.\n#[cfg_attr(blood, blood::visible)]\npub fn f() {}\n";

    /// What is wrong with a port that is right, but for `changes`: a file with another text, or `-` for no such file.
    fn errors(name: &str, changes: &[(&str, &str)]) -> Vec<String> {
        let right = [
            ("a/port.toml", PORT),
            ("a/LICENSE-MIT", "MIT"),
            ("a/upstream.tests", TESTS),
            ("a/exclusions.toml", EXCLUDED),
            ("a/bridge/src/lib.rs", BRIDGE),
            ("a/pending/m_tests.blood", THREE),
            ("a/src/m_tests.blood", &format!("{ONE}{TWO}")),
            ("gaps.toml", GAPS),
        ];
        let mut files: Vec<(&str, &str)> =
            right.iter().filter(|(path, _)| !changes.iter().any(|(p, _)| p == path)).copied().collect();
        files.extend(changes.iter().filter(|(_, text)| *text != "-"));
        let root = directory(name, &files);
        match gaps(&root).and_then(|gaps| Port::read(&root, "a", &gaps)) {
            Ok(port) => port.errors,
            Err(error) => vec![error.replace(&format!("{}/", root.display()), "")],
        }
    }

    #[test]
    fn nothing_is_wrong() {
        assert_eq!(errors("right", &[]), [""; 0]);
    }

    /// Each way a port can be wrong, and what the tool says.
    #[test]
    fn every_mistake_is_found() {
        let doubled = format!("{ONE}{ONE}{TWO}");
        let foreign = format!("{ONE}{TWO}test \"m::five\" {{ }}\n");
        let fewer = format!("test \"m::one\" {{ assert a.sort() }}\n{TWO}");
        let other_call = ONE.replace("map_sort", "unsorted") + TWO;
        let skipped = format!("{ONE}@skip(\"later\")\n{TWO}");
        let in_both = format!("{ONE}{TWO}{THREE}");
        let empty_note = format!("// Differs:\n{ONE}{TWO}");
        let excluded_twice = format!("{EXCLUDED}[[rust-only]]\nwhy = \"w\"\ntests = [\"m::four\"]\n");
        let excluded_foreign = format!("{EXCLUDED}[[rust-only]]\nwhy = \"w\"\ntests = [\"m::six\"]\n");
        let other_kind = format!("{EXCLUDED}[[later]]\ntests = [\"m::four\"]\n");
        let no_reason = EXCLUDED.replace("why = \"calls the private `x`\"\n", "");
        let no_stops = EXCLUDED.replace("stops = [\"no method\"]\n", "");
        let untranslated = EXCLUDED.replace("stops = [\"no method\"]", "untranslated = \"why\"");
        let unknown_gap = EXCLUDED.replace("\"g\"", "\"h\"");
        let unknown_key = EXCLUDED.replace("why =", "note = \"n\"\nwhy =");
        let three_only = EXCLUDED.split("[[internal]]").next().unwrap().to_string();
        let four = format!("{THREE}test \"m::four\" {{ }}\n");
        let four_gap = EXCLUDED
            .replace("\"m::three\"", "\"m::three\", \"m::four\"")
            .split("[[internal]]")
            .next()
            .unwrap()
            .to_string();
        let cases: &[(&[(&str, &str)], &str)] = &[
            (&[("a/src/m_tests.blood", ONE)], "no test for `m::two` (src/m.rs:9)"),
            (&[("a/src/m_tests.blood", &doubled)], "src/m_tests.blood:2: a second test `m::one`"),
            (&[("a/src/m_tests.blood", &foreign)], "src/m_tests.blood:3: Rust has no test `m::five`"),
            (
                &[("a/src/m_tests.blood", &fewer)],
                "src/m_tests.blood:1: `m::one` has 1 assertions, and in Rust 2 (src/m.rs:3): say why above it in `// Differs: ..`",
            ),
            (
                &[("a/src/m_tests.blood", &other_call)],
                "src/m_tests.blood:1: `m::one` calls `sort` in Rust (src/m.rs:3), and not here: say why above it in `// Differs: ..`",
            ),
            (
                &[("a/src/m_tests.blood", &skipped)],
                "src/m_tests.blood:3: `m::two` is marked not to run: a test that can't pass belongs in `pending/`",
            ),
            (&[("a/src/m_tests.blood", &empty_note)], "src/m_tests.blood:2: `// Differs:` says nothing"),
            (
                &[("a/src/m_tests.blood", "-"), ("a/src/n_tests.blood", &format!("{ONE}{TWO}"))],
                "src/n_tests.blood:1: `m::one` belongs in `m_tests.blood`, after its file in Rust",
            ),
            (
                &[("a/src/m_tests.blood", &in_both)],
                "src/m_tests.blood:3: `m::three` is in exclusions.toml, and also in `src/`",
            ),
            (
                &[("a/pending/m_tests.blood", "-")],
                "`m::three` has a gap, and no translation in `pending/` (src/m.rs:12)",
            ),
            (
                &[("a/exclusions.toml", "-")],
                "pending/m_tests.blood:1: `m::three` is pending, and exclusions.toml has no gap for it",
            ),
            (&[("a/exclusions.toml", &three_only)], "no test for `m::four`"),
            (&[("a/exclusions.toml", &excluded_twice)], "exclusions.toml: `m::four` is there twice"),
            (&[("a/exclusions.toml", &excluded_foreign)], "exclusions.toml: Rust has no test `m::six`"),
            (
                &[("a/exclusions.toml", &other_kind)],
                "exclusions.toml:8: `later` is none of `gap`, `internal`, `rust-only`, `target`",
            ),
            (&[("a/exclusions.toml", &no_reason)], "exclusions.toml:5: no `why`"),
            (
                &[("a/exclusions.toml", &no_stops)],
                "exclusions.toml:1: a gap needs either `stops`, with what Blood says about the tests in `pending/`, or `untranslated`, with why there are none",
            ),
            (
                &[("a/exclusions.toml", &untranslated)],
                "pending/m_tests.blood:1: `m::three` is translated, and exclusions.toml says that it can't be",
            ),
            (&[("a/exclusions.toml", &unknown_gap)], "exclusions.toml: gaps.toml has no `h`"),
            (&[("a/exclusions.toml", &unknown_key)], "exclusions.toml:5: `note` means nothing here"),
            (
                &[("a/exclusions.toml", &four_gap), ("a/pending/m_tests.blood", &four)],
                "pending/m_tests.blood:2: the assertions of `m::four` in Rust could not be counted: say above it in `// Differs: ..` how they were compared",
            ),
            (
                &[("a/upstream.tests", &TESTS.replace("c0", "c1"))],
                "upstream.tests is of the commit c1, and port.toml names another: run `just port-list a`",
            ),
            (
                &[("a/upstream.tests", "-")],
                "a/upstream.tests: No such file or directory (os error 2): run `just port-list a`",
            ),
            (
                &[("a/LICENSE-MIT", "-")],
                "no licence of the upstream crate (`LICENSE*`): a translated test is a derived work",
            ),
            (
                &[("a/bridge/src/lib.rs", "#[cfg_attr(blood, blood::visible)]\npub fn f() {}\n")],
                "bridge: `f` is written by hand, and no line `By hand: <gap>.` above it says why",
            ),
            (
                &[("a/bridge/src/lib.rs", &BRIDGE.replace(" g.", " h."))],
                "bridge: `f` names the gap `h`, which gaps.toml does not have",
            ),
            (
                &[("a/port.toml", &PORT.replace("licence = \"MIT\"\n", ""))],
                "a/port.toml: no `licence` in `[upstream]`",
            ),
            (&[("gaps.toml", "[g]\nwhat = \"w\"\n")], "gaps.toml:1: `g` has no `needs`"),
            (
                &[("gaps.toml", &format!("{GAPS}given_up = \"w\"\n"))],
                "gaps.toml:1: `g` needs both `given_up` (why) and `again` (when to look again)",
            ),
            (&[("gaps.toml", &format!("{GAPS}{GAPS}"))], "gaps.toml:4: `g` is there twice"),
        ];
        for (i, (changes, said)) in cases.iter().enumerate() {
            let found = errors(&format!("wrong{i}"), changes);
            assert!(found.iter().any(|e| e == said), "case {i}: {said}\n{found:#?}");
        }
    }

    #[test]
    fn bridges_of_crates_without_a_port() {
        let all = [
            ("gaps.toml", GAPS),
            ("a/port.toml", PORT),
            ("a/bridge/src/lib.rs", BRIDGE),
            ("b/bridge/src/lib.rs", BRIDGE),
            (
                "b/bridge/src/data.rs",
                "//! By hand: g.\n/// `A::new`. By hand: g (`B`).\n/// By hand: it is a choice.\n",
            ),
        ];
        let root = directory("others", &all);
        let gaps = super::gaps(&root).unwrap();
        let found = others_by_hand(&root, &gaps).unwrap();
        assert!(
            found.len() == 3 && found.iter().all(|(file, gap)| file.contains("/b/") && gap == "g"),
            "{found:?}"
        );
        let error = others_by_hand(&root, &Gaps::new()).unwrap_err();
        assert!(error.contains("names the gap `g`, which gaps.toml does not have"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_explains_another_number() {
        let noted = format!("// Differs: one covers both.\ntest \"m::one\" {{ assert a.sort() }}\n{TWO}");
        assert_eq!(errors("noted", &[("a/src/m_tests.blood", &noted)]), [""; 0]);
        let noted = format!(
            "// Differs: std's list has a `sort` of its own.\n{}{TWO}",
            ONE.replace("map_sort", "order")
        );
        assert_eq!(errors("noted2", &[("a/src/m_tests.blood", &noted)]), [""; 0]);
    }

    #[test]
    fn a_text_of_the_tests_is_not_by_hand_and_another_constant_is() {
        let text = "#[cfg_attr(blood, blood::visible)]\npub const TEXT: &str = include_str!(\"a.txt\");\n";
        let other = "#[cfg_attr(blood, blood::visible)]\npub const MAX: usize = upstream::MAX;\n";
        assert_eq!(errors("text", &[("a/bridge/src/lib.rs", &format!("{BRIDGE}{text}"))]), [""; 0]);
        let errors = errors("other", &[("a/bridge/src/lib.rs", &format!("{BRIDGE}{other}"))]);
        assert!(
            matches!(&errors[..], [e] if e.contains("MAX") && e.contains("is written by hand")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_method_by_hand_of_a_trait_of_the_bridge_counts() {
        let source = "pub trait ByHand {\n/// Text.\n///\n/// By hand: g.\nfn drain_range(&mut self);\nfn other();\n}\n/// By hand: h.\n#[cfg_attr(blood, blood::visible)]\npub fn f() {}";
        let lines: Vec<_> = source.lines().collect();
        assert_eq!(methods_by_hand(&lines), [("drain_range".to_string(), "g".to_string())]);
    }
}
