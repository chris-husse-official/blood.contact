//! `rust/missing`: one file for each feature of Rust that the driver refuses, named by its id in `features.toml`. The first
//! line has a part of the reason. When one is accepted, somebody has built it: give it a test in `rust/src`, and say `yes`.

mod common;

use common::*;
use std::sync::Mutex;

#[test]
fn what_is_missing_is_refused_for_its_reason() {
    let dir = manifest_dir().join("../rust/missing");
    let features = std::fs::read_to_string(manifest_dir().join("../features.toml")).unwrap();
    let mut named: Vec<_> = features.lines().filter_map(|l| l.strip_prefix("test = \"rust/missing/")?.strip_suffix('"')).collect();
    named.sort_unstable();
    let files = names(&dir);
    assert_eq!(files, named, "the examples are not those that `features.toml` names");
    let files = Mutex::new(files);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let out = fresh_dir("missing");
                loop {
                    let Some(file) = files.lock().unwrap().pop() else { break };
                    let source = std::fs::read_to_string(dir.join(&file)).unwrap();
                    let want = source.lines().next().and_then(|l| l.strip_prefix("// refused: "));
                    let want = want.unwrap_or_else(|| panic!("{file}: no `// refused: ` in its first line"));
                    let said = compile(&out, "missing", &[], &source);
                    let why = stderr(&said);
                    if said.status.success() {
                        wrong.lock().unwrap().push(format!("{file}: is accepted now"));
                    } else if !why.contains(want) {
                        wrong.lock().unwrap().push(format!("{file}: is refused, but not for `{want}`:\n{why}"));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
