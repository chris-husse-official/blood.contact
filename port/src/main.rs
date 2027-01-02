//! Keeps the ports of Rust crates honest: every test of a crate has its test in Blood, or a reason why it has none.
//! `docs/add-crate.md` says how a port is laid out and what the rules are.

mod blood;
mod count;
mod coverage;
mod features;
mod import;
mod lex;
mod outcome;
mod pending;
mod port;
mod ratchet;
mod rust;
mod toml;
mod upstream;

use port::{Kind, Port};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const COVERAGE: &str = "docs/coverage.md";

const USAGE: &str =
    "usage: port list <crate> <work>                make <crate>/upstream.tests from the crate's own source
       port check [<crate>]                     compare the tests with it
       port pending <crate> <compiler> <work>   run the tests in <crate>/pending, which must not pass
       port import <dir> <compiler> <work>      run the tests of an imported crate, whose stages in ratchet.tests never fall
       port ratchet <dir>...                    after all their tests have passed: none may be gone, new ones are added
       port features [<word>...]                check features.toml, or show what fits: an id, `status=no`, `crate=lru`
       port coverage                            write docs/coverage.md
in the directory with gaps.toml";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match run(Path::new("."), &args) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            eprintln!("{}", errors.join("\n"));
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path, args: &[&str]) -> Result<String, Vec<String>> {
    match args {
        ["list", name, work] => {
            list(root, name, &absolute(work)?).map_err(|error| vec![format!("port-list {name}: {error}")])
        }
        ["check"] => {
            let names = port::all(root).map_err(|error| vec![error])?;
            Ok(names
                .iter()
                .map(|name| check(root, name).map(|p| summary(&p)))
                .collect::<Result<Vec<_>, _>>()?
                .join("\n"))
        }
        ["check", name] => check(root, name).map(|p| summary(&p)),
        ["pending", name, compiler, work] => {
            let port = check(root, name)?;
            let errors = pending::run(&port, &absolute(compiler)?, &absolute(work)?)
                .map_err(|error| vec![format!("{name}: {error}")])?;
            if !errors.is_empty() {
                return Err(errors.iter().map(|error| format!("{name}: {error}")).collect());
            }
            Ok(format!(
                "{name}: {} pending tests are stopped by the gaps that exclusions.toml names",
                port.pending.len()
            ))
        }
        ["import", dir, compiler, work] => import::run(root, dir, &absolute(compiler)?, &absolute(work)?),
        ["ratchet", dirs @ ..] if !dirs.is_empty() => {
            let said = dirs.iter().map(|dir| ratchet::advance(&root.join(dir)));
            Ok(said.collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["features"] => features::check(root),
        ["features", words @ ..] => features::find(root, words),
        ["coverage"] => coverage(root),
        _ => Err(vec![USAGE.to_string()]),
    }
}

fn absolute(path: &str) -> Result<PathBuf, Vec<String>> {
    std::path::absolute(path).map_err(|error| vec![format!("{path}: {error}")])
}

fn list(root: &Path, name: &str, work: &Path) -> Result<String, String> {
    let dir = root.join(name);
    let upstream = port::upstream(&dir)?;
    std::fs::create_dir_all(work).map_err(|error| format!("{}: {error}", work.display()))?;
    let entries = upstream::list(&upstream, work)?;
    let path = dir.join("upstream.tests");
    std::fs::write(&path, upstream::write(name, &upstream, &entries))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let lost: Vec<_> =
        entries.iter().filter(|e| e.found.is_none()).map(|e| format!("\n  {}", e.name)).collect();
    let mut said = format!("{}: {} tests", path.display(), entries.len());
    if !lost.is_empty() {
        said.push_str(&format!(
            "\nThe text of these was not found, so their assertions are not counted:{}",
            lost.concat()
        ));
    }
    Ok(said)
}

fn check(root: &Path, name: &str) -> Result<Port, Vec<String>> {
    let port =
        port::gaps(root).and_then(|gaps| Port::read(root, name, &gaps)).map_err(|error| vec![error])?;
    if port.errors.is_empty() {
        Ok(port)
    } else {
        Err(port.errors.iter().map(|error| format!("{name}: {error}")).collect())
    }
}

fn summary(port: &Port) -> String {
    format!(
        "{} {}: {} tests in Rust: {} in Blood, {} stopped by gaps, {} internal, {} only for Rust, {} not on this target",
        port.name,
        port.upstream.version,
        port.entries.len(),
        port.passing.len(),
        port.count(Kind::Gap),
        port.count(Kind::Internal),
        port.count(Kind::RustOnly),
        port.count(Kind::Target)
    )
}

fn coverage(root: &Path) -> Result<String, Vec<String>> {
    let (text, said) = coverage_text(root)?;
    let path = root.join(COVERAGE);
    std::fs::write(&path, text).map_err(|error| vec![format!("{}: {error}", path.display())])?;
    Ok(said)
}

/// What belongs into docs/coverage.md, and a line for each crate.
fn coverage_text(root: &Path) -> Result<(String, String), Vec<String>> {
    let names = port::all(root).map_err(|error| vec![error])?;
    let ports = names.iter().map(|name| check(root, name)).collect::<Result<Vec<_>, _>>()?;
    let gaps = port::gaps(root).map_err(|error| vec![error])?;
    let others = port::others_by_hand(root, &gaps).map_err(|error| vec![error])?;
    let before = std::fs::read_to_string(root.join(COVERAGE)).unwrap_or_default();
    let mut errors = coverage::fallen(&before, &ports);
    errors.extend(
        coverage::unused(&ports, &others, &gaps)
            .iter()
            .map(|gap| format!("gaps.toml: `{gap}` stops no test and explains no function: remove it")),
    );
    if !errors.is_empty() {
        return Err(errors);
    }
    let said = ports.iter().map(summary).collect::<Vec<_>>().join("\n");
    Ok((coverage::write(&ports, &others, &gaps), said))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The website takes its counts from this file.
    #[test]
    fn the_coverage_is_up_to_date() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (text, _) = coverage_text(&root).unwrap_or_else(|errors| panic!("{}", errors.join("\n")));
        let there = std::fs::read_to_string(root.join(COVERAGE)).unwrap();
        assert!(text == there, "{COVERAGE} is not what the ports are now: `just coverage` writes it");
    }
}
