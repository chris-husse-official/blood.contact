//! The tests of a Rust crate in its source: where each is, and how many assertions it makes.
//!
//! The names come from `cargo test -- --list`. This looks for the text that belongs to a name, without knowing
//! Rust's grammar: modules, functions and macros are enough.

use crate::count::{Helper, assertions, body, calls};
use crate::lex::{Kind, Language, Token, closing, lex};
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// What is known about a test beside its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// Relative to the directory of the crate.
    pub file: String,
    pub line: usize,
    pub assertions: usize,
    /// Passes by panicking.
    pub panics: bool,
    /// What it calls. In `upstream.tests` only the functions of the crate's API.
    pub calls: BTreeSet<String>,
}

/// One target of cargo's: the library, or a file in `tests/`.
pub struct Target {
    files: Vec<File>,
    /// Modules by their path, `a::b`. There can be several with different `#[cfg]`.
    modules: HashMap<String, Vec<Module>>,
}

struct File {
    path: PathBuf,
    // `lex` borrows from it. The files are read once and kept as long as the program runs, which is short.
    tokens: Vec<Token<'static>>,
    functions: Vec<Function>,
    macros: Vec<Helper<'static>>,
    /// What is in `impl .. { .. }`.
    impls: Vec<Range<usize>>,
}

struct Module {
    file: usize,
    range: Range<usize>,
}

struct Function {
    name: &'static str,
    /// Where `fn` is.
    at: usize,
    attributes: Range<usize>,
    body: Range<usize>,
}

impl Target {
    /// Reads the file `root` and the files of its modules.
    pub fn read(root: &Path) -> Result<Target, String> {
        let mut target = Target { files: Vec::new(), modules: HashMap::new() };
        let dir = root.parent().unwrap_or(Path::new("")).to_path_buf();
        target.add(root, &dir, String::new())?;
        Ok(target)
    }

    fn add(&mut self, path: &Path, dir: &Path, module: String) -> Result<(), String> {
        let source = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let tokens = lex(Box::leak(source.into_boxed_str()), Language::Rust);
        let (functions, macros, impls) = (functions(&tokens), macros(&tokens), impls(&tokens));
        let file = self.files.len();
        let all = 0..tokens.len();
        self.files.push(File { path: path.to_path_buf(), tokens: tokens.clone(), functions, macros, impls });
        self.module(&tokens, all, file, dir, module)
    }

    /// Notes a module and goes through those in it. `dir` is where Rust looks for the files of its modules.
    fn module(
        &mut self,
        tokens: &[Token],
        range: Range<usize>,
        file: usize,
        dir: &Path,
        name: String,
    ) -> Result<(), String> {
        let mut at = range.start;
        while at + 2 < range.end {
            if !(tokens[at].is("mod") && tokens[at + 1].kind == Kind::Word) {
                at += 1;
                continue;
            }
            let child = tokens[at + 1].text;
            let path = if name.is_empty() { child.to_string() } else { format!("{name}::{child}") };
            if tokens[at + 2].is(";") {
                let own = self.files[file].path.parent().unwrap_or(Path::new("")).to_path_buf();
                let files = match path_attribute(tokens, at) {
                    Some(given) => [own.join(&given), dir.join(&given)],
                    None => [dir.join(format!("{child}.rs")), dir.join(child).join("mod.rs")],
                };
                // One of another platform may not be there.
                if let Some(found) = files.iter().find(|f| f.is_file()) {
                    let inside = match found.file_name() {
                        Some(name) if name == "mod.rs" => found.parent().unwrap().to_path_buf(),
                        _ => dir.join(child),
                    };
                    self.add(found, &inside, path)?;
                }
                at += 3;
            } else if tokens[at + 2].is("{") {
                let end = closing(tokens, at + 2);
                self.module(tokens, at + 3..end, file, &dir.join(child), path)?;
                at = end;
            } else {
                at += 1;
            }
        }
        self.modules.entry(name).or_default().push(Module { file, range });
        Ok(())
    }

    /// The test that cargo calls `name`, or `None` if its text cannot be told, as in a module that a macro makes.
    pub fn find(&self, name: &str, base: &Path) -> Option<Found> {
        let (module, function) = name.rsplit_once("::").unwrap_or(("", name));
        let modules = self.modules.get(module)?;
        modules
            .iter()
            .find_map(|m| self.function(m, function))
            .or_else(|| modules.iter().find_map(|m| self.by_macro(m, function)))
            .map(|mut found| {
                found.file = relative(Path::new(&found.file), base);
                found
            })
    }

    fn function(&self, module: &Module, name: &str) -> Option<Found> {
        let file = &self.files[module.file];
        let tests = |f: &&Function| module.range.contains(&f.at) && f.name == name;
        let marked =
            |f: &&Function| file.tokens[f.attributes.clone()].iter().any(|t| t.text.ends_with("test"));
        let found = file.functions.iter().filter(tests).find(marked).or(file.functions.iter().find(tests))?;
        let helpers = self.helpers(module, found);
        let mut count = assertions(&file.tokens, found.body.clone(), &helpers);
        // Quickcheck's tests say with a `bool` whether they hold.
        let signature = &file.tokens[found.at..found.body.start];
        let answers = signature.windows(2).any(|t| t[0].is(">") && t[1].is("bool"));
        let constant = file.tokens[..found.body.end - 1].last().is_some_and(|t| t.is("true"));
        count += usize::from(answers && !constant);
        let panics = file.tokens[found.attributes.clone()].iter().any(|t| t.is("should_panic"));
        Some(Found {
            file: file.path.display().to_string(),
            line: file.tokens[found.at].line,
            assertions: count + usize::from(panics),
            panics,
            calls: calls(&file.tokens, found.body.clone(), &helpers),
        })
    }

    /// `check!(name, ..)`, where the macro makes a test with that name.
    fn by_macro(&self, module: &Module, name: &str) -> Option<Found> {
        let file = &self.files[module.file];
        let tokens = &file.tokens;
        let mut at = module.range.start;
        while at + 2 < module.range.end {
            if !(tokens[at].kind == Kind::Word && tokens[at + 1].is("!") && !tokens[at].is("macro_rules"))
                || tokens[at + 2].kind != Kind::Mark
            {
                at += 1;
                continue;
            }
            let end = closing(tokens, at + 2);
            if tokens[at + 2..end].iter().any(|t| t.is(name)) {
                let (of, made) = self
                    .files
                    .iter()
                    .find_map(|f| Some((f, f.macros.iter().find(|m| m.name == tokens[at].text)?)))?;
                let panics = of.tokens[made.body.clone()].iter().any(|t| t.is("should_panic"));
                let inside =
                    assertions(&of.tokens, made.body.clone(), &[]) + assertions(tokens, at + 2..end, &[]);
                return Some(Found {
                    file: file.path.display().to_string(),
                    line: tokens[at].line,
                    assertions: inside + usize::from(panics),
                    panics,
                    calls: &calls(&of.tokens, made.body.clone(), &[]) | &calls(tokens, at + 2..end, &[]),
                });
            }
            at += 3;
        }
        None
    }

    /// What a test can use of its file: functions that are no tests themselves, no methods and not inside of another one,
    /// and macros. `new` of a type that the crate has in the same file is what the test tests, and no helper.
    fn helpers(&self, module: &Module, test: &Function) -> Vec<Helper<'static>> {
        let file = &self.files[module.file];
        let of_the_crate =
            |f: &Function| !module.range.contains(&f.at) && file.impls.iter().any(|i| i.contains(&f.at));
        let hidden = |f: &Function| {
            let mut around = file.functions.iter().filter(|other| other.body.contains(&f.at));
            around.any(|other| other.at != test.at)
        };
        let is_test =
            |f: &Function| file.tokens[f.attributes.clone()].iter().any(|t| t.text.ends_with("test"));
        // A method is called with a dot, and a variable may have its name.
        let is_method = |f: &Function| file.tokens[f.at..f.body.start].iter().any(|t| t.is("self"));
        let functions =
            file.functions.iter().filter(|f| !is_test(f) && !hidden(f) && !is_method(f) && f.at != test.at);
        functions
            .filter(|f| !of_the_crate(f))
            .map(|f| Helper { name: f.name, body: f.body.clone() })
            .chain(file.macros.iter().cloned())
            .collect()
    }
}

fn functions(tokens: &[Token<'static>]) -> Vec<Function> {
    let mut found = Vec::new();
    let mut attributes = 0..0;
    let mut at = 0;
    while at < tokens.len() {
        if tokens[at].is("#") && tokens.get(at + 1).is_some_and(|t| t.is("[")) {
            let end = closing(tokens, at + 1);
            attributes =
                if attributes.end == at && !attributes.is_empty() { attributes.start..end } else { at..end };
            at = end;
            continue;
        }
        if tokens[at].is("fn") && tokens.get(at + 1).is_some_and(|t| t.kind == Kind::Word) {
            // `pub(crate) async unsafe extern "C" fn` may stand between the attributes and `fn`.
            let between = &tokens[attributes.end..at];
            let ends = ["{", "}", ";", ","].iter().any(|mark| between.iter().any(|t| t.is(mark)));
            let own = if ends { 0..0 } else { attributes.clone() };
            if let Some(body) = body(tokens, at + 2) {
                found.push(Function { name: tokens[at + 1].text, at, attributes: own, body });
            }
        }
        at += 1;
    }
    found
}

fn macros(tokens: &[Token<'static>]) -> Vec<Helper<'static>> {
    let is_rules = |t: &[Token]| t[0].is("macro_rules") && t[1].is("!") && t[2].kind == Kind::Word;
    let starts = (0..tokens.len().saturating_sub(3)).filter(|&i| is_rules(&tokens[i..]));
    starts.map(|i| Helper { name: tokens[i + 2].text, body: i + 3..closing(tokens, i + 3) }).collect()
}

/// The bodies of `impl` blocks: not `impl Trait` in a signature.
fn impls(tokens: &[Token]) -> Vec<Range<usize>> {
    let starts = |at: usize| {
        let before = at.checked_sub(1).map(|i| &tokens[i]);
        tokens[at].is("impl")
            && before.is_none_or(|t| ["{", "}", ";", "]", "unsafe"].iter().any(|mark| t.is(mark)))
    };
    (0..tokens.len()).filter(|&at| starts(at)).filter_map(|at| body(tokens, at + 1)).collect()
}

/// The names of the functions in the files that anybody may call: `pub fn`, and what a `pub trait` has.
pub fn public(files: &[PathBuf]) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    for file in files {
        let source = std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
        let tokens = lex(&source, Language::Rust);
        let mut trait_end = 0;
        // Where the qualifiers of an item start: after `pub`, and not after `pub(crate)`.
        let mut public = false;
        for at in 0..tokens.len().saturating_sub(1) {
            let token = &tokens[at];
            if token.is("pub") {
                public = !tokens[at + 1].is("(");
            } else if public && token.is("trait") {
                trait_end = body(&tokens, at + 2).map_or(trait_end, |b| b.end);
            } else if token.is("fn") && (public || at < trait_end) && tokens[at + 1].kind == Kind::Word {
                found.insert(tokens[at + 1].text.to_string());
            }
            if !["pub", "const", "async", "unsafe", "extern"].iter().any(|word| token.is(word))
                && token.kind != Kind::Text
            {
                public = false;
            }
        }
    }
    Ok(found)
}

/// `#[path = "x.rs"]` right before `mod` at `at`.
fn path_attribute(tokens: &[Token], at: usize) -> Option<String> {
    let from = at.saturating_sub(12);
    let i = (from..at)
        .rev()
        .find(|&i| tokens[i].is("path") && tokens[i + 1].is("=") && tokens[i + 2].kind == Kind::Text)?;
    if tokens[i..at].iter().any(|t| t.is(";") || t.is("}")) {
        return None;
    }
    Some(tokens[i + 2].text.trim_matches('"').to_string())
}

pub fn relative(path: &Path, base: &Path) -> String {
    path.strip_prefix(base).unwrap_or(path).display().to_string()
}

/// The doc test whose code block starts in `line` of a file.
pub fn doc_test(source: &str, file: &str, line: usize) -> Option<Found> {
    let source = source.lines().skip(line - 1);
    let mark = ["///", "//!"]
        .into_iter()
        .find(|mark| source.clone().next().is_some_and(|l| l.trim_start().starts_with(mark)));
    // A block that nothing closes ends with its comment.
    let mut lines =
        source.take_while(|l| mark.is_none_or(|mark| l.trim_start().starts_with(mark))).map(without_marks);
    let fence = lines.next()?;
    let info = fence.strip_prefix("```").or(fence.strip_prefix("~~~"))?.to_string();
    let code: Vec<_> = lines
        .take_while(|l| !l.starts_with("```") && !l.starts_with("~~~"))
        .map(|l| l.strip_prefix("# ").unwrap_or(l))
        .collect();
    let code = code.join("\n");
    let tokens = lex(&code, Language::Rust);
    let panics = info.contains("should_panic");
    let helpers = functions_of(&tokens);
    let count = assertions(&tokens, 0..tokens.len(), &helpers) + usize::from(panics);
    let calls = calls(&tokens, 0..tokens.len(), &helpers);
    Some(Found { file: file.to_string(), line, assertions: count, panics, calls })
}

fn functions_of<'a>(tokens: &[Token<'a>]) -> Vec<Helper<'a>> {
    let is_fn = |i: usize| tokens[i].is("fn") && tokens.get(i + 1).is_some_and(|t| t.kind == Kind::Word);
    (0..tokens.len())
        .filter(|&i| is_fn(i))
        .filter_map(|i| Some(Helper { name: tokens[i + 1].text, body: body(tokens, i + 2)? }))
        .collect()
}

/// A line of documentation without what makes it one.
fn without_marks(line: &str) -> &str {
    let line = line.trim_start();
    let text = ["///", "//!", "*"].iter().find_map(|mark| line.strip_prefix(mark)).unwrap_or(line);
    text.strip_prefix(' ').unwrap_or(text).trim_start()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    /// A crate with one file, or several with `path: text`.
    fn target(name: &str, files: &[(&str, &str)]) -> (Target, PathBuf) {
        let dir = directory(name, files);
        (Target::read(&dir.join(files[0].0)).unwrap(), dir)
    }

    fn count(name: &str, source: &str, test: &str) -> Option<(usize, bool)> {
        let (target, dir) = target(name, &[("src/lib.rs", source)]);
        target.find(test, &dir).map(|f| (f.assertions, f.panics))
    }

    #[test]
    fn modules_in_files_and_in_line() {
        let (target, dir) = target(
            "modules",
            &[
                (
                    "src/lib.rs",
                    "mod a; mod b { #[test] fn t() { assert!(1); assert!(2); } mod c; }\n#[path = \"other.rs\"] mod d;",
                ),
                ("src/a.rs", "mod x;\n\n#[test]\nfn t() { assert!(true) }"),
                ("src/a/x.rs", "#[test] fn t() {}"),
                ("src/b/c/mod.rs", "#[test] fn t() { assert_eq!(1, 1); }"),
                ("src/other.rs", "#[test] fn t() { assert_ne!(1, 2); }"),
            ],
        );
        let place = |name| target.find(name, &dir).map(|f| (f.file, f.line, f.assertions));
        assert_eq!(place("a::t"), Some(("src/a.rs".into(), 4, 1)));
        assert_eq!(place("a::x::t"), Some(("src/a/x.rs".into(), 1, 0)));
        assert_eq!(place("b::t"), Some(("src/lib.rs".into(), 1, 2)));
        assert_eq!(place("b::c::t"), Some(("src/b/c/mod.rs".into(), 1, 1)));
        assert_eq!(place("d::t"), Some(("src/other.rs".into(), 1, 1)));
        assert_eq!(place("d::u"), None);
        assert_eq!(place("e::t"), None);
    }

    #[test]
    fn a_helper_counts_once() {
        let source = "fn check(x: i32) { assert!(x > 0); more(x); } fn more(x: i32) { assert!(x > 1) } fn unused() { assert!(false) }
            #[test] fn t() { check(2); check(3); let unused = 1; itertools::assert_equal([1], [1]); }";
        assert_eq!(count("helper", source, "t"), Some((3, false)));
    }

    #[test]
    fn a_helper_in_the_test_counts_once() {
        let source = "#[test] fn t() { fn assert_default<T>() { assert!(true) } assert_default::<u8>(); assert_default::<u16>(); }";
        assert_eq!(count("inside", source, "t"), Some((1, false)));
    }

    #[test]
    fn a_helper_in_another_test_is_unknown() {
        let source = "#[test] fn s() { fn expect(x: u8) { assert!(x > 1) } expect(2); }
            #[test] fn t() { #[expect(clippy::all)] let x = 1; assert_eq!(x, 1); }";
        assert_eq!(count("nested", source, "t"), Some((1, false)));
    }

    #[test]
    fn a_method_is_no_helper() {
        let source = "impl S { fn first(&self) { assert!(1); } } #[test] fn t() { let (first, x) = y; assert!(first); }";
        assert_eq!(count("method", source, "t"), Some((1, false)));
    }

    #[test]
    fn a_function_of_the_crates_types_is_no_helper() {
        let source = "impl S { pub fn new() -> S { assert!(1); S::with(2) } pub fn with(x: u8) {} }
            mod tests { impl Own { fn made() { assert!(2); } } #[test] fn t() { S::new(); Own::made(); assert!(3); } }";
        let (target, dir) = target("crate", &[("src/lib.rs", source)]);
        let found = target.find("tests::t", &dir).unwrap();
        assert_eq!(
            (found.assertions, found.calls.contains("new"), found.calls.contains("with")),
            (2, true, false)
        );
    }

    #[test]
    fn another_test_is_no_helper() {
        let source = "#[test] fn insert() { assert!(1); } #[test] fn t() { insert(1); assert!(2); }";
        assert_eq!(count("other", source, "t"), Some((1, false)));
    }

    #[test]
    fn a_panic_is_an_assertion() {
        assert_eq!(count("panic", "#[test] #[should_panic = \"x\"] fn t() { f(); }", "t"), Some((1, true)));
        assert_eq!(
            count("panic", "#[should_panic] #[test] fn s() {} #[test] fn t() { }", "t"),
            Some((0, false))
        );
    }

    #[test]
    fn a_test_that_a_macro_makes() {
        let source = "macro_rules! oob { ($n:ident, $a:expr) => { #[test] #[should_panic] fn $n() { assert!($a > 0); } } }\noob!(t, 1);\noob!(u, 2);";
        assert_eq!(count("macro", source, "u"), Some((2, true)));
        assert_eq!(count("macro", source, "v"), None);
    }

    #[test]
    fn a_property_says_whether_it_holds() {
        let source = "quickcheck! { fn a(x: Vec<u8>) -> bool { x.len() < 9 } fn b(x: u8) -> bool { assert!(x < 3); true } fn c(x: u8) -> TestResult { TestResult::must_fail(move || f(x)) } }";
        assert_eq!(count("property", source, "a"), Some((1, false)));
        assert_eq!(count("property", source, "b"), Some((1, false)));
        assert_eq!(count("property", source, "c"), Some((1, false)));
    }

    #[test]
    fn what_looks_like_a_call() {
        let source = "macro_rules! m { ($n:ident, $f:ident) => { #[test] fn $n() { let all: Vec<u8> = a.$f(1); b::<u8>(); } } }\nm!(t, c);";
        let (target, dir) = target("no-call", &[("src/lib.rs", source)]);
        let calls = target.find("t", &dir).unwrap().calls;
        assert!(calls.contains("b"));
        assert!(["n", "f", "all"].iter().all(|name| !calls.contains(*name)), "{calls:?}");
    }

    #[test]
    fn what_a_test_calls() {
        let source = "fn check(m: Map) { m.first::<u8>(); } fn other() { m.second() }
            #[test] fn t() { check(Map::new(1)); let third: u8 = 2; each(Map::fourth); s.fifth = third; }";
        let (target, dir) = target("calls", &[("src/lib.rs", source)]);
        let calls = target.find("t", &dir).unwrap().calls;
        assert_eq!(
            calls.iter().map(String::as_str).collect::<Vec<_>>(),
            ["check", "each", "first", "fourth", "new"]
        );
    }

    #[test]
    fn what_anybody_may_call() {
        let source = "pub const unsafe fn a() {} pub(crate) fn b() {} fn c() {} pub struct S { x: fn(u8) }
            pub trait T { fn d(&self); fn e() { fn inside() {} } } trait U { fn f(); } pub extern \"C\" fn g() {}";
        let dir = directory("public", &[("a.rs", source)]);
        let found = public(&[dir.join("a.rs")]).unwrap();
        assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), ["a", "d", "e", "g", "inside"]);
    }

    #[test]
    fn a_doc_test_ends_with_its_block() {
        let source = "/// Text\n    /// ```should_panic\n    /// # use x;\n    /// # assert!(a);\n    /// assert_eq!(b, \"assert!\");\n    /// ```\n    /// ```\n    /// assert!(c);\n    /// ```\n";
        let found = doc_test(source, "src/a.rs", 2).unwrap();
        assert_eq!((found.assertions, found.panics), (3, true));
        assert_eq!(doc_test(source, "src/a.rs", 7).unwrap().assertions, 1);
        assert_eq!(doc_test(source, "src/a.rs", 1), None);
    }

    /// As rustdoc has it: the text ends, and the block with it.
    #[test]
    fn a_doc_test_ends_with_its_comment() {
        let source = "/// ```\n/// assert!(a);\n#[inline]\npub fn f() { assert!(b); }\n/// ```\n/// assert!(c);\n/// ```\n";
        assert_eq!(doc_test(source, "src/a.rs", 1).unwrap().assertions, 1);
    }
}
