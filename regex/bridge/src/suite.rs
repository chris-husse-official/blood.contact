//! The cases in `testdata/`, and what runs them, as in `tests/lib.rs` of the crate. What a case asks of a regex is done in Blood.

use regex_test::{
    CompiledRegex, Match, MatchKind, RegexTest, RegexTests, SearchKind, Span, TestResult, TestRunner,
};

/// What a case says that needs to be known to search.
///
/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub struct Case {
    /// What to ask, as `find`.
    pub additional_name: String,
    pub full_name: String,
    pub regexes: Vec<String>,
    pub haystack: Vec<u8>,
    pub bounds: (usize, usize),
    pub match_limit: Option<usize>,
    pub anchored: bool,
    pub case_insensitive: bool,
    pub unicode: bool,
    pub utf8: bool,
    pub line_terminator: u8,
    pub leftmost: bool,
    pub overlapping: bool,
    pub leftmost_first: bool,
    pub match_all: bool,
}

/// What a regex found in a case.
///
/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub enum Found {
    /// The case asks something that this type can't do.
    Skip,
    NoCompile(String),
    Matched(bool),
    Which(Vec<u64>),
    Matches(Vec<(u64, u64)>),
    /// For each match its groups: where one is, or an end before its start if it didn't match.
    Captures(Vec<Vec<(u64, u64)>>),
}

fn suite() -> anyhow::Result<RegexTests> {
    let mut tests = RegexTests::new();
    macro_rules! load {
        ($($name:literal)*) => {
            $(tests.load_slice($name, include_bytes!(concat!("../testdata/", $name, ".toml")))?;)*
        };
    }
    load! {
        "anchored" "bytes" "crazy" "crlf" "earliest" "empty" "expensive" "flags" "iter" "leftmost-all" "line-terminator" "misc"
        "multiline" "no-unicode" "overlapping" "regression" "set" "substring" "unicode" "utf8" "word-boundary"
        "word-boundary-special" "fowler/basic" "fowler/nullsubexpr" "fowler/repetition"
    }
    Ok(tests)
}

fn case(test: &RegexTest) -> Case {
    Case {
        additional_name: test.additional_name().to_string(),
        full_name: test.full_name().to_string(),
        regexes: test.regexes().to_vec(),
        haystack: test.haystack().to_vec(),
        bounds: (test.bounds().start, test.bounds().end),
        match_limit: test.match_limit(),
        anchored: test.anchored(),
        case_insensitive: test.case_insensitive(),
        unicode: test.unicode(),
        utf8: test.utf8(),
        line_terminator: test.line_terminator(),
        leftmost: matches!(test.search_kind(), SearchKind::Leftmost),
        overlapping: matches!(test.search_kind(), SearchKind::Overlapping),
        leftmost_first: matches!(test.match_kind(), MatchKind::LeftmostFirst),
        match_all: matches!(test.match_kind(), MatchKind::All),
    }
}

fn result(found: &Found) -> TestResult {
    let span = |&(start, end): &(u64, u64)| Span { start: start as usize, end: end as usize };
    match found {
        Found::Skip | Found::NoCompile(_) => TestResult::skip(),
        Found::Matched(yes) => TestResult::matched(*yes),
        Found::Which(ids) => TestResult::which(ids.iter().map(|id| *id as usize)),
        Found::Matches(all) => TestResult::matches(all.iter().map(|m| Match { id: 0, span: span(m) })),
        Found::Captures(all) => TestResult::captures(all.iter().map(|groups| {
            let spans = groups.iter().map(|group| (group.0 <= group.1).then(|| span(group)));
            regex_test::Captures::new(0, spans).unwrap()
        })),
    }
}

/// Asks `run` each of `questions` about each case, and says which answers are wrong, or nothing if all are right.
///
/// By hand: crate-traits.
#[cfg_attr(blood, blood::visible)]
pub fn run_suite(questions: &[String], mut run: impl FnMut(Case) -> Found) -> String {
    let names: Vec<&str> = questions.iter().map(String::as_str).collect();
    let mut runner = TestRunner::new().unwrap();
    runner.expand(&names, |test| test.compiles()).test_iter(suite().unwrap().iter(), |test, _| {
        Ok(match run(case(test)) {
            Found::Skip => CompiledRegex::skip(),
            Found::NoCompile(why) => anyhow::bail!(why),
            found => CompiledRegex::compiled(move |_| result(&found)),
        })
    });
    let wrong = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runner.assert()));
    wrong.err().map_or(String::new(), |said| match said.downcast::<String>() {
        Ok(said) => *said,
        Err(_) => "a panic without a text".to_string(),
    })
}
