//! `ratchet.tests` of a package: every test that has passed once. None of them may go away again. A name that two files
//! use is there twice.

use crate::blood;
use std::path::{Path, PathBuf};

pub const FILE: &str = "ratchet.tests";

const HEAD: &str = "# Every test that has passed here. `just port` adds to it, and fails if one of them is gone. Only an owner takes a line out.\n";

/// Call it when all tests of the package have passed: compares them with the file in `dir`, and adds the new ones.
pub fn advance(dir: &Path) -> Result<String, Vec<String>> {
    let path = dir.join(FILE);
    let tests = sources(dir).iter().map(|dir| blood::tests(dir)).collect::<Result<Vec<_>, _>>();
    let mut now: Vec<_> = tests
        .map_err(|error| vec![error])?
        .into_iter()
        .flatten()
        .filter(|t| !t.skipped)
        .map(|t| t.name)
        .collect();
    now.sort();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(vec![format!("{}: {error}", path.display())]),
    };
    let before: Vec<_> = text.lines().filter(|l| !l.starts_with("# ") && !l.is_empty()).collect();
    let mut left = now.clone();
    let mut lost = before.clone();
    lost.retain(|name| match left.iter().position(|l| l == name) {
        Some(at) => {
            left.swap_remove(at);
            false
        }
        None => true,
    });
    if !lost.is_empty() {
        return Err(lost
            .iter()
            .map(|t| format!("{}: `{t}` passed before, and is gone", path.display()))
            .collect());
    }
    let new = now.len() - before.len();
    if new > 0 {
        let lines: String = now.iter().map(|t| format!("{t}\n")).collect();
        std::fs::write(&path, format!("{HEAD}{lines}"))
            .map_err(|error| vec![format!("{}: {error}", path.display())])?;
    }
    Ok(format!("{}: {} tests, {new} of them new", path.display(), now.len()))
}

/// Where the tests are: in `src`, or in that of each package, if `dir` is a project of more than one.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let src = dir.join("src");
    if !dir.join("workspace.blood").exists() {
        return vec![src];
    }
    let packages = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path());
    packages.map(|package| package.join("src")).filter(|src| src.is_dir()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blood::testing::directory;

    #[test]
    fn it_only_goes_up() {
        let dir =
            directory("ratchet", &[("src/a_tests.blood", "test \"a\" { }\n@skip(\"x\")\ntest \"c\" { }\n")]);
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
        // Two files with the same name for a test have two tests.
        write("test \"a\" { }\ntest \"b\" { }\n");
        std::fs::write(dir.join("src/b_tests.blood"), "test \"a\" { }\n").unwrap();
        assert!(advance(&dir).unwrap().ends_with("3 tests, 1 of them new"));
        std::fs::remove_file(dir.join("src/b_tests.blood")).unwrap();
        assert_eq!(advance(&dir).unwrap_err().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_has_the_tests_of_its_packages() {
        let test = |name: &str| format!("test \"{name}\" {{ }}\n");
        let (a, b) = (test("a"), test("b"));
        let files = [("workspace.blood", ""), ("one/src/a_tests.blood", &*a), ("two/src/b_tests.blood", &*b)];
        let dir = directory("ratchet-project", &files);
        assert!(advance(&dir).unwrap().ends_with("2 tests, 2 of them new"));
        std::fs::remove_dir_all(dir.join("two")).unwrap();
        let errors = advance(&dir).unwrap_err();
        assert!(errors.len() == 1 && errors[0].contains("`b` passed before"), "{errors:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
