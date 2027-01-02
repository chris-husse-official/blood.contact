//! Runs the tests in `pending/`, which must not pass, and must be stopped by what exclusions.toml says.
//!
//! They are a package of their own, made here of the port's `package.blood`, its library and these tests. So a test that
//! does not compile stands in nobody's way, and it runs like the others as soon as it does.

use crate::blood;
use crate::outcome::{self, Counts, reasons};
use crate::port::Port;
use std::path::Path;

/// What is wrong with the pending tests.
pub fn run(port: &Port, compiler: &Path, work: &Path) -> Result<Vec<String>, String> {
    if port.pending.is_empty() {
        return Ok(Vec::new());
    }
    let package = work.join("pending");
    make_package(port, &package).map_err(|error| format!("{}: {error}", package.display()))?;
    let said =
        outcome::blood(compiler, &package, &work.join("pending-db"), &["test", "--dev", "--all-errors"])?;
    judge(port, &said)
}

/// The files of the package.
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
    // A test that has moved to `src/` since the last run goes away.
    blood::mirror(package, &files)?;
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
    let counts = Counts::read(said).ok_or(format!("Blood did not run the tests in `pending/`:\n{said}"))?;
    if counts.picked != names.len() {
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
    let stopped = counts.stopped();
    if stopped != reasons.len() {
        return Err(format!(
            "{stopped} pending tests did not pass, but only {} of them are named in what Blood said:\n{said}",
            reasons.len()
        ));
    }
    Ok(errors)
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
