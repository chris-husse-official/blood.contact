//! Runs `blood`, and reads what `blood test` says of each test.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// What `blood` says on both streams, when it runs in `package` with these arguments and a database of its own.
pub fn blood(compiler: &Path, package: &Path, db: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(compiler)
        .current_dir(package)
        .args(args)
        .arg("--db")
        .arg(db)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{}: {error}", compiler.display()))?;
    Ok([out.stdout, out.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat())
}

/// The last line of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub picked: usize,
    pub passed: usize,
    pub failed: usize,
    pub refused: usize,
}

impl Counts {
    /// `None` if Blood did not come to the end, or ran no tests at all.
    pub fn read(said: &str) -> Option<Counts> {
        let total = said.lines().rev().find_map(|l| l.trim_start_matches("ok ").strip_prefix("listed="))?;
        let number = |key: &str| {
            total.split_whitespace().find_map(|p| p.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
        };
        Some(Counts {
            picked: number("picked")?,
            passed: number("passed").unwrap_or(0),
            failed: number("failed").unwrap_or(0),
            refused: number("refused").unwrap_or(0),
        })
    }

    pub fn stopped(self) -> usize {
        self.failed + self.refused
    }
}

/// How a run ends that is not a pass, as the line under the name of the test says it.
const ENDS: [&str; 5] = ["fail", "timeout", "crash", "gap", "drift"];

/// Whether a reason of [`reasons`] is that the test does not compile.
pub fn is_refusal(reason: &str) -> bool {
    reason.starts_with('[')
}

/// Why each test did not pass: every line that says `rejected` or `unsupported`, or how the run failed.
pub fn reasons<'a>(said: &str, names: &[&'a str]) -> BTreeMap<&'a str, Vec<String>> {
    // `refused map.name: [check] rejected ..`, and `map.name (depth 0, Direct) native` followed by `  fail ..`. The name of
    // one test can be the end of another's: the longest is meant.
    let named = |text: &str| {
        let fits = names.iter().filter(|n| {
            text == **n || text.strip_suffix(**n).is_some_and(|before| before.ends_with(['.', ':']))
        });
        fits.max_by_key(|n| n.len()).copied()
    };
    let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut current = None;
    let mut failing = false;
    let mut refused = None;
    for line in said.lines() {
        if let Some(name) = line.strip_prefix("refused ").and_then(|l| l.strip_suffix(": same as above")) {
            let above = refused.and_then(|above| found.get(above)).cloned();
            (current, failing) = (None, false);
            if let (Some(name), Some(above)) = (named(name), above) {
                found.insert(name, above);
            }
            continue;
        }
        if let Some((name, reason)) = line.strip_prefix("refused ").and_then(|l| l.split_once(": [")) {
            current = named(name);
            refused = current;
            failing = false;
            if let Some(name) = current {
                found.entry(name).or_default().push(format!("[{reason}"));
            }
        } else if let Some((name, _)) = line.split_once(" (depth ") {
            current = named(name);
            failing = false;
        } else if let Some(name) = current {
            if let Some(reason) = ended(line) {
                failing = true;
                found.entry(name).or_default().push(reason);
            } else if failing {
                // What the failure says goes on until the next test.
                let last = found.get_mut(name).unwrap().last_mut().unwrap();
                last.push('\n');
                last.push_str(line);
            } else if line.starts_with('[')
                && (line.contains("] rejected ") || line.contains("] unsupported "))
            {
                found.entry(name).or_default().push(line.to_string());
            }
        }
    }
    found
}

/// `cases=1: assert failed ..` of a failure. Of the other ends the word stays, as nothing else says what it was.
fn ended(line: &str) -> Option<String> {
    let line = line.strip_prefix("  ")?;
    let (end, rest) = line.split_once(' ')?;
    if !ENDS.contains(&end) || !rest.starts_with("cases=") {
        return None;
    }
    Some(if end == "fail" { rest } else { line }.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_end_of_a_run_is_one() {
        let said = "query-v2 test scope=workspace
app.a::one (depth 0, Direct) native
  timeout cases=1: case timed out after 30000 ms
  rerun: blood test
app.two (depth 0, Direct) native
  crash cases=1: signal 11
app.ok (depth 0, Direct) native
  pass cases=1
  fail is a word that it prints
listed=0 picked=3 executed=3 passed=1 failed=2 skipped=0 refused=0
";
        let found = reasons(said, &["one", "a::one", "two", "ok"]);
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), ["a::one", "two"]);
        assert!(found["a::one"][0].starts_with("timeout cases=1") && found["two"][0].starts_with("crash "));
        let counts = Counts { picked: 3, passed: 1, failed: 2, refused: 0 };
        assert_eq!(Counts::read(said), Some(counts));
        assert_eq!(Counts::read("no such option"), None);
    }
}
