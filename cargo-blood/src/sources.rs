//! Which local files the library is made from, so that Blood notices when one of them has changed.
//!
//! Registry and git packages are not listed: `Cargo.lock`, which is, pins them.

use crate::json::{member, string_member, strings};
use crate::toolchain::Tools;
use crate::{Built, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub struct Sources {
    /// Every file, build script inputs included, with its directory resolved.
    pub files: BTreeSet<PathBuf>,
    /// The build scripts of local packages.
    pub scripts: Vec<Script>,
    /// What rustc has read for the local packages, with the digest of what it found there. Generated files are
    /// among them.
    pub read: Vec<(PathBuf, String)>,
}

/// A build script, as cargo runs it for one way to build its package.
pub struct Script {
    pub manifest: PathBuf,
    /// The file in which cargo keeps what the script printed.
    pub output: PathBuf,
}

/// Finds the sources of a build. `generated` is as for [`Script::inputs`].
pub fn find(tools: &Tools, built: &Built, metadata: &str, generated: &[PathBuf]) -> Result<Sources> {
    let current = std::env::current_dir().map_err(|e| format!("cannot find the current directory: {e}"))?;
    let root = string_member(metadata, "workspace_root").ok_or("cargo metadata has no `workspace_root`")?;
    let root = Path::new(&root);
    let mut files = Files::new(generated);

    // Cargo writes this file beside the library. It covers the local packages: what rustc has read, and what
    // their build scripts have named.
    for path in dependencies(&read(&built.library.with_extension("d"))?) {
        files.add(&current.join(path))?;
    }

    let mut manifests = BTreeMap::new();
    let mut scripts = Vec::new();
    let mut read_by_rustc = Vec::new();
    for message in built.messages.lines() {
        let Some(package) = string_member(message, "package_id").filter(|id| id.starts_with("path+")) else {
            continue;
        };
        let missing = |key: &str| format!("cargo reported no `{key}` for {package}");
        let path = |object, key| string_member(object, key).map(PathBuf::from).ok_or_else(|| missing(key));
        match string_member(message, "reason").as_deref() {
            Some("compiler-artifact") => {
                let manifest = path(message, "manifest_path")?;
                files.require(&manifest)?;
                let target = member(message, "target").ok_or_else(|| missing("target"))?;
                let source = path(target, "src_path")?;
                // Missing if the package is reached only through one from a registry, by a `[patch]`.
                if !files.found.contains(&resolved(&source)?) {
                    files.add_package(&manifest)?;
                    files.require(&source)?;
                }
                let made = strings(member(message, "filenames").unwrap_or_default());
                let made = Path::new(made.first().ok_or_else(|| missing("filenames"))?);
                let made = if made == built.library { &built.original } else { made };
                read_by_rustc.append(&mut checksums(&read(&rustc_dep_info(made)?)?, root)?);
                manifests.insert(package, manifest);
            }
            // Comes after the script itself, which is an artifact.
            Some("build-script-executed") => {
                let manifest = manifests.get(&package).ok_or_else(|| missing("manifest_path"))?.clone();
                let output = path(message, "out_dir")?.with_file_name("output");
                let script = Script { manifest, output };
                files.found.append(&mut script.inputs(generated)?);
                scripts.push(script);
            }
            _ => {}
        }
    }

    // Profiles, patches and inherited settings.
    files.require(&root.join("Cargo.toml"))?;
    files.require(&root.join("Cargo.lock"))?;
    let members = strings(member(metadata, "workspace_members").unwrap_or_default());
    for (_, manifest) in manifests.iter().filter(|(id, _)| !members.contains(id)) {
        let mut locate = tools.cargo("locate-project");
        locate.args(["--workspace", "--message-format", "plain", "--manifest-path"]).arg(manifest);
        // Cargo builds a package that lies inside of a workspace and is no member of it, but does not locate it.
        match locate.output().map_err(|e| format!("cannot run cargo: {e}"))? {
            found if found.status.success() => {
                files.require(Path::new(String::from_utf8_lossy(&found.stdout).trim()))?;
            }
            _ => files.add_workspace_above(manifest)?,
        }
    }
    // Compiler flags and more. The user's own configuration, in cargo's home, is not a part of the project.
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| std::env::home_dir().map(|h| h.join(".cargo")));
    let home = home.and_then(|h| h.canonicalize().ok());
    for directory in current.ancestors().map(|d| d.join(".cargo")) {
        if directory.canonicalize().ok() != home {
            files.add_configuration(&directory.join("config.toml"))?;
            files.add_configuration(&directory.join("config"))?;
        }
    }
    Ok(Sources { files: files.found, scripts, read: read_by_rustc })
}

impl Script {
    /// The files that make cargo run the script again. Those under one of the `generated` directories are
    /// left out: builds write there, and what they write is made from sources.
    pub fn inputs(&self, generated: &[PathBuf]) -> Result<BTreeSet<PathBuf>> {
        let printed = read(&self.output)?;
        let instructions = printed.lines().filter_map(|l| {
            let (key, value) = l.trim().strip_prefix("cargo:")?.split_once('=')?;
            key.trim_start_matches(':').strip_prefix("rerun-if-").map(|key| (key, value))
        });
        let instructions: Vec<_> = instructions.collect();
        let mut files = Files::new(generated);
        if instructions.is_empty() {
            files.add_package(&self.manifest)?;
        }
        for (_, path) in instructions.iter().filter(|(key, _)| *key == "changed") {
            files.add(&self.manifest.with_file_name("").join(path))?;
        }
        Ok(files.found)
    }
}

pub fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The paths after the target in the first rule of a dep-info file. A space in a path is written `\ `.
fn dependencies(dep_info: &str) -> Vec<String> {
    let rule = dep_info.lines().next().unwrap_or_default().replace("\\ ", "\0");
    rule.split(' ').skip(1).filter(|p| !p.is_empty()).map(|p| p.replace('\0', " ")).collect()
}

/// The dep-info that rustc has written with the file `made`: `lib<name>.<extension>`, or a build script in a
/// directory of its own.
fn rustc_dep_info(made: &Path) -> Result<PathBuf> {
    let name = made.file_name().unwrap_or_default().to_string_lossy();
    if let Some(name) = name.strip_prefix("lib") {
        return Ok(made.with_file_name(format!("{}.d", name.split('.').next().unwrap_or_default())));
    }
    let entries = made.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten();
    let mut dep_infos = entries.map(|e| e.path()).filter(|p| p.extension() == Some(OsStr::new("d")));
    dep_infos.next().ok_or(format!("rustc has left no dep-info for {}", made.display()))
}

/// The files that rustc has read, with the digests in its dep-info. Relative paths are relative to `root`.
fn checksums(dep_info: &str, root: &Path) -> Result<Vec<(PathBuf, String)>> {
    let lines = dep_info.lines().filter_map(|l| l.strip_prefix("# checksum:blake3="));
    // `<digest> file_len:<number> <path>`
    let parts = lines.map(|l| match l.splitn(3, ' ').collect::<Vec<_>>()[..] {
        [digest, _, path] => Ok((resolved(&root.join(path.replace("\\ ", " ")))?, digest.to_string())),
        _ => Err(format!("cannot read rustc's dep-info: {l}")),
    });
    parts.collect()
}

/// The path without links and `..` in its directory. The file itself may be a link.
fn resolved(path: &Path) -> Result<PathBuf> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{} is no file", path.display()));
    };
    let parent = parent.canonicalize().map_err(|e| format!("cannot find {}: {e}", parent.display()))?;
    Ok(parent.join(name))
}

struct Files<'a> {
    generated: &'a [PathBuf],
    found: BTreeSet<PathBuf>,
    /// Directories, and whether they were walked as a part of a package.
    walked: BTreeSet<(PathBuf, bool)>,
}

impl Files<'_> {
    fn new(generated: &[PathBuf]) -> Files<'_> {
        Files { generated, found: BTreeSet::new(), walked: BTreeSet::new() }
    }

    /// A file, or everything in a directory. A build script may name something that does not exist.
    fn add(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() {
            return self.walk(path, None);
        }
        if path.is_file() {
            let path = resolved(path)?;
            if !self.generated.iter().any(|g| path.starts_with(g)) {
                self.found.insert(path);
            }
        }
        Ok(())
    }

    /// A file that every build has.
    fn require(&mut self, path: &Path) -> Result<()> {
        self.add(path)?;
        if !path.is_file() {
            return Err(format!("{} is missing", path.display()));
        }
        if !self.found.contains(&resolved(path)?) {
            return Err(format!(
                "{} lies in cargo's target directory or in the output directory, where every file counts as \
                 generated: choose another directory for the output of the build",
                path.display()
            ));
        }
        Ok(())
    }

    /// The files that cargo counts as the package's own, and those that git ignores.
    fn add_package(&mut self, manifest: &Path) -> Result<()> {
        let root = manifest.parent().ok_or(format!("{} is no manifest", manifest.display()))?;
        self.walk(root, Some(root))
    }

    /// The manifest of the workspace that the package lies in. The package can inherit from it without being a member.
    fn add_workspace_above(&mut self, manifest: &Path) -> Result<()> {
        for directory in manifest.ancestors().skip(2) {
            let above = directory.join("Cargo.toml");
            if above.is_file() && read(&above)?.lines().any(|l| l.trim_start().starts_with("[workspace")) {
                return self.add(&above);
            }
        }
        Ok(())
    }

    /// A configuration file of cargo and those it includes: every file it names that ends in `.toml` and
    /// exists. That may be one too many, but never one too few.
    fn add_configuration(&mut self, path: &Path) -> Result<()> {
        if !path.is_file() || self.found.contains(&resolved(path)?) {
            return Ok(());
        }
        self.add(path)?;
        for name in read(path)?.split(['"', '\'', '\n']).filter(|name| name.ends_with(".toml")) {
            self.add_configuration(&path.with_file_name("").join(name))?;
        }
        Ok(())
    }

    /// `package` is the root of the package if only its own files count.
    fn walk(&mut self, directory: &Path, package: Option<&Path>) -> Result<()> {
        let cannot = |e| format!("cannot read {}: {e}", directory.display());
        let real = directory.canonicalize().map_err(cannot)?;
        if self.generated.iter().any(|g| real.starts_with(g))
            || !self.walked.insert((real, package.is_some()))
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

    #[test]
    fn checksums_of_rustc() {
        let dep_info = "a.d: x.rs\n\n# env-dep:A=1\n# checksum:blake3=ab file_len:3 ../bin/x\\ y.rs\n";
        // Directories that exist: not every system has `/usr/lib`.
        let made = std::env::temp_dir().join(format!("cargo-blood-checksums-{}", std::process::id()));
        for name in ["lib", "bin"] {
            std::fs::create_dir_all(made.join(name)).unwrap();
        }
        let checksums = super::checksums(dep_info, &made.join("lib"));
        let want = made.canonicalize().unwrap().join("bin/x y.rs");
        std::fs::remove_dir_all(&made).unwrap();
        assert_eq!(checksums.unwrap(), [(want, "ab".to_string())]);
    }
}
