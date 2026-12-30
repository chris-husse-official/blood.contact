//! Which local files the library is made from, so that Blood notices when one of them has changed.
//!
//! Registry and git packages are not listed: `Cargo.lock`, which is, pins them.

use crate::{Result, cargo, output, strings_after};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The files, with resolved directories. `messages` is what the build printed, and `outputs` are the
/// directories that builds write to: what lies there is made from the sources.
pub fn find(library: &Path, messages: &str, metadata: &str, outputs: &[&Path]) -> Result<BTreeSet<PathBuf>> {
    let current = std::env::current_dir().map_err(|e| format!("cannot find the current directory: {e}"))?;
    let outputs = outputs.iter().filter_map(|o| o.canonicalize().ok()).collect();
    let mut files = Files { outputs, found: BTreeSet::new(), walked: BTreeSet::new() };

    // Cargo writes this file beside the library. It covers the local packages: what rustc has read, and what
    // their build scripts have named.
    let dep_info = library.with_extension("d");
    let text = read(&dep_info)?;
    for path in dependencies(&text) {
        files.add(&current.join(path))?;
    }

    let mut manifests = BTreeMap::new();
    let of_path_package = |line: &&str| strings_after(line, r#""package_id":"#)[0].starts_with("path+");
    let (artifacts, scripts): (Vec<&str>, Vec<&str>) = messages
        .lines()
        .filter(|l| l.contains(r#""package_id":"#))
        .filter(of_path_package)
        .partition(|l| l.contains(r#""reason":"compiler-artifact""#));
    for artifact in artifacts {
        let value = |key: &str| {
            let found = strings_after(artifact, key).into_iter().next();
            found.map(PathBuf::from).ok_or(format!("cargo reported an artifact without {key}"))
        };
        let manifest = value(r#""manifest_path":"#)?;
        files.add(&manifest)?;
        // Missing if the package is reached only through one from a registry, by a `[patch]`.
        if !files.found.contains(&resolved(&value(r#""src_path":"#)?)?) {
            files.add_package(&manifest)?;
        }
        manifests.insert(strings_after(artifact, r#""package_id":"#).remove(0), manifest);
    }
    for script in scripts.iter().filter(|l| l.contains(r#""reason":"build-script-executed""#)) {
        let id = strings_after(script, r#""package_id":"#).remove(0);
        let out_dir = strings_after(script, r#""out_dir":"#);
        let out_dir = out_dir.first().ok_or(format!("cargo reported no output directory for {id}"))?;
        // Without such a line cargo reruns the script when anything in the package changes.
        let printed = read(&Path::new(out_dir).with_file_name("output"))?;
        if !printed.lines().any(|l| l.starts_with("cargo:") && l.contains(":rerun-if-")) {
            let manifest = manifests.get(&id).ok_or(format!("cargo reported no build script for {id}"))?;
            files.add_package(manifest)?;
        }
    }

    // Profiles, patches and inherited settings.
    let root = strings_after(metadata, r#""workspace_root":"#);
    let root = Path::new(root.first().ok_or("cargo metadata has no `workspace_root`")?);
    files.add(&root.join("Cargo.toml"))?;
    files.add(&root.join("Cargo.lock"))?;
    let members = strings_after(metadata, r#""workspace_members":["#);
    for (_, manifest) in manifests.iter().filter(|(id, _)| !members.contains(id)) {
        let mut locate = cargo("locate-project");
        locate.args(["--workspace", "--message-format", "plain", "--manifest-path"]).arg(manifest);
        files.add(Path::new(output(&mut locate)?.trim()))?;
    }
    // Compiler flags and more. The user's own configuration, in cargo's home, is not a part of the project.
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| std::env::home_dir().map(|h| h.join(".cargo")));
    let home = home.and_then(|h| h.canonicalize().ok());
    for directory in current.ancestors().map(|d| d.join(".cargo")) {
        if directory.canonicalize().ok() != home {
            files.add(&directory.join("config.toml"))?;
            files.add(&directory.join("config"))?;
        }
    }
    Ok(files.found)
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The paths after the target in the first rule of a dep-info file. A space in a path is written `\ `.
fn dependencies(dep_info: &str) -> Vec<String> {
    let rule = dep_info.lines().next().unwrap_or_default().replace("\\ ", "\0");
    rule.split(' ').skip(1).filter(|p| !p.is_empty()).map(|p| p.replace('\0', " ")).collect()
}

/// The path without links and `..` in its directory. The file itself may be a link.
fn resolved(path: &Path) -> Result<PathBuf> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{} is no file", path.display()));
    };
    let parent = parent.canonicalize().map_err(|e| format!("cannot find {}: {e}", parent.display()))?;
    Ok(parent.join(name))
}

struct Files {
    outputs: Vec<PathBuf>,
    found: BTreeSet<PathBuf>,
    /// Directories, and whether they were walked as a part of a package.
    walked: BTreeSet<(PathBuf, bool)>,
}

impl Files {
    /// A file, or everything in a directory. A build script may name something that does not exist.
    fn add(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() {
            return self.walk(path, None);
        }
        if path.is_file() {
            let path = resolved(path)?;
            if !self.outputs.iter().any(|o| path.starts_with(o)) {
                self.found.insert(path);
            }
        }
        Ok(())
    }

    /// The files that cargo counts as the package's own, and those that git ignores.
    fn add_package(&mut self, manifest: &Path) -> Result<()> {
        let root = manifest.parent().ok_or(format!("{} is no manifest", manifest.display()))?;
        self.walk(root, Some(root))
    }

    /// `package` is the root of the package if only its own files count.
    fn walk(&mut self, directory: &Path, package: Option<&Path>) -> Result<()> {
        let cannot = |e| format!("cannot read {}: {e}", directory.display());
        let real = directory.canonicalize().map_err(cannot)?;
        if self.outputs.iter().any(|o| real.starts_with(o)) || !self.walked.insert((real, package.is_some()))
        {
            return Ok(());
        }
        for entry in std::fs::read_dir(directory).map_err(cannot)? {
            let path = entry.map_err(cannot)?.path();
            let name = path.file_name().unwrap_or(OsStr::new(""));
            let foreign = |root| {
                name.as_encoded_bytes().starts_with(b".")
                    || path.join("Cargo.toml").exists()
                    || directory == root && name == "target"
            };
            if name == ".git" || package.is_some_and(foreign) {
                continue;
            }
            if path.is_dir() { self.walk(&path, package)? } else { self.add(&path)? }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dependencies_with_spaces() {
        let dep_info = "/t/lib\\ x.a: /a/b.rs /a/c\\ d.txt e.rs\n";
        assert_eq!(super::dependencies(dep_info), ["/a/b.rs", "/a/c d.txt", "e.rs"]);
        assert!(super::dependencies("/t/libx.a:\n").is_empty());
    }
}
