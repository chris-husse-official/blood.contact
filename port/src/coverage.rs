//! `docs/coverage.md`: what of each crate is proven.

use crate::port::{Gaps, Kind, Port};
use std::fmt::Write as _;

/// `others` is what other bridges have by hand, each with its gap.
pub fn write(ports: &[Port], others: &[(String, String)], gaps: &Gaps) -> String {
    let mut text = "# Coverage

Made by `just coverage` from the directories of the crates, never by hand. How it is counted is in [add-crate.md](add-crate.md).

A test of the crate passes from Blood, or is stopped by a gap, or calls something private, or checks something that only Rust has, or is not for this target.

| Crate | Version | Tests | Pass | Gap | Internal | Rust only | Target | By hand |
|---|---|---:|---:|---:|---:|---:|---:|---:|
"
    .to_string();
    for port in ports {
        let [gap, internal, rust_only, target] =
            [Kind::Gap, Kind::Internal, Kind::RustOnly, Kind::Target].map(|kind| port.count(kind));
        let row =
            [port.entries.len(), port.passing.len(), gap, internal, rust_only, target, port.by_hand.len()]
                .map(|n| n.to_string())
                .join(" | ");
        writeln!(text, "| {} | {} | {row} |", port.name, port.upstream.version).unwrap();
    }
    text.push_str("\n`By hand` counts the functions and types in the bridge that `blood::expose` does not make.\n\n## Gaps\n\nHere it counts those of all bridges, also of crates whose own tests are not ported.\n\n| Gap | Tests | By hand | What is missing |\n|---|---:|---:|---|\n");
    let mut rows: Vec<_> = gaps
        .iter()
        .map(|(name, gap)| {
            let tests: usize = ports
                .iter()
                .flat_map(|p| &p.exclusions)
                .filter(|e| e.kind == Kind::Gap && e.gap == *name)
                .map(|e| e.tests.len())
                .sum();
            let by_hand =
                ports.iter().flat_map(|p| &p.by_hand).chain(others).filter(|(_, g)| g == name).count();
            let state = if gap.text("given_up").is_some() { "Given up for now. " } else { "" };
            (tests, by_hand, name, format!("{state}{}", gap.text("what").unwrap_or("")))
        })
        .collect();
    rows.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(b.2)));
    for (tests, by_hand, name, what) in rows {
        writeln!(text, "| `{name}` | {tests} | {by_hand} | {what} |").unwrap();
    }
    text
}

/// Crates of which fewer tests pass than `old` says, or that are gone.
pub fn fallen(old: &str, ports: &[Port]) -> Vec<String> {
    let mut found = Vec::new();
    let rows = old.lines().take_while(|l| !l.starts_with("## ")).filter_map(|l| {
        let cells: Vec<_> = l.strip_prefix('|')?.split('|').map(str::trim).collect();
        Some((cells.first()?.to_string(), cells.get(3)?.parse::<usize>().ok()?))
    });
    for (name, before) in rows {
        let now = ports.iter().find(|p| p.name == name).map_or(0, |p| p.passing.len());
        if now < before {
            found.push(format!("{name}: {now} tests pass, and {before} did before"));
        }
    }
    found
}

/// Gaps that stop no test and explain no function: closed, or misspelt somewhere.
pub fn unused<'a>(ports: &[Port], others: &[(String, String)], gaps: &'a Gaps) -> Vec<&'a str> {
    let used = |name: &str| {
        others.iter().any(|(_, g)| g == name)
            || ports.iter().any(|p| {
                p.exclusions.iter().any(|e| e.gap == name) || p.by_hand.iter().any(|(_, g)| g == name)
            })
    };
    gaps.keys().map(String::as_str).filter(|name| !used(name)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::Test;
    use crate::port::{Exclusion, Upstream};
    use crate::toml;

    fn port(passing: usize) -> Port {
        let test = Test {
            name: "t".into(),
            file: "p".into(),
            line: 1,
            assertions: 0,
            calls: Default::default(),
            differs: None,
            skipped: false,
        };
        let stopped = Exclusion {
            kind: Kind::Gap,
            tests: vec!["a".into(), "b".into()],
            gap: "g".into(),
            stops: Vec::new(),
            untranslated: None,
        };
        Port {
            name: "a".into(),
            dir: "a".into(),
            upstream: Upstream { version: "1.0.0".into(), ..Upstream::default() },
            entries: Vec::new(),
            exclusions: vec![stopped],
            passing: vec![test; passing],
            pending: Vec::new(),
            by_hand: vec![("f".into(), "h".into())],
            errors: Vec::new(),
        }
    }

    fn gaps() -> Gaps {
        let tables = toml::parse(
            "[g]\nwhat = \"No g\"\n[h]\nwhat = \"No h\"\ngiven_up = \"x\"\n[i]\nwhat = \"No i\"\n",
        )
        .unwrap();
        tables.into_iter().skip(1).map(|t| (t.name.clone(), t)).collect()
    }

    #[test]
    fn rows() {
        let text = write(&[port(3)], &[], &gaps());
        assert!(text.contains("| a | 1.0.0 | 0 | 3 | 2 | 0 | 0 | 0 | 1 |\n"), "{text}");
        assert!(
            text.contains("| `g` | 2 | 0 | No g |\n| `h` | 0 | 1 | Given up for now. No h |\n"),
            "{text}"
        );
        assert_eq!(unused(&[port(3)], &[], &gaps()), ["i"]);
        let others = [("x".to_string(), "i".to_string()), ("y".to_string(), "i".to_string())];
        assert!(write(&[port(3)], &others, &gaps()).contains("| `i` | 0 | 2 | No i |\n"));
        assert_eq!(unused(&[port(3)], &others, &gaps()), [""; 0]);
    }

    #[test]
    fn a_fall_is_seen() {
        let old = write(&[port(3)], &[], &gaps());
        assert_eq!(fallen(&old, &[port(3)]), [""; 0]);
        assert_eq!(fallen(&old, &[port(2)]), ["a: 2 tests pass, and 3 did before"]);
        assert_eq!(fallen(&old, &[]), ["a: 0 tests pass, and 3 did before"]);
        assert_eq!(fallen("", &[port(2)]), [""; 0]);
    }
}
