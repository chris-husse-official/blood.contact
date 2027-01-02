//! `features.toml`: every feature of Rust, and whether Blood can use it. `features.ratchet` has what was reached, and nothing
//! in it may fall. `docs/add-crate.md` says what the words mean.

use crate::blood;
use crate::toml::{Table, parse};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FILE: &str = "features.toml";
const RATCHET: &str = "features.ratchet";
const MISSING: &str = "rust/missing";
/// Uses in Blood that the compiler has to refuse, each with `// refused: <code>` behind it.
const REFUSED: &str = "rust/refused/";

/// In their order: a feature may only go up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Nobody has tried it.
    Unknown,
    /// Blood itself has to change first.
    Never,
    /// Could be supported, and is not.
    No,
    /// Some of its parts are. Never written, always counted from the parts.
    Mark,
    Yes,
}

impl Status {
    fn read(text: &str) -> Option<Status> {
        Some(match text {
            "unknown" => Status::Unknown,
            "never" => Status::Never,
            "no" => Status::No,
            "yes" => Status::Yes,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Status::Unknown => "unknown",
            Status::Never => "never",
            Status::No => "no",
            Status::Mark => "mark",
            Status::Yes => "yes",
        }
    }
}

const KEYS: [&str; 12] =
    ["rust", "status", "out", "part_of", "why", "needs", "import", "test", "driver", "blood", "crates", "issue"];

struct Features {
    tables: Vec<Table>,
    /// Without those that are out of scope.
    status: BTreeMap<String, Status>,
}

/// Whether the file holds: its rules, its links, and that nothing fell. Writes what is new into the ratchet.
pub fn check(root: &Path) -> Result<String, Vec<String>> {
    let features = read(root)?;
    let mut errors = Vec::new();
    let mut linked = BTreeSet::new();
    let mut unproven = 0;
    let mut tests = BTreeMap::new();
    for t in &features.tables {
        let id = &t.name;
        let mut error = |text: String| errors.push(format!("{FILE}:{}: `{id}` {text}", t.line));
        for key in ["driver", "blood"] {
            if let Some(path) = t.text(key)
                && !root.join(path).is_file()
                // The fork of the compiler need not be there for this.
                && (!path.starts_with("blood-fork/") || root.join("blood-fork/compiler").is_dir())
            {
                error(format!("names `{path}` as its module, and there is none"));
            }
        }
        let status = features.status.get(id).copied();
        if t.text("import").is_some() && status != Some(Status::Yes) {
            error("says what an import has not, and only what is `yes` needs that".into());
        }
        match (status, t.text("test")) {
            (Some(Status::Yes), None) if t.text("status").is_some() => {
                error("is `yes` without a `test`. Without one it is `unknown`".into());
            }
            (Some(Status::Never | Status::No), None) if t.text("status").is_some() => unproven += 1,
            (_, Some(link)) => {
                if let Err(why) = exists(root, link, &mut tests) {
                    error(why);
                }
                if link.starts_with(REFUSED) && matches!(status, Some(Status::Yes | Status::Unknown)) {
                    error("has a refused use as its test, so it is `no` or `never`".into());
                }
                if let Some(file) = link.strip_prefix(&format!("{MISSING}/")) {
                    linked.insert(file.to_string());
                    if file != format!("{id}.rs") {
                        error(format!("has the example of another: it is `{MISSING}/{id}.rs`"));
                    }
                    if matches!(status, Some(Status::Yes | Status::Unknown)) {
                        error("is refused in its example, so it is `no` or `never`".into());
                    }
                }
            }
            _ => {}
        }
    }
    for entry in std::fs::read_dir(root.join(MISSING)).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !linked.contains(&file) {
            errors.push(format!("{MISSING}/{file}: no feature of {FILE} has it as its `test`"));
        }
    }
    let said = ratchet(root, &features, unproven, &mut errors);
    if errors.is_empty() { said.map_err(|error| vec![error]) } else { Err(errors) }
}

/// The features whose lines fit all words: `status=no`, `crate=tantivy`, or the start of an id.
pub fn find(root: &Path, words: &[&str]) -> Result<String, Vec<String>> {
    let features = read(root)?;
    let mut said = Vec::new();
    for t in &features.tables {
        let status = features.status.get(&t.name).map_or("out", |s| s.name());
        let fits = words.iter().all(|word| match word.split_once('=') {
            Some(("status", want)) => want == status,
            Some(("crate", want)) => t.list("crates").iter().any(|c| c == want),
            _ => t.name == *word || t.name.starts_with(&format!("{word}.")),
        });
        if fits {
            said.push(format!("{status:<8} {:<44} {}", t.name, t.text("rust").unwrap_or("")));
            if words == [t.name.as_str()] {
                for key in &KEYS[2..] {
                    let list = t.list(key).join(", ");
                    let text = t.text(key).unwrap_or(&list);
                    if !text.is_empty() {
                        said.push(format!("  {key}: {text}"));
                    }
                }
            }
        }
    }
    said.push(format!("{} features", said.iter().filter(|line| !line.starts_with("  ")).count()));
    Ok(said.join("\n"))
}

/// Every feature, and whether it works in an import: what needs a mark does not, as nobody writes one there.
pub fn works(root: &Path) -> Result<BTreeMap<String, bool>, Vec<String>> {
    let features = read(root)?;
    let works = |t: &Table| {
        features.status.get(&t.name) == Some(&Status::Yes) && t.text("needs").is_none() && t.text("import").is_none()
    };
    Ok(features.tables.iter().map(|t| (t.name.clone(), works(t))).collect())
}

fn read(root: &Path) -> Result<Features, Vec<String>> {
    let path = root.join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let tables = parse(&text).map_err(|e| vec![format!("{FILE}: {e}")])?;
    let tables: Vec<_> = tables.into_iter().filter(|t| !t.name.is_empty() || !t.values.is_empty()).collect();
    let mut errors = Vec::new();
    let mut parts: BTreeMap<&str, Vec<&Table>> = BTreeMap::new();
    let mut seen = BTreeMap::new();
    for t in &tables {
        if seen.insert(t.name.as_str(), t).is_some() {
            errors.push(format!("{FILE}:{}: `{}` is there twice", t.line, t.name));
        }
        if let Some(group) = t.text("part_of") {
            parts.entry(group).or_default().push(t);
        }
    }
    let mut status = BTreeMap::new();
    for t in &tables {
        let mut error = |text: String| errors.push(format!("{FILE}:{}: `{}` {text}", t.line, t.name));
        if let Some(key) = t.values.keys().find(|key| !KEYS.contains(&key.as_str())) {
            error(format!("has the unknown key `{key}`"));
        }
        if t.text("rust").is_none() {
            error("has no `rust`, the shortest line of Rust that shows it".into());
        }
        let group = parts.get(t.name.as_str());
        if t.text("part_of").is_some_and(|of| !seen.contains_key(of)) {
            error("is part of a feature that is not there".into());
        }
        if group.is_some() && t.text("part_of").is_some() {
            error("has parts and is one: a part is `yes`, `no`, `never` or `unknown`".into());
        }
        match (group, t.text("status"), t.text("out")) {
            (None, None, Some(_)) => {}
            (None, Some(text), None) => match Status::read(text) {
                Some(found) => {
                    if found != Status::Yes && t.text("why").is_none() {
                        error(format!("is `{text}` without a `why`"));
                    }
                    status.insert(t.name.clone(), found);
                }
                None => error(format!("has the status `{text}`: it is yes, no, never or unknown")),
            },
            (Some(_), None, None) => {}
            (Some(_), _, _) => error("has parts, so its status is counted from them: remove it".into()),
            (None, _, _) => {
                error("needs either a `status` or, if nobody wants it, `out` with the reason".into())
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (group, parts) in parts {
        let parts: Vec<_> = parts.iter().filter_map(|t| status.get(&t.name).copied()).collect();
        let (least, most) = (parts.iter().min(), parts.iter().max());
        let Some((&least, &most)) = least.zip(most) else { continue };
        let of = if most == Status::Yes && least != Status::Yes { Status::Mark } else { most };
        status.insert(group.to_string(), of);
    }
    Ok(Features { tables, status })
}

/// `<file>` of an example, `<file>: <name>` of a test.
fn exists(
    root: &Path,
    link: &str,
    tests: &mut BTreeMap<String, Result<Vec<String>, String>>,
) -> Result<(), String> {
    let Some((file, name)) = link.split_once(": ") else {
        return if link.starts_with(MISSING) && root.join(link).is_file() {
            Ok(())
        } else {
            Err(format!("has the test `{link}`: it is `{MISSING}/<id>.rs` or `<file>: <name>`"))
        };
    };
    let found = tests.entry(file.to_string()).or_insert_with(|| names(root, file));
    match found {
        Ok(names) if names.iter().any(|n| n == name) => Ok(()),
        Ok(_) => Err(format!("has the test `{name}`, which is not in {file}")),
        Err(error) => Err(format!("has a test in {file}: {error}")),
    }
}

fn names(root: &Path, file: &str) -> Result<Vec<String>, String> {
    let path = root.join(file);
    if file.starts_with(REFUSED) {
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        return Ok(text
            .lines()
            .filter_map(|l| Some(l.split_once(" // refused:")?.0.trim().into()))
            .collect());
    }
    if file.ends_with(".blood") {
        let all = blood::tests(path.parent().unwrap())?;
        return Ok(all
            .into_iter()
            .filter(|t| !t.skipped && t.file.file_name() == path.file_name())
            .map(|t| t.name)
            .collect());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let after = text.split("#[test]").skip(1);
    Ok(after.filter_map(|t| Some(t.split_once("fn ")?.1.split_once('(')?.0.to_string())).collect())
}

fn ratchet(
    root: &Path,
    features: &Features,
    unproven: usize,
    errors: &mut Vec<String>,
) -> Result<String, String> {
    let path = root.join(RATCHET);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut before = BTreeMap::new();
    let mut most_unproven = None;
    for line in old.lines().filter(|l| !l.starts_with('#')) {
        match line.split_once(' ') {
            Some(("unproven", n)) => most_unproven = n.parse::<usize>().ok(),
            Some((status, id)) => {
                before.insert(id.to_string(), status.to_string());
            }
            None => {}
        }
    }
    for (id, old) in &before {
        let table = features.tables.iter().find(|t| &t.name == id);
        let new = features.status.get(id);
        // What a group is follows from its parts, which are here too. A new part may make it less.
        if table.is_some_and(|t| t.text("status").is_none() && t.text("out").is_none()) {
            continue;
        }
        let old_rank = Status::read(old);
        match new {
            None => errors.push(format!("{RATCHET}: `{id}` was `{old}`, and is gone")),
            // Somebody has tried, and found that Blood has to change: the issue says so.
            Some(Status::Never) if old == "no" && table.is_some_and(|t| t.text("issue").is_some()) => {}
            Some(new) if Some(*new) < old_rank => {
                errors.push(format!("{RATCHET}: `{id}` was `{old}`, and is `{}`", new.name()));
            }
            _ => {}
        }
    }
    if most_unproven.is_some_and(|most| unproven > most) {
        errors.push(format!(
            "{FILE}: {unproven} features are `no` or `never` without a `test` that shows it, {} before",
            most_unproven.unwrap()
        ));
    }
    let count = |s| {
        let of = features.tables.iter().filter(|t| t.text("status").is_some() || s == Status::Mark);
        of.filter(|t| features.status.get(&t.name) == Some(&s)).count()
    };
    let said = format!(
        "{FILE}: {} yes, {} no, {} never, {} unknown; {} that only some parts of are supported; {unproven} of no and never \
         without a test",
        count(Status::Yes),
        count(Status::No),
        count(Status::Never),
        count(Status::Unknown),
        count(Status::Mark),
    );
    if errors.is_empty() {
        let mut text = String::from(
            "# What `port features` has seen in features.toml. Nothing here may fall. It writes this file itself.\n",
        );
        text += &format!("unproven {unproven}\n");
        for t in features.tables.iter().filter(|t| t.text("status").is_some()) {
            text += &format!("{} {}\n", features.status[&t.name].name(), t.name);
        }
        if text != old {
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    const TEST: &str = "test = \"rust/src/a_tests.blood: works\"";

    fn with(toml: &str) -> std::path::PathBuf {
        directory("features", &[("features.toml", toml), ("rust/src/a_tests.blood", "test \"works\" { }\n")])
    }

    fn yes(id: &str, more: &str) -> String {
        format!("[{id}]\nrust = \"x\"\nstatus = \"yes\"\n{TEST}\n{more}\n")
    }

    fn no(id: &str, more: &str) -> String {
        format!("[{id}]\nrust = \"x\"\nstatus = \"no\"\nwhy = \"y\"\n{more}\n")
    }

    #[test]
    fn a_group_is_what_its_parts_are() {
        let group = "[g]\nrust = \"x\"\n";
        let dir = with(&format!("{group}{}{}", yes("g.a", "part_of = \"g\""), no("g.b", "part_of = \"g\"")));
        assert!(find(&dir, &["status=mark"]).unwrap().contains("mark     g "));
        assert!(check(&dir).unwrap().contains("1 yes, 1 no, 0 never, 0 unknown; 1 that"));
        // A part has no parts, and nobody writes what a group is.
        let nested = format!("{group}{}{}", no("g.a", "part_of = \"g\""), no("h", "part_of = \"g.a\""));
        std::fs::write(dir.join(FILE), nested).unwrap();
        let errors = check(&dir).unwrap_err().concat();
        assert!(errors.contains("has parts and is one") && errors.contains("counted from them"), "{errors}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_falls() {
        let dir = with(&format!("{}{}", yes("a", ""), no("b", "")));
        check(&dir).unwrap();
        let write = |text: String| std::fs::write(dir.join(FILE), text).unwrap();
        let fails = |want: &str| {
            let errors = check(&dir).unwrap_err().concat();
            assert!(errors.contains(want), "{errors}");
        };
        write(format!("{}{}", no("a", ""), no("b", "")));
        fails("`a` was `yes`, and is `no`");
        write(no("b", ""));
        fails("`a` was `yes`, and is gone");
        // To `never` only with the issue of whoever has tried.
        let never = |more: &str| no("b", more).replace("\"no\"", "\"never\"");
        write(format!("{}{}", yes("a", ""), never("")));
        fails("`b` was `no`, and is `never`");
        write(format!("{}{}", yes("a", ""), never("issue = \"url\"")));
        check(&dir).unwrap();
        write(format!("{}{}", yes("a", ""), yes("b", "")));
        check(&dir).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_refused_use_shows_what_does_not_work() {
        let text = "fn f() {\n    a == b // refused: type_mismatch\n    a.eq(b)\n}\n";
        let link = |used: &str| format!("test = \"rust/refused/src/a.blood: {used}\"");
        let dir = directory(
            "refused_use",
            &[(FILE, &no("a", &link("a == b"))), ("rust/refused/src/a.blood", text)],
        );
        check(&dir).unwrap();
        assert!(std::fs::read_to_string(dir.join(RATCHET)).unwrap().contains("unproven 0"));
        let fails = |toml: String, want: &str| {
            std::fs::write(dir.join(FILE), toml).unwrap();
            let errors = check(&dir).unwrap_err().concat();
            assert!(errors.contains(want), "{errors}");
        };
        fails(no("a", &link("a.eq(b)")), "`a.eq(b)`, which is not in");
        fails(yes("a", "").replace(TEST, &link("a == b")), "has a refused use as its test");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn links_have_to_lead_somewhere() {
        let dir = with(&yes("a", "driver = \"driver/src/none.rs\"").replace("works", "gone"));
        let errors = check(&dir).unwrap_err().concat();
        assert!(errors.contains("there is none") && errors.contains("`gone`, which is not in"), "{errors}");
        std::fs::write(dir.join(FILE), yes("a", "").replace(TEST, "")).unwrap();
        assert!(check(&dir).unwrap_err().concat().contains("`yes` without a `test`"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
