//! Runs the tests in `pending/`, which must not pass, and must be stopped by what exclusions.toml says.
//!
//! They are a package of their own, made here of the port's `package.blood`, its library and these tests. So a test that
//! does not compile stands in nobody's way, and it runs like the others as soon as it does.

use crate::blood;
use crate::port::Port;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// What is wrong with the pending tests.
pub fn run(port: &Port, compiler: &Path, work: &Path) -> Result<Vec<String>, String> {
    if port.pending.is_empty() {
        return Ok(Vec::new());
    }
    let package = work.join("pending");
    make_package(port, &package).map_err(|error| format!("{}: {error}", package.display()))?;
    let out = Command::new(compiler)
        .current_dir(&package)
        .args(["test", "--dev", "--all-errors", "--db"])
        .arg(work.join("pending-db"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{}: {error}", compiler.display()))?;
    let said = [out.stdout, out.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
    judge(port, &said)
}

/// The files of the package. What is there already and equal stays as it is, so that Blood need not look at it again.
fn make_package(port: &Port, package: &Path) -> std::io::Result<()> {
    let mut files = vec![("package.blood".into(), port.dir.join("package.blood"))];
    for from in blood::files(&port.dir.join("rust-out"), "a")
        .into_iter()
        .chain(blood::files(&port.dir.join("rust-out"), "json"))
        .flatten()
    {
        files.push((Path::new("rust-out").join(from.file_name().unwrap()), from));
    }
    let source = port.dir.join("src");
    for from in blood::files(&source, "blood").into_iter().flatten().filter(|f| blood::is_support(f)) {
        files.push((Path::new("src").join(from.strip_prefix(&source).unwrap()), from));
    }
    let source = port.dir.join("pending");
    for from in blood::files(&source, "blood").into_iter().flatten() {
        files.push((Path::new("src").join(from.strip_prefix(&source).unwrap()), from));
    }
    // A test that has moved to `src/` since the last run.
    for old in blood::files(&package.join("src"), "blood").into_iter().flatten() {
        if !files.iter().any(|(to, _)| package.join(to) == old) {
            std::fs::remove_file(old)?;
        }
    }
    for (to, from) in files {
        let to = package.join(to);
        std::fs::create_dir_all(to.parent().unwrap())?;
        let text = std::fs::read(&from)?;
        if std::fs::read(&to).is_ok_and(|old| old == text) {
            continue;
        }
        std::fs::write(to, text)?;
    }
    // The view names the Rust files it was made from, by their place beside the library.
    let bridge = package.join("bridge");
    if !bridge.exists() {
        std::os::unix::fs::symlink(std::fs::canonicalize(port.dir.join("bridge"))?, bridge)?;
    }
    Ok(())
}

fn judge(port: &Port, said: &str) -> Result<Vec<String>, String> {
    let names: Vec<_> = port.pending.iter().map(|t| t.name.as_str()).collect();
    let reasons = reasons(said, &names);
    let total = said
        .lines()
        .rev()
        .find_map(|l| l.trim_start_matches("ok ").strip_prefix("listed="))
        .ok_or(format!("Blood did not run the tests in `pending/`:\n{said}"))?;
    let number = |key: &str| {
        total.split_whitespace().find_map(|p| p.strip_prefix(key)?.strip_prefix('=')?.parse::<usize>().ok())
    };
    if number("picked") != Some(names.len()) {
        return Err(format!(
            "Blood refused `pending/` as a whole. A name that is not there at all does that, as in `crate.missing()`: write `value.missing()`, or say `untranslated` in exclusions.toml.\n{said}"
        ));
    }
    let mut errors = Vec::new();
    for exclusion in &port.exclusions {
        let mut used = vec![false; exclusion.stops.len()];
        for name in exclusion.tests.iter().filter(|n| names.contains(&n.as_str())) {
            let Some(said) = reasons.get(name.as_str()) else {
                errors.push(format!(
                    "`{name}` passes now: move it from `pending/` to `src/`, and out of exclusions.toml"
                ));
                continue;
            };
            for reason in said {
                let known = exclusion.stops.iter().position(|stop| reason.contains(stop));
                match known {
                    Some(i) => used[i] = true,
                    None => errors.push(format!("`{name}` is stopped by something that exclusions.toml does not name for `{}`: {reason}", exclusion.gap)),
                }
            }
        }
        for (stop, _) in exclusion.stops.iter().zip(used).filter(|(_, used)| !used) {
            errors.push(format!(
                "exclusions.toml: `{stop}` stops none of the tests with the gap `{}` any more",
                exclusion.gap
            ));
        }
    }
    let stopped = number("failed").unwrap_or(0) + number("refused").unwrap_or(0);
    if stopped != reasons.len() {
        return Err(format!(
            "{stopped} pending tests did not pass, but only {} of them are named in what Blood said:\n{said}",
            reasons.len()
        ));
    }
    Ok(errors)
}

/// Why each test did not pass: every line that says `rejected` or `unsupported`, or how the run failed.
fn reasons<'a>(said: &str, names: &[&'a str]) -> BTreeMap<&'a str, Vec<String>> {
    // `refused map.name: [check] rejected ..`, and `map.name (depth 0, Direct) native` followed by `  fail ..`
    let named = |text: &str| {
        names
            .iter()
            .find(|n| {
                text == **n || text.strip_suffix(**n).is_some_and(|before| before.ends_with(['.', ':']))
            })
            .copied()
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
            if let Some(reason) = line.strip_prefix("  fail ") {
                failing = true;
                found.entry(name).or_default().push(reason.to_string());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::Test;
    use crate::port::{Exclusion, Kind, Upstream};

    fn port(stops: &[&str]) -> Port {
        let test = |name: &str| Test {
            name: name.into(),
            file: "p".into(),
            line: 1,
            assertions: 0,
            calls: Default::default(),
            differs: None,
            skipped: false,
        };
        Port {
            name: "a".into(),
            dir: "a".into(),
            upstream: Upstream::default(),
            entries: Vec::new(),
            exclusions: vec![Exclusion {
                kind: Kind::Gap,
                tests: vec!["m::one".into(), "m::two".into()],
                gap: "g".into(),
                stops: stops.iter().map(|s| s.to_string()).collect(),
                untranslated: None,
            }],
            passing: Vec::new(),
            pending: vec![test("m::one"), test("m::two")],
            by_hand: Vec::new(),
            errors: Vec::new(),
        }
    }

    const REFUSED: &str = "query-v2 test scope=workspace
m::one (depth 0, Direct) unprepared
refused app.m::one: [check] rejected dot_call: no method `.as_slice` on `M` (m::one) at src/m.blood:1:2 (expr 3)
 --> src/m.blood:1:2
  |
1 | test
  hint: use
[check] rejected dot_call: no method `.typo` on `M` (m::one) at src/m.blood:1:9 (expr 4)
";
    const FAILED: &str = "app.m::two (depth 0, Direct) native
  fail cases=1: blood failure: assert failed in a:m::two (src/m.blood:2)
2 != 3
  rerun: blood test
";

    #[test]
    fn each_reason_must_be_known_and_each_stop_used() {
        let said =
            format!("{REFUSED}{FAILED}listed=0 picked=2 executed=1 passed=0 failed=1 skipped=0 refused=1\n");
        assert_eq!(judge(&port(&["as_slice", "typo", "2 != 3"]), &said).unwrap(), [""; 0]);
        let errors = judge(&port(&["as_slice", "2 != 3", "gone"]), &said).unwrap();
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(errors[0].starts_with("`m::one` is stopped by something that exclusions.toml does not name for `g`: [check] rejected dot_call: no method `.typo`"), "{errors:#?}");
        assert_eq!(errors[1], "exclusions.toml: `gone` stops none of the tests with the gap `g` any more");
    }

    #[test]
    fn what_stops_another_one_too_counts_for_it() {
        let said = format!(
            "{REFUSED}refused app.m::two: same as above\nlisted=0 picked=2 executed=0 passed=0 failed=0 skipped=0 refused=2\n"
        );
        assert_eq!(judge(&port(&["as_slice", "typo"]), &said).unwrap(), [""; 0]);
        let errors = judge(&port(&["as_slice"]), &said).unwrap();
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(errors[1].starts_with("`m::two` is stopped by something"), "{errors:#?}");
    }

    #[test]
    fn one_that_passes_is_an_error() {
        let said = format!("{FAILED}listed=0 picked=2 executed=2 passed=1 failed=1 skipped=0 refused=0\n");
        assert_eq!(
            judge(&port(&["2 != 3"]), &said).unwrap(),
            ["`m::one` passes now: move it from `pending/` to `src/`, and out of exclusions.toml"]
        );
    }

    #[test]
    fn a_refusal_of_all_is_no_result() {
        let said = "refused request: [load] rejected unbound_name: x\nlisted=0 picked=0 executed=0 passed=0 failed=0 skipped=0 refused=1\n";
        assert!(judge(&port(&["x"]), said).unwrap_err().starts_with("Blood refused `pending/` as a whole."));
        assert!(
            judge(&port(&["x"]), "no such option").unwrap_err().starts_with("Blood did not run the tests")
        );
    }

    #[test]
    fn one_that_is_not_named_is_no_success() {
        let said = format!("{FAILED}listed=0 picked=2 executed=1 passed=0 failed=1 skipped=0 refused=1\n");
        assert!(
            judge(&port(&["2 != 3"]), &said)
                .unwrap_err()
                .starts_with("2 pending tests did not pass, but only 1")
        );
    }
}
