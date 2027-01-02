//! A package of `tests/imports/`: the tests of a crate that is imported as it is, and how far each of them comes.
//!
//! - `src/` has the tests that compile, and `missing/` one file for each that does not. The first line of such a file is
//!   `// missing: <id>`, the feature of features.toml that it needs.
//! - `ratchet.tests` has each test with its stage, and for a missing one the feature. A stage never falls.
//! - Each file in `missing/` is tried. **One that compiles moves into the file that its folder is named after,** and that has
//!   the same place in `src/`: `missing/civil/date_tests/parse.blood` goes to the end of `src/civil/date_tests.blood`. A
//!   folder whose name does not end with `tests` gets it: `missing/civil/parse.blood` goes to `src/civil_tests.blood`. What
//!   lies in no folder goes to `src/tests.blood`. The line `// missing: ..` is left out, and the `namespace` if it is that
//!   of the file already.
//!
//! **How they are tried.** The package is small and its view of the crate large, so most of a check is the same for each
//! file. Many go into one package: Blood names every file with an error, those are out, and the rest is checked again. A
//! name that does not exist refuses the package as a whole, but the error still says in which file. Files that declare the
//! same name are never together. What is left without an error is tried once more alone, and only that counts as compiled.
//! Each has the helpers of the whole package, which it may use, but none of the tests in `src/`. Its own need other names.

use crate::blood::{self, Test};
use crate::features;
use crate::lex::{Kind, Language, Token, closing, lex};
use crate::outcome::{self, Counts, is_refusal, reasons};
use crate::ratchet::FILE;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HEAD: &str = "# Each test of the crate, and how far it comes: `missing` (it does not compile, and needs this feature of features.toml),
# `fails` or `passes`. `just import` writes this file, and fails if a test is gone or comes less far than before.
";

/// So many packages are checked at once, each with a database of its own that the next run finds again.
const WORKERS: usize = 8;
const TEST: [&str; 3] = ["test", "--dev", "--all-errors"];

/// From low to high.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// It does not compile.
    Missing,
    /// It compiles, and its result is wrong or it crashes.
    Fails,
    Passes,
}

impl Stage {
    const ALL: [Stage; 3] = [Stage::Missing, Stage::Fails, Stage::Passes];

    fn name(self) -> &'static str {
        match self {
            Stage::Missing => "missing",
            Stage::Fails => "fails",
            Stage::Passes => "passes",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    stage: Stage,
    feature: Option<String>,
}

type Ratchet = BTreeMap<String, Line>;

/// A test as it is now.
#[derive(Clone, Debug)]
struct Found {
    name: String,
    /// From the directory of the package.
    file: PathBuf,
    stage: Stage,
    /// What the file in `missing/` says.
    feature: Option<String>,
    /// What Blood says of it, unless it passes.
    why: String,
}

/// Runs all tests of the package `dir`, moves those that compile now, and brings its ratchet up to date.
pub fn run(root: &Path, dir: &str, compiler: &Path, work: &Path) -> Result<String, Vec<String>> {
    let one = |error: String| vec![format!("{dir}: {error}")];
    let features = features::works(root)?;
    let package = std::path::absolute(root.join(dir)).map_err(|error| one(error.to_string()))?;
    let path = package.join(FILE);
    let old = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(one(format!("{FILE}: {error}"))),
    };
    let before = parse(&old).map_err(|error| one(format!("{FILE}: {error}")))?;
    let mut missing = read_missing(&package).map_err(one)?;
    let mut tests = blood::tests(&package.join("src")).map_err(one)?;
    let skipped = tests.iter().filter(|t| t.skipped);
    let mut errors: Vec<_> = skipped
        .map(|t| format!("`{}` has a mark that can keep it from running, in {}", t.name, t.file.display()))
        .collect();
    let all = tests.iter().map(|t| (&t.name, below(&package, &t.file)));
    errors.extend(twice(all.chain(missing.iter().map(|m| (&m.name, m.file.clone())))));
    if !errors.is_empty() {
        return Err(errors.iter().map(|error| format!("{dir}: {error}")).collect());
    }

    std::fs::create_dir_all(work).map_err(|error| one(format!("{}: {error}", work.display())))?;
    // The copies of the package take the import from here. If it is current, no tool of Rust runs.
    renew(compiler, &package).map_err(one)?;
    let results = try_all(&package, compiler, work, &missing);
    let mut compiled = BTreeSet::new();
    let mut untried: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (test, result) in missing.iter_mut().zip(results) {
        match result {
            Ok(None) => {
                compiled.insert(test.file.clone());
            }
            Ok(Some(why)) => test.why = why,
            Err(error) => untried.entry(error).or_default().push(test.name.clone()),
        }
    }
    // What is wrong with a support file is so for all of them.
    errors.extend(untried.iter().map(|(error, names)| match &names[..] {
        [name] => format!("`{name}` could not be tried: {error}"),
        [name, more @ ..] => format!("`{name}` and {} others could not be tried: {error}", more.len()),
        [] => error.clone(),
    }));
    let moves = move_all(&package, &missing, &compiled, &mut errors).map_err(one)?;
    if !moves.is_empty() {
        tests = blood::tests(&package.join("src")).map_err(one)?;
        missing = read_missing(&package).map_err(one)?.into_iter().map(|new| known(new, &missing)).collect();
    }
    let mut now = match run_tests(&package, compiler, work, &tests) {
        Ok(now) => now,
        Err(error) => {
            // They compile alone, so it can be they that do not go together with the others.
            for file in moves.iter().rev() {
                file.undo().map_err(|error| one(error.to_string()))?;
            }
            errors.push(error);
            return Err(errors.iter().map(|error| format!("{dir}: {error}")).collect());
        }
    };
    now.extend(missing);

    let reasons: String = now
        .iter()
        .filter(|t| t.stage != Stage::Passes)
        .map(|t| format!("{} ({}, {})\n{}\n\n", t.name, t.stage.name(), t.file.display(), t.why.trim_end()))
        .collect();
    let reasons_file = work.join("reasons.txt");
    blood::put(&reasons_file, reasons.as_bytes())
        .map_err(|error| one(format!("{}: {error}", reasons_file.display())))?;
    let mut said = summary(dir, &before, &now);
    let _ = write!(said, "\nWhat stops each of the others: {}", reasons_file.display());
    match judge(&before, &now, &features) {
        Ok(after) if errors.is_empty() => {
            blood::put(&path, write(&after).as_bytes()).map_err(|error| one(format!("{FILE}: {error}")))?;
            Ok(said)
        }
        judged => {
            errors.extend(judged.err().into_iter().flatten());
            Err([said].into_iter().chain(errors.iter().map(|error| format!("{dir}: {error}"))).collect())
        }
    }
}

/// What the ratchet has to be now, or what is wrong.
fn judge(before: &Ratchet, now: &[Found], features: &BTreeMap<String, bool>) -> Result<Ratchet, Vec<String>> {
    let mut errors = twice(now.iter().map(|t| (&t.name, t.file.clone())));
    let mut after = Ratchet::new();
    for t in now {
        let (name, file) = (&t.name, t.file.display());
        let was = before.get(name).filter(|was| was.stage > t.stage);
        if let Some(was) = was {
            errors.push(format!(
                "`{name}` was `{}`, and is `{}` ({file}): {}",
                was.stage.name(),
                t.stage.name(),
                t.why.trim_end()
            ));
        } else if t.stage == Stage::Missing {
            match t.feature.as_ref().map(|id| (id, features.get(id))) {
                _ if t.file.starts_with("src") => errors.push(format!(
                    "`{name}` does not compile, so it belongs into a file of its own in missing/, not into {file}: {}",
                    t.why.trim_end()
                )),
                None => errors.push(format!(
                    "`{name}` does not say what it needs: the first line of {file} is `// missing: <id>`"
                )),
                Some((id, None)) => errors
                    .push(format!("`{name}` needs `{id}`, which features.toml does not have ({file})")),
                Some((id, Some(true))) => errors.push(format!(
                    "`{name}` needs `{id}`, and features.toml says that it works in an import: it is another one that is missing ({file})"
                )),
                Some((_, Some(false))) => {}
            }
        }
        let feature = t.feature.clone().filter(|_| t.stage == Stage::Missing);
        after.insert(name.clone(), Line { stage: t.stage, feature });
    }
    for (name, was) in before.iter().filter(|(name, _)| !after.contains_key(*name)) {
        errors.push(format!("`{name}` was `{}`, and is gone", was.stage.name()));
    }
    if errors.is_empty() { Ok(after) } else { Err(errors) }
}

/// An error for each name that more than one test has.
fn twice<'a>(tests: impl Iterator<Item = (&'a String, PathBuf)>) -> Vec<String> {
    let mut files: BTreeMap<&String, Vec<String>> = BTreeMap::new();
    for (name, file) in tests {
        files.entry(name).or_default().push(file.display().to_string());
    }
    let more = files.into_iter().filter(|(_, files)| files.len() > 1);
    more.map(|(name, files)| format!("more than one test has the name `{name}`: {}", files.join(", ")))
        .collect()
}

fn parse(text: &str) -> Result<Ratchet, String> {
    let mut found = Ratchet::new();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.starts_with("# ") && !l.is_empty()) {
        let number = i + 1;
        let fields: Vec<_> = line.split('\t').collect();
        let stage = fields.get(1).and_then(|name| Stage::ALL.into_iter().find(|s| s.name() == *name));
        let (Some(stage), 2..=3) = (stage, fields.len()) else {
            return Err(format!("line {number}: not `<name>\t<stage>[\t<feature>]`, with tabs between them"));
        };
        let line = Line { stage, feature: fields.get(2).map(|id| id.to_string()) };
        if found.insert(fields[0].to_string(), line).is_some() {
            return Err(format!("line {number}: `{}` is there twice", fields[0]));
        }
    }
    Ok(found)
}

fn write(ratchet: &Ratchet) -> String {
    let mut text = HEAD.to_string();
    for (name, line) in ratchet {
        let _ = write!(text, "{name}\t{}", line.stage.name());
        if let Some(id) = &line.feature {
            let _ = write!(text, "\t{id}");
        }
        text.push('\n');
    }
    text
}

/// The number of tests for each stage, and what went up.
fn summary(dir: &str, before: &Ratchet, now: &[Found]) -> String {
    let count = |stage| now.iter().filter(|t| t.stage == stage).count();
    let new = now.iter().filter(|t| !before.contains_key(&t.name)).count();
    let mut said = format!(
        "{dir}: {} tests: {} pass, {} fail, {} missing; {new} of them new",
        now.len(),
        count(Stage::Passes),
        count(Stage::Fails),
        count(Stage::Missing)
    );
    for t in now {
        if let Some(was) = before.get(&t.name).filter(|was| was.stage < t.stage) {
            let _ = write!(said, "\n  up: `{}` from `{}` to `{}`", t.name, was.stage.name(), t.stage.name());
        }
    }
    said
}

fn below(package: &Path, file: &Path) -> PathBuf {
    file.strip_prefix(package).unwrap_or(file).to_path_buf()
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The tests in `missing/`, as if none of them compiled.
fn read_missing(package: &Path) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let dir = package.join("missing");
    let mut tests: BTreeMap<PathBuf, Vec<Test>> =
        blood::files(&dir, "blood")?.into_iter().map(|file| (file, Vec::new())).collect();
    for test in blood::tests(&dir)? {
        tests.entry(test.file.clone()).or_default().push(test);
    }
    for (file, tests) in tests {
        let [test] = &tests[..] else {
            let file = below(package, &file);
            return Err(format!("{} has {} tests: a file in missing/ has one", file.display(), tests.len()));
        };
        let feature = needs(&read(&file)?).map(str::to_string);
        let file = below(package, &file);
        found.push(Found {
            name: test.name.clone(),
            file,
            stage: Stage::Missing,
            feature,
            why: String::new(),
        });
    }
    Ok(found)
}

/// The feature that the first line of a file in `missing/` names.
fn needs(source: &str) -> Option<&str> {
    let id = source.lines().next()?.strip_prefix("// missing:")?.trim();
    (!id.is_empty()).then_some(id)
}

/// The same test with what was said of it before others have moved.
fn known(new: Found, before: &[Found]) -> Found {
    let why = before.iter().find(|t| t.file == new.file).map_or(String::new(), |t| t.why.clone());
    Found { why, ..new }
}

/// The directories below `.blood/rust` with an import, one for each target.
fn imports(package: &Path) -> Vec<PathBuf> {
    let targets = std::fs::read_dir(package.join(".blood/rust")).into_iter().flatten().flatten();
    targets.map(|entry| entry.path()).filter(|dir| dir.join("current/state.json").is_file()).collect()
}

/// Runs the tests in `src/`. An error means that there is no result for any of them.
fn run_tests(package: &Path, compiler: &Path, work: &Path, tests: &[Test]) -> Result<Vec<Found>, String> {
    if tests.is_empty() {
        return Ok(Vec::new());
    }
    let db = work.join("db");
    let said = outcome::blood(compiler, package, &db, &TEST)?;
    let counts = Counts::read(&said);
    if counts.is_some_and(|c| c.picked == 0) {
        return Err(format!("Blood refuses `src/` as a whole, so none of its tests has a result:\n{said}"));
    }
    let names: Vec<_> = tests.iter().map(|t| t.name.as_str()).collect();
    let stopped = reasons(&said, &names);
    // Only then is a test that is not named one that has passed.
    let whole = counts.is_some_and(|c| c.picked == names.len() && c.stopped() == stopped.len());
    let mut found = Vec::new();
    for test in tests {
        let (stage, why) = match stopped.get(test.name.as_str()) {
            Some(why) => (if is_refusal(&why[0]) { Stage::Missing } else { Stage::Fails }, why.join("\n")),
            None if whole => (Stage::Passes, String::new()),
            None => alone(outcome::blood(
                compiler,
                package,
                &db,
                &[&TEST[..], &["-k", &test.name, "--exact"]].concat(),
            )?),
        };
        found.push(Found {
            name: test.name.clone(),
            file: below(package, &test.file),
            stage,
            feature: None,
            why,
        });
    }
    Ok(found)
}

/// The stage of a test that has run by itself. One with which Blood does not come to an end fails.
fn alone(said: String) -> (Stage, String) {
    match Counts::read(&said) {
        Some(c) if c.refused > 0 => (Stage::Missing, said),
        Some(c) if c.picked == 1 && c.passed == 1 => (Stage::Passes, String::new()),
        _ => (Stage::Fails, said),
    }
}

/// Of each missing test why it does not compile, or `None` if it does.
type Tried = Result<Option<String>, String>;

/// Tries the files of these tests, in their order.
fn try_all(package: &Path, compiler: &Path, work: &Path, missing: &[Found]) -> Vec<Tried> {
    // A file stays with its worker when others come and go, or its database would not know it.
    let worker = |file: &Path| {
        let mut hasher = DefaultHasher::new();
        file.hash(&mut hasher);
        hasher.finish() as usize % WORKERS
    };
    let mut results: Vec<Tried> = missing.iter().map(|_| Err("its worker has ended".into())).collect();
    let helpers = match helpers(package, &work.join("helpers")) {
        Ok(helpers) => helpers,
        Err(error) => return missing.iter().map(|_| Err(error.clone())).collect(),
    };
    let helpers = &helpers;
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..WORKERS)
            .map(|number| {
                let own: Vec<_> =
                    (0..missing.len()).filter(|&i| worker(&missing[i].file) == number).collect();
                scope.spawn(move || {
                    let copy = Trial {
                        package,
                        compiler,
                        helpers,
                        dir: work.join(format!("try-{number}")),
                        db: work.join(format!("try-{number}-db")),
                    };
                    let files: Vec<_> = own.iter().map(|&i| missing[i].file.as_path()).collect();
                    own.into_iter().zip(copy.try_files(&files)).collect::<Vec<_>>()
                })
            })
            .collect();
        for (i, result) in threads.into_iter().filter_map(|t| t.join().ok()).flatten() {
            results[i] = result;
        }
    });
    results
}

/// What all tests can use: the support files, and the other files of `src/` without their tests. Those are written into
/// `work`.
fn helpers(package: &Path, work: &Path) -> Result<Helpers, String> {
    let mut found = Helpers::default();
    for from in blood::files(&package.join("src"), "blood")? {
        let to = below(package, &from);
        let source = read(&from)?;
        let text = if blood::is_support(&from) { source.clone() } else { without_tests(&source) };
        let names = declared(&text);
        if names.is_empty() {
            continue;
        }
        found.names.extend(names.into_iter().map(|name| (name, to.clone())));
        let own = work.join(&to);
        let from = if text == source { from } else { own };
        if text != source {
            blood::put(&from, text.as_bytes()).map_err(|error| format!("{}: {error}", from.display()))?;
        }
        found.files.push((to, from));
    }
    Ok(found)
}

#[derive(Default)]
struct Helpers {
    /// Where each goes in a copy of the package, and where it is.
    files: Vec<(PathBuf, PathBuf)>,
    /// What they declare, and in which file.
    names: BTreeMap<String, PathBuf>,
}

/// The text of a file with an empty line for each line of a test, so that the others keep their numbers.
fn without_tests(source: &str) -> String {
    let tokens = lex(source, Language::Blood);
    let offset = |t: &Token| t.text.as_ptr() as usize - source.as_ptr() as usize;
    let (mut text, mut from, mut at) = (String::new(), 0, 0);
    while at < tokens.len() {
        let is_test = tokens[at].is("test") && tokens.get(at + 1).is_some_and(|t| t.kind == Kind::Text);
        if is_test && let Some(open) = (at..tokens.len()).find(|&i| tokens[i].is("{")) {
            let end = closing(&tokens, open);
            let last = &tokens[end - 1];
            let (start, stop) = (offset(&tokens[at]), offset(last) + last.text.len());
            text.push_str(&source[from..start]);
            text.extend(source[start..stop].matches('\n'));
            (from, at) = (stop, end);
        } else {
            at = if ["(", "[", "{"].iter().any(|mark| tokens[at].is(mark)) { closing(&tokens, at) } else { at + 1 };
        }
    }
    text + &source[from..]
}

/// A copy of the package, with its helpers and some of the files in `missing/`.
struct Trial<'a> {
    package: &'a Path,
    compiler: &'a Path,
    helpers: &'a Helpers,
    dir: PathBuf,
    db: PathBuf,
}

impl Trial<'_> {
    fn try_files(&self, files: &[&Path]) -> Vec<Tried> {
        if files.is_empty() {
            return Vec::new();
        }
        self.try_each(files).unwrap_or_else(|error| files.iter().map(|_| Err(error.clone())).collect())
    }

    fn try_each(&self, files: &[&Path]) -> Result<Vec<Tried>, String> {
        self.prepare().map_err(|error| format!("{}: {error}", self.dir.display()))?;
        let declared = files
            .iter()
            .map(|file| Ok(declared(&read(&self.package.join(file))?)))
            .collect::<Result<Vec<_>, String>>()?;
        let mut results: Vec<Option<Tried>> = files.iter().map(|_| None).collect();
        for (i, names) in declared.iter().enumerate() {
            let taken = names.iter().find_map(|name| Some((name, self.helpers.names.get(name)?)));
            results[i] = taken.map(|(name, file)| Err(format!("it declares `{name}`, as {} does", file.display())));
        }
        for mut batch in batches(&declared) {
            batch.retain(|&i| results[i].is_none());
            for i in self.sift(files, batch, &mut results)? {
                results[i] = Some(self.alone(files[i]));
            }
        }
        Ok(results.into_iter().map(|r| r.unwrap_or_else(|| Err("it was not tried".into()))).collect())
    }

    /// What does not change from file to file: the manifest, the lock and the import.
    fn prepare(&self) -> std::io::Result<()> {
        let manifest = std::fs::read_to_string(self.package.join("package.blood"))?;
        blood::put(&self.dir.join("package.blood"), with_absolute_paths(&manifest, self.package).as_bytes())?;
        blood::put(&self.dir.join("Cargo.lock"), &std::fs::read(self.package.join("Cargo.lock"))?)?;
        let own = self.dir.join(".blood/rust");
        let state = |target: &Path| std::fs::read(target.join("current/state.json")).ok();
        let all = imports(self.package);
        let place = |from: &Path| own.join(from.file_name().unwrap());
        // A copy that has made an import of its own would be refused in each run from then on.
        if all.iter().all(|from| state(from) == state(&place(from)) && !asked(&place(from))) {
            return Ok(());
        }
        if own.exists() {
            std::fs::remove_dir_all(&own)?;
        }
        // Only the result. Blood refuses a link to a directory on the way to a library.
        all.iter().try_for_each(|from| link(&from.join("current"), &place(from).join("current")))
    }

    fn blood(&self, files: &[&Path], args: &[&str]) -> Result<String, String> {
        let tried = files.iter().map(|file| (Path::new("src").join(file), self.package.join(file)));
        blood::mirror(&self.dir, &self.helpers.files.iter().cloned().chain(tried).collect::<Vec<_>>())
            .map_err(|error| format!("{}: {error}", self.dir.display()))?;
        let said = outcome::blood(self.compiler, &self.dir, &self.db, args)?;
        // An import writes what it was asked for. One here would run cargo for each worker, and in each run.
        match imports(&self.dir).iter().find(|target| asked(target)) {
            Some(target) => Err(format!("the copy {} has made an import of its own", target.display())),
            None => Ok(said),
        }
    }

    /// Checks all files of `batch` in one package, and again without those that have an error, until there is none. Returns
    /// those that are left.
    fn sift(
        &self,
        files: &[&Path],
        mut batch: Vec<usize>,
        results: &mut [Option<Tried>],
    ) -> Result<Vec<usize>, String> {
        let mut left = Vec::new();
        while batch.len() > 1 {
            let paths: Vec<_> = batch.iter().map(|&i| files[i]).collect();
            let said = self.blood(&paths, &["check", "--all-errors"])?;
            let blamed = blamed(&said, &paths);
            if blamed.is_empty() {
                break;
            }
            batch.retain(|&i| match blamed.get(files[i]) {
                // It may be there only because of another file.
                Some(why) if why.contains("duplicate") => {
                    left.push(i);
                    false
                }
                Some(why) => {
                    results[i] = Some(Ok(Some(why.clone())));
                    false
                }
                None => true,
            });
        }
        left.extend(batch);
        Ok(left)
    }

    fn alone(&self, file: &Path) -> Tried {
        let said = self.blood(&[file], &TEST)?;
        match Counts::read(&said) {
            Some(c) if c.picked == 1 && c.refused == 0 => Ok(None),
            // An error somewhere else says nothing of this test.
            Some(c) if c.refused > 0 && said.contains(&format!("src/{}", file.display())) => Ok(Some(said)),
            _ => Err(said),
        }
    }
}

/// Brings the import of the package up to date. `blood rust` opens no store, so it takes no `--db`.
fn renew(compiler: &Path, package: &Path) -> Result<(), String> {
    let out = Command::new(compiler)
        .current_dir(package)
        .arg("rust")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{}: {error}", compiler.display()))?;
    if out.status.success() && package.join("Cargo.lock").is_file() && !imports(package).is_empty() {
        return Ok(());
    }
    let said = [out.stdout, out.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
    Err(format!("the crate could not be imported:\n{said}"))
}

/// Whether Blood has made the import in `target` there, and it is not one that was linked.
fn asked(target: &Path) -> bool {
    target.join("request.json").exists()
}

/// Links the files below `from` into `to`, or copies them if that is another file system.
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let from = entry?.path();
        let to = to.join(from.file_name().unwrap());
        if from.is_dir() {
            link(&from, &to)?;
        } else if std::fs::hard_link(&from, &to).is_err() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// The manifest for a copy that lies elsewhere: a `path` in it starts at `package`.
fn with_absolute_paths(manifest: &str, package: &Path) -> String {
    let tokens = lex(manifest, Language::Blood);
    let mut text = String::new();
    let mut rest = manifest;
    for t in tokens.windows(3) {
        if t[0].is("path") && t[1].is(":") && t[2].kind == Kind::Text {
            // The tokens are parts of the manifest, and come in its order.
            let at = t[2].text.as_ptr() as usize - rest.as_ptr() as usize;
            let path = t[2].text.trim_matches('"');
            let _ = write!(text, "{}\"{}\"", &rest[..at], package.join(path).display());
            rest = &rest[at + t[2].text.len()..];
        }
    }
    text + rest
}

/// What Blood says of each of these files, which are in `src/` of the package that it has checked. While a file cannot be
/// read, errors of other files can come from that, so then only such files are named.
fn blamed<'a>(said: &str, files: &[&'a Path]) -> BTreeMap<&'a Path, String> {
    let places: Vec<_> = files.iter().map(|file| (*file, format!("src/{}:", file.display()))).collect();
    let mut blocks: Vec<String> = Vec::new();
    for line in said.lines() {
        let starts =
            line.starts_with('[') && (line.contains("] rejected ") || line.contains("] unsupported "));
        match blocks.last_mut() {
            _ if starts => blocks.push(line.to_string()),
            Some(block) => {
                block.push('\n');
                block.push_str(line);
            }
            None => {}
        }
    }
    if blocks.iter().any(|block| is_syntax(block)) {
        blocks.retain(|block| is_syntax(block));
    }
    let mut found: BTreeMap<&Path, String> = BTreeMap::new();
    for block in blocks {
        // ` --> src/a.blood:5:37` is the place of the error. Its text may name others.
        let place = block.lines().find_map(|l| l.trim_start().strip_prefix("--> "));
        let file = place.and_then(|place| places.iter().find(|(_, start)| place.starts_with(start)));
        if let Some((file, _)) = file {
            let why = found.entry(file).or_default();
            why.push_str(&block);
            why.push('\n');
        }
    }
    found
}

fn is_syntax(block: &str) -> bool {
    block.contains("] rejected syntax_error:")
}

/// What a file declares, with the namespace: two files with the same cannot be in one package.
fn declared(source: &str) -> BTreeSet<String> {
    const WORDS: [&str; 9] =
        ["fn", "struct", "enum", "const", "type", "trait", "service", "layer", "recurrence"];
    let tokens = lex(source, Language::Blood);
    let mut found = BTreeSet::new();
    let mut namespace = String::new();
    let mut at = 0;
    while at < tokens.len() {
        let t = &tokens[at];
        if t.is("namespace") {
            namespace = dotted(&tokens, at + 1);
        } else if WORDS.iter().any(|word| t.is(word)) {
            let name = dotted(&tokens, at + 1);
            if !name.is_empty() {
                found.insert(format!("{namespace}.{name}"));
            }
        } else if t.is("impl") {
            let head = tokens[at..].iter().take_while(|t| !t.is("{"));
            found.insert(head.map(|t| t.text).collect::<Vec<_>>().join(" "));
        }
        at = if ["(", "[", "{"].iter().any(|mark| t.is(mark)) { closing(&tokens, at) } else { at + 1 };
    }
    found
}

/// The name `a.b.c` that starts at `at`.
fn dotted(tokens: &[Token], at: usize) -> String {
    let mut name = String::new();
    for pair in tokens[at.min(tokens.len())..].chunks(2) {
        if pair[0].kind != Kind::Word {
            break;
        }
        name.push_str(pair[0].text);
        if !pair.get(1).is_some_and(|t| t.is(".")) {
            break;
        }
        name.push('.');
    }
    name
}

/// Puts the files together so that no name is declared twice in a batch.
fn batches(declared: &[BTreeSet<String>]) -> Vec<Vec<usize>> {
    let mut found: Vec<(BTreeSet<&String>, Vec<usize>)> = Vec::new();
    for (i, names) in declared.iter().enumerate() {
        let free = found.iter_mut().find(|(taken, _)| names.iter().all(|name| !taken.contains(name)));
        match free {
            Some((taken, batch)) => {
                taken.extend(names);
                batch.push(i);
            }
            None => found.push((names.iter().collect(), vec![i])),
        }
    }
    found.into_iter().map(|(_, batch)| batch).collect()
}

/// Where a test of `missing/` goes when it compiles: see the top of this file.
fn destination(file: &Path) -> PathBuf {
    let folder = file.strip_prefix("missing").unwrap_or(file).parent().unwrap_or(Path::new(""));
    let Some(name) = folder.file_name() else { return "src/tests.blood".into() };
    let name = name.to_string_lossy();
    let end = if name.ends_with("tests") { "" } else { "_tests" };
    Path::new("src").join(folder).with_file_name(format!("{name}{end}.blood"))
}

/// The text of a file after the test in `moved`, a file of `missing/`, has gone to its end.
fn joined(text: &str, moved: &str) -> String {
    let moved = if moved.starts_with("// missing:") {
        moved.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        moved
    };
    if text.trim().is_empty() {
        return format!("{}\n", moved.trim());
    }
    let is_namespace = |line: &&str| line.starts_with("namespace ");
    let now = text.lines().rfind(is_namespace).map(|line| line.trim_end_matches(';').trim());
    let same =
        moved.lines().position(|line| is_namespace(&line) && Some(line.trim_end_matches(';').trim()) == now);
    let moved: Vec<_> = moved.lines().enumerate().filter(|(i, _)| Some(*i) != same).map(|(_, l)| l).collect();
    format!("{}\n\n{}\n", text.trim_end(), moved.join("\n").trim())
}

/// A file as it was before a test moved.
struct Moved {
    path: PathBuf,
    text: Option<String>,
}

impl Moved {
    fn undo(&self) -> std::io::Result<()> {
        match &self.text {
            Some(text) => blood::put(&self.path, text.as_bytes()),
            None => std::fs::remove_file(&self.path),
        }
    }
}

/// Moves the files that compile to `src/`, unless they declare something that is there.
fn move_all(
    package: &Path,
    missing: &[Found],
    compiled: &BTreeSet<PathBuf>,
    errors: &mut Vec<String>,
) -> Result<Vec<Moved>, String> {
    let mut moves = Vec::new();
    if compiled.is_empty() {
        return Ok(moves);
    }
    let mut taken = BTreeSet::new();
    for file in blood::files(&package.join("src"), "blood")? {
        taken.extend(declared(&read(&file)?));
    }
    for test in missing.iter().filter(|t| compiled.contains(&t.file)) {
        let (from, to) = (package.join(&test.file), package.join(destination(&test.file)));
        let moved = read(&from)?;
        let names = declared(&moved);
        let both: Vec<_> = names.intersection(&taken).map(|name| format!("`{name}`")).collect();
        if !both.is_empty() {
            errors.push(format!(
                "`{}` compiles now, but cannot move to src/, which has {} too: take it out of {}, or give it another name",
                test.name,
                both.join(", "),
                test.file.display()
            ));
            continue;
        }
        taken.extend(names);
        let text = if to.exists() { Some(read(&to)?) } else { None };
        blood::put(&to, joined(text.as_deref().unwrap_or(""), &moved).as_bytes())
            .and_then(|()| std::fs::remove_file(&from))
            .map_err(|error| format!("{}: {error}", to.display()))?;
        moves.push(Moved { path: to, text });
        moves.push(Moved { path: from.clone(), text: Some(moved) });
        // Goes only if it is empty.
        let _ = std::fs::remove_dir(from.parent().unwrap());
    }
    Ok(moves)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, file: &str, stage: Stage, feature: &str) -> Found {
        let feature = (!feature.is_empty()).then(|| feature.to_string());
        Found { name: name.into(), file: file.into(), stage, feature, why: String::new() }
    }

    fn src(name: &str, stage: Stage) -> Found {
        found(name, "src/a_tests.blood", stage, "")
    }

    fn missing(name: &str, feature: &str) -> Found {
        found(name, "missing/a_tests/one.blood", Stage::Missing, feature)
    }

    fn features() -> BTreeMap<String, bool> {
        [("type.no", false), ("type.yes", true)].map(|(id, works)| (id.to_string(), works)).into()
    }

    /// The only error of `now`, after `before`.
    fn error(before: &str, now: &[Found]) -> String {
        let errors = judge(&parse(before).unwrap(), now, &features()).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:#?}");
        errors[0].clone()
    }

    #[test]
    fn it_only_goes_up() {
        let before = parse("a\tfails\nb\tpasses\nc\tmissing\ttype.no\n").unwrap();
        let now = [src("a", Stage::Passes), src("b", Stage::Passes), src("c", Stage::Fails)];
        let after = judge(&before, &now, &features()).unwrap();
        assert!(write(&after).ends_with("\na\tpasses\nb\tpasses\nc\tfails\n"), "{}", write(&after));
        for (old, now, said) in [
            ("a\tpasses\n", vec![src("a", Stage::Fails)], "`a` was `passes`, and is `fails`"),
            ("a\tfails\n", vec![missing("a", "type.no")], "`a` was `fails`, and is `missing`"),
            ("a\tpasses\n", vec![src("a", Stage::Missing)], "`a` was `passes`, and is `missing`"),
            ("a\tfails\n", vec![], "`a` was `fails`, and is gone"),
            ("a\tmissing\ttype.no\n", vec![], "`a` was `missing`, and is gone"),
        ] {
            assert!(error(old, &now).contains(said), "{}", error(old, &now));
        }
    }

    #[test]
    fn a_copy_with_an_import_of_its_own_is_made_again() {
        let dir = std::env::temp_dir().join(format!("port-import-{}", std::process::id()));
        let (package, copy) = (dir.join("package"), dir.join("copy"));
        for (file, text) in
            [("package.blood", "package a {}"), ("Cargo.lock", ""), (".blood/rust/host/current/state.json", "1")]
        {
            blood::put(&package.join(file), text.as_bytes()).unwrap();
        }
        let trial = Trial {
            package: &package,
            compiler: Path::new("none"),
            helpers: &Helpers::default(),
            dir: copy.clone(),
            db: dir.join("db"),
        };
        trial.prepare().unwrap();
        let target = copy.join(".blood/rust/host");
        // It has the same state as the package, as the one of the package is renewed too.
        blood::put(&target.join("request.json"), b"{}").unwrap();
        trial.prepare().unwrap();
        assert!(!asked(&target) && target.join("current/state.json").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_test_has_a_feature() {
        let after = judge(&Ratchet::new(), &[missing("a", "type.no")], &features()).unwrap();
        assert!(write(&after).ends_with("\na\tmissing\ttype.no\n"));
        assert!(error("", &[missing("a", "")]).contains("`// missing: <id>`"));
        assert!(
            error("", &[missing("a", "type.none")])
                .contains("`type.none`, which features.toml does not have")
        );
        assert!(error("", &[missing("a", "type.yes")]).contains("says that it works in an import"));
        // In `src/` is what compiles.
        assert!(error("", &[src("a", Stage::Missing)]).contains("does not compile"));
        // The file says what is missing, not the ratchet.
        let features = [("type.no", false), ("new", false)].map(|(id, works)| (id.to_string(), works)).into();
        let before = parse("a\tmissing\ttype.no\n").unwrap();
        let after = judge(&before, &[missing("a", "new")], &features).unwrap();
        assert!(write(&after).ends_with("\na\tmissing\tnew\n"));
    }

    #[test]
    fn a_new_test_is_added() {
        let before = parse("# x\nb\tpasses\n").unwrap();
        // The names are those of cargo, with spaces.
        let doc = "src/civil/date.rs - civil::date::Date::new (line 120)";
        let now = [src(doc, Stage::Fails), src("b", Stage::Passes)];
        let text = write(&judge(&before, &now, &features()).unwrap());
        assert!(text.starts_with("# ") && text.ends_with(&format!("\nb\tpasses\n{doc}\tfails\n")), "{text}");
        assert_eq!(write(&parse(&text).unwrap()), text);
    }

    #[test]
    fn two_tests_of_one_name_are_refused() {
        let said = error("", &[src("a", Stage::Passes), found("a", "src/b_tests.blood", Stage::Passes, "")]);
        assert!(
            said.contains("`a`") && said.contains("src/a_tests.blood") && said.contains("src/b_tests.blood")
        );
        let said = error("", &[src("a", Stage::Passes), missing("a", "type.no")]);
        assert!(said.contains("src/a_tests.blood") && said.contains("missing/a_tests/one.blood"), "{said}");
    }

    #[test]
    fn a_line_that_is_none_is_refused() {
        for (text, said) in [
            ("a passes\n", "line 1"),
            ("a\tpassed\n", "line 1"),
            ("a\tpasses\na\tfails\n", "line 2: `a` is there twice"),
        ] {
            assert!(parse(text).unwrap_err().contains(said));
        }
    }

    #[test]
    fn a_test_that_compiles_goes_where_its_folder_says() {
        for (from, to) in [
            ("missing/civil/date_tests/parse.blood", "src/civil/date_tests.blood"),
            ("missing/civil/parse.blood", "src/civil_tests.blood"),
            ("missing/tests/parse.blood", "src/tests.blood"),
            ("missing/parse.blood", "src/tests.blood"),
        ] {
            assert_eq!(destination(Path::new(from)), Path::new(to));
        }
        let moved = "// missing: type.no\n/// Of `a.rs`.\nnamespace a\n\nfn h() { }\n\ntest \"b\" { }\n";
        assert_eq!(joined("", moved), "/// Of `a.rs`.\nnamespace a\n\nfn h() { }\n\ntest \"b\" { }\n");
        let text = "namespace a\n\ntest \"a\" { }\n";
        assert_eq!(
            joined(text, moved),
            format!("{text}\n/// Of `a.rs`.\n\nfn h() {{ }}\n\ntest \"b\" {{ }}\n")
        );
        assert!(joined("namespace other\n", moved).contains("\nnamespace a\n"));
    }

    #[test]
    fn files_that_declare_the_same_are_apart() {
        let same = "namespace a\npriv fn h(x: fn(u8) -> u8) -> u8 { const INNER: u8 = 1; x(1) }\n";
        let names =
            declared(&format!("{same}pub struct T.U {{ fn: u8 }}\nimpl Show for T {{ }}\ntest \"x\" {{ }}"));
        assert_eq!(names.iter().map(String::as_str).collect::<Vec<_>>(), ["a.T.U", "a.h", "impl Show for T"]);
        let all = [same, "namespace b\nfn h() { }", same, "namespace a\nfn i() { }"].map(declared);
        assert_eq!(batches(&all), [vec![0, 1, 3], vec![2]]);
    }

    #[test]
    fn helpers_without_their_tests() {
        let source = "namespace a\n\n/// It is one.\ntest \"test { é\" {\n    let x = { h(1) }\n}\n\npriv fn h(x: u8) -> u8 { x }\ntest \"b\" { }\n";
        let text = without_tests(source);
        assert_eq!(text, "namespace a\n\n/// It is one.\n\n\n\n\npriv fn h(x: u8) -> u8 { x }\n\n");
        assert_eq!(text.lines().position(|l| l.contains("fn h")), source.lines().position(|l| l.contains("fn h")));
        assert_eq!(declared(&text).into_iter().collect::<Vec<_>>(), ["a.h"]);
        assert!(declared(&without_tests("namespace a\ntest \"b\" { let x = 1 }\n")).is_empty());
    }

    #[test]
    fn each_file_with_an_error_is_named() {
        let files = ["missing/a.blood", "missing/b/a.blood", "missing/c.blood"].map(Path::new);
        let unbound = "[load] rejected unbound_name: x.y (src/missing/a.blood) at src/missing/a.blood:5:37
 --> src/missing/a.blood:5:37
  |
5 |     x.y()
[check] rejected dot_call: no method, see src/missing/c.blood:1:1 (a::b) at src/missing/b/a.blood:1:2 (expr 3)
  --> src/missing/b/a.blood:1:2
  hint: use
error: 2 definition(s) refused
";
        let found = blamed(unbound, &files);
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), files[..2]);
        assert!(found[files[1]].contains("hint: use") && !found[files[0]].contains("dot_call"));
        // What one file that cannot be read declares is missing in others.
        let syntax = format!(
            "[load] rejected syntax_error: no (src/missing/c.blood) at src/missing/c.blood:2:1\n --> src/missing/c.blood:2:1\n{unbound}"
        );
        assert_eq!(blamed(&syntax, &files).keys().copied().collect::<Vec<_>>(), files[2..]);
        assert!(blamed("ok: check\n", &files).is_empty());
    }

    #[test]
    fn a_copy_finds_local_crates() {
        let manifest =
            "Package { crates: [Crate { name: \"path\", path: \"../a\" }, Crate { path: \"/b\" }] }";
        assert_eq!(
            with_absolute_paths(manifest, Path::new("/x/y")),
            "Package { crates: [Crate { name: \"path\", path: \"/x/y/../a\" }, Crate { path: \"/b\" }] }"
        );
    }

    #[test]
    fn a_test_by_itself() {
        let last = |passed, failed, refused| {
            format!(
                "listed=0 picked=1 executed=1 passed={passed} failed={failed} skipped=0 refused={refused}\n"
            )
        };
        assert_eq!(alone(last(1, 0, 0)).0, Stage::Passes);
        assert_eq!(alone(last(0, 1, 0)).0, Stage::Fails);
        assert_eq!(alone(last(0, 0, 1)).0, Stage::Missing);
        // It has ended Blood too.
        assert_eq!(alone("query-v2 test".into()).0, Stage::Fails);
    }
}
