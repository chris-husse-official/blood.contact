//! `ratchet.tests` of a package: every test that has passed once. None of them may go away again.

use crate::blood;
use std::collections::BTreeSet;
use std::path::Path;

pub const FILE: &str = "ratchet.tests";

const HEAD: &str = "# Every test that has passed here. `just port` adds to it, and fails if one of them is gone. Only an owner takes a line out.\n";

/// Call it when all tests of the package have passed: compares them with the file in `dir`, and adds the new ones.
pub fn advance(dir: &Path) -> Result<String, Vec<String>> {
    let path = dir.join(FILE);
    let tests = blood::tests(&dir.join("src")).map_err(|error| vec![error])?;
    let now: BTreeSet<_> = tests.into_iter().filter(|t| !t.skipped).map(|t| t.name).collect();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(vec![format!("{}: {error}", path.display())]),
    };
    let before: BTreeSet<_> =
        text.lines().filter(|l| !l.starts_with("# ") && !l.is_empty()).map(str::to_string).collect();
    let lost: Vec<_> = before.difference(&now).collect();
    if !lost.is_empty() {
        return Err(lost.iter().map(|t| format!("{}: `{t}` passed before, and is gone", path.display())).collect());
    }
    let new = now.len() - before.len();
    if new > 0 {
        let lines: String = now.iter().map(|t| format!("{t}\n")).collect();
        std::fs::write(&path, format!("{HEAD}{lines}"))
            .map_err(|error| vec![format!("{}: {error}", path.display())])?;
    }
    Ok(format!("{}: {} tests, {new} of them new", path.display(), now.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    #[test]
    fn it_only_goes_up() {
        let dir = directory("ratchet", &[("src/a_tests.blood", "test \"a\" { }\n@skip(\"x\")\ntest \"c\" { }\n")]);
        let write = |text: &str| std::fs::write(dir.join("src/a_tests.blood"), text).unwrap();
        let file = || std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(advance(&dir).unwrap().ends_with("1 tests, 1 of them new"));
        assert_eq!(file(), format!("{HEAD}a\n"));
        write("test \"a\" { }\ntest \"b\" { }\n");
        assert!(advance(&dir).unwrap().ends_with("2 tests, 1 of them new"));
        // One that is renamed, left out or skipped is lost, whatever is new beside it, and the file stays.
        for text in ["test \"b\" { }\ntest \"z\" { }\n", "@skip(\"x\")\ntest \"a\" { }\ntest \"b\" { }\n"] {
            write(text);
            let errors = advance(&dir).unwrap_err();
            assert!(errors.len() == 1 && errors[0].contains("`a` passed before"), "{errors:?}");
            assert_eq!(file(), format!("{HEAD}a\nb\n"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
