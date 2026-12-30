//! `cargo blood build [-p CRATE] [--target T] [--out DIR]`: builds one crate with `blood-rustc` into
//! `DIR/libblood_rust.a` and `DIR/view.bview.json`.

mod sources;

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::time::SystemTime;

const USAGE: &str = "usage: cargo blood build [-p CRATE] [--target T] [--out DIR]";
const LIBRARY: &str = "libblood_rust.a";
const VIEW: &str = "view.bview.json";
/// The toolchain that `blood-rustc` is a part of. Dependencies have to come from the same one.
const SYSROOT: &str = env!("BLOOD_SYSROOT");

type Result<T> = std::result::Result<T, String>;

fn main() {
    if let Err(message) = Options::parse(std::env::args().skip(1)).and_then(|options| build(&options)) {
        eprintln!("cargo blood: {message}");
        exit(1);
    }
}

struct Options {
    package: Option<String>,
    target: Option<String>,
    out: PathBuf,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Options> {
        // Cargo runs `cargo-blood blood build ..`.
        let mut args = args.skip_while(|a| a == "blood");
        if args.next().as_deref() != Some("build") {
            return Err(USAGE.into());
        }
        let mut options = Options { package: None, target: None, out: "rust-out".into() };
        while let Some(option) = args.next() {
            let mut value = || args.next().ok_or(format!("`{option}` needs a value\n{USAGE}"));
            match option.as_str() {
                "-p" => options.package = Some(value()?),
                "--target" => options.target = Some(value()?),
                "--out" => options.out = value()?.into(),
                _ => return Err(format!("unknown option `{option}`\n{USAGE}")),
            }
        }
        Ok(options)
    }
}

fn build(options: &Options) -> Result<()> {
    let out = resolve(&options.out)?;
    check_replaceable(&out)?;
    let own = std::env::current_exe().map_err(|e| format!("cannot find myself: {e}"))?;
    let driver = own.with_file_name("blood-rustc");
    // A source saved during the build may differ from what rustc has read, and the view must not call the
    // library up to date then. Cargo sees the difference the next time.
    const ATTEMPTS: usize = 3;
    let mut changed = None;
    for _ in 0..ATTEMPTS {
        let started = SystemTime::now();
        let Built { library, digest, view, sources } = compile(options, &driver, &out)?;
        let parent = out.parent().unwrap_or(&out);
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        // The view names its sources relative to itself.
        let mut list = Command::new(&driver);
        list.arg("--sources").arg(resolved_out(&out)?).args(&sources);
        let list = output(&mut list)?;
        // Checked after they were read. Cargo itself may write `Cargo.lock`.
        changed = sources.into_iter().find(|s| {
            let modified = s.metadata().and_then(|m| m.modified());
            !s.ends_with("Cargo.lock") && modified.map_or(true, |m| m >= started)
        });
        if changed.is_none() {
            let line = digest_line(&digest);
            let view = view.replacen(&line, &format!("{line},\n\"sources\": {}", list.trim_end()), 1);
            return publish(&library, &view, &out);
        }
    }
    Err(format!(
        "{} changes whenever cargo builds, so the library may not match it: something, such as a build \
         script, writes it every time",
        changed.unwrap_or_default().display()
    ))
}

struct Built {
    library: PathBuf,
    digest: String,
    /// As the driver wrote it: without the sources.
    view: String,
    sources: BTreeSet<PathBuf>,
}

fn compile(options: &Options, driver: &Path, out: &Path) -> Result<Built> {
    let mut rustc = cargo("rustc");
    rustc
        .args(["--lib", "--crate-type", "staticlib", "--release"])
        // With `panic = "abort"` in the crate's profile a panic would end the Blood program.
        .args(["--config", "profile.release.panic=\"unwind\""])
        // The user's setting would make the paths in cargo's dep-info relative to another directory.
        .args(["--config", "build.dep-info-basedir=\".\""])
        .args(["--message-format", "json-render-diagnostics"])
        .args(options.package.iter().flat_map(|p| ["-p", p]))
        .args(options.target.iter().flat_map(|t| ["--target", t]))
        // Marks the consumer crate for the driver. Cargo does not notice a changed driver by itself, but
        // it does notice a changed argument.
        .args(["--", "--cfg", &format!("blood_driver=\"{}\"", digest(driver, driver)?)])
        .env("RUSTC_WORKSPACE_WRAPPER", driver);
    let messages = output(&mut rustc)?;
    // The crate itself is built last.
    let artifact = messages.lines().rfind(|l| l.contains(r#""reason":"compiler-artifact""#));
    let artifact = artifact.ok_or("cargo reported no library")?;
    let metadata = output(cargo("metadata").args(["--format-version", "1", "--no-deps"]))?;
    if let Some(package) = &options.package {
        let members = strings_after(&metadata, r#""workspace_members":["#);
        if strings_after(artifact, r#""package_id":"#).iter().any(|id| !members.contains(id)) {
            return Err(format!(
                "`{package}` is not a member of this workspace, and cargo runs `blood-rustc` only on members: \
                 build it in its own directory, or expose what you need from a crate of this workspace"
            ));
        }
    }
    let files = strings_after(artifact, r#""filenames":["#);
    let library = files.iter().find(|f| f.ends_with(".a")).ok_or("cargo reported no static library")?;
    let library = PathBuf::from(library);

    let digest = digest(driver, &library)?;
    let directory = |key: &str| {
        let found = strings_after(&metadata, &format!("\"{key}\":")).into_iter().next();
        found.map(PathBuf::from).ok_or(format!("cargo metadata has no `{key}`"))
    };
    let (target, build) = (directory("target_directory")?, directory("build_directory")?);
    let view = find_view(&library, &digest, &target, &build)?;
    let sources = sources::find(&library, &messages, &metadata, &[&target, &build, out])?;
    Ok(Built { library, digest, view, sources })
}

/// Cargo from the driver's toolchain, whatever toolchain the crate's directory selects.
fn cargo(command: &str) -> Command {
    let mut cargo = Command::new(format!("{SYSROOT}/bin/cargo"));
    // Compiler caches know nothing of the view, so a cached library would come without one.
    cargo.arg(command).env("RUSTC", format!("{SYSROOT}/bin/rustc")).env("RUSTC_WRAPPER", "");
    cargo
}

/// Runs a command whose errors go to the user, and returns what it prints.
fn output(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.stderr(Stdio::inherit()).output().map_err(|e| format!("cannot run {name}: {e}"))?;
    if !output.status.success() {
        return Err(format!("{name} failed ({})", output.status));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("{name} printed something unexpected: {e}"))
}

fn digest(driver: &Path, file: &Path) -> Result<String> {
    Ok(output(Command::new(driver).arg("--digest").arg(file))?.trim().to_string())
}

/// The line of the view that says which library it belongs to.
fn digest_line(digest: &str) -> String {
    format!("\"lib_digest\": \"{digest}\"")
}

/// The driver has written the view next to the library as rustc made it, in cargo's build directory. Cargo
/// has copied only the library from there, and may keep others, so the digest tells which view is right.
fn find_view(library: &Path, digest: &str, target: &Path, build: &Path) -> Result<String> {
    let profile = library.parent().and_then(|d| d.strip_prefix(target).ok());
    let deps = build.join(profile.ok_or("the library is outside cargo's target directory")?).join("deps");
    let entries = std::fs::read_dir(&deps).map_err(|e| format!("cannot read {}: {e}", deps.display()))?;
    let views = entries.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".bview.json"));
    let expected = digest_line(digest);
    let mut matching =
        views.filter_map(|v| std::fs::read_to_string(v).ok()).filter(|text| text.contains(&expected));
    matching.next().ok_or(format!(
        "cargo has the library but {} has no view for it: run `cargo clean`, then build again",
        deps.display()
    ))
}

/// The JSON string that follows `key`, or all strings of the list if `key` ends with `[`. Cargo prints its
/// JSON without spaces.
fn strings_after(json: &str, key: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let Some(start) = json.find(key) else {
        return strings;
    };
    let mut rest = json[start + key.len()..].chars().peekable();
    while rest.next_if_eq(&'"').is_some() {
        let mut string = String::new();
        while let Some(c) = rest.next().filter(|c| *c != '"') {
            string.extend(if c == '\\' { rest.next() } else { Some(c) });
        }
        strings.push(string);
        if !key.ends_with('[') || rest.next_if_eq(&',').is_none() {
            break;
        }
    }
    strings
}

/// The directory to replace. A link is followed, so that it stays and its target gets the output.
fn resolve(out: &Path) -> Result<PathBuf> {
    let cannot = |e| format!("cannot use {} for the output: {e}", out.display());
    let exists = out.symlink_metadata().is_ok();
    let resolved = if exists { out.canonicalize() } else { std::path::absolute(out) }.map_err(cannot)?;
    let current = std::env::current_dir().and_then(|d| d.canonicalize()).map_err(cannot)?;
    if resolved.file_name().is_none() || current.starts_with(&resolved) {
        return Err(format!(
            "{} is the current directory or one above it: `--out` needs a directory of its own",
            out.display()
        ));
    }
    Ok(resolved)
}

/// The output directory without links in the path to it, even if it does not exist yet.
fn resolved_out(out: &Path) -> Result<PathBuf> {
    let parent = out.parent().unwrap_or(out);
    let real = parent.canonicalize().map_err(|e| format!("cannot find {}: {e}", parent.display()))?;
    Ok(real.join(out.file_name().unwrap_or_default()))
}

/// The output directory is replaced as a whole, so it may hold nothing but an earlier output.
fn check_replaceable(out: &Path) -> Result<()> {
    let cannot = |e| format!("cannot use {} for the output: {e}", out.display());
    let entries = match std::fs::read_dir(out) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(cannot(e)),
    };
    for entry in entries {
        let name = entry.map_err(cannot)?.file_name();
        if name != LIBRARY && name != VIEW {
            return Err(format!(
                "{} holds `{}`, which no build put there: `--out` needs a directory of its own",
                out.display(),
                name.display()
            ));
        }
    }
    Ok(())
}

/// Puts both files in place at once, so that Blood never sees one without the other.
fn publish(library: &Path, view: &str, out: &Path) -> Result<()> {
    let sibling = |kind: &str| {
        let name = out.file_name().unwrap_or_default().display();
        out.with_file_name(format!(".{name}.{kind}-{}", std::process::id()))
    };
    let (new, old) = (sibling("new"), sibling("old"));
    let copy = || {
        std::fs::create_dir_all(&new)?;
        std::fs::copy(library, new.join(LIBRARY))?;
        std::fs::write(new.join(VIEW), view)
    };
    let copied = copy().map_err(|e| format!("cannot write {}: {e}", new.display()));
    // Checked again, because the build may have taken minutes.
    let published = copied.and_then(|()| check_replaceable(out)).and_then(|()| swap(&new, out, &old));
    if published.is_err() {
        // The first error is the one to report.
        let _ = remove_output(&new);
    }
    published
}

/// Moves `new` to `out`, and removes what was there. `old` is where that is in the meantime.
fn swap(new: &Path, out: &Path, old: &Path) -> Result<()> {
    let cannot = |e| format!("cannot replace {}: {e}", out.display());
    let replaces = out.exists();
    if replaces {
        std::fs::rename(out, old).map_err(cannot)?;
    }
    if let Err(e) = std::fs::rename(new, out) {
        if replaces && let Err(second) = std::fs::rename(old, out) {
            return Err(format!("{}. The earlier output is in {}: {second}", cannot(e), old.display()));
        }
        return Err(cannot(e));
    }
    if replaces {
        remove_output(old).map_err(|e| {
            format!(
                "{} is up to date, but the earlier one in {} is not removed: {e}",
                out.display(),
                old.display()
            )
        })?;
    }
    Ok(())
}

/// Removes the two files and their directory, which fails if it holds anything else.
fn remove_output(dir: &Path) -> std::io::Result<()> {
    for name in [LIBRARY, VIEW] {
        match std::fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    std::fs::remove_dir(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A directory with an output in `out`, each file holding `earlier`.
    fn earlier_output(test: &str) -> PathBuf {
        let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
        let dir = Path::new(env!("OUT_DIR")).join(format!("{test}-{now}"));
        fs::create_dir_all(dir.join("out")).unwrap();
        [LIBRARY, VIEW].iter().for_each(|f| fs::write(dir.join("out").join(f), "earlier").unwrap());
        dir
    }

    fn assert_only_earlier_output(dir: &Path) {
        let names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["out"]);
        for file in [LIBRARY, VIEW] {
            assert_eq!(fs::read_to_string(dir.join("out").join(file)).unwrap(), "earlier");
        }
    }

    #[test]
    fn failed_copy_leaves_no_temporary_directory() {
        let dir = earlier_output("copy");
        let message = publish(&dir.join("no-such-library"), "{}", &dir.join("out")).unwrap_err();
        assert!(message.contains("cannot write"), "{message}");
        assert_only_earlier_output(&dir);
    }

    #[test]
    fn failed_swap_restores_the_earlier_output() {
        let dir = earlier_output("swap");
        let message = swap(&dir.join("no-such-new"), &dir.join("out"), &dir.join("old")).unwrap_err();
        assert!(message.contains("cannot replace"), "{message}");
        assert_only_earlier_output(&dir);
    }

    #[test]
    fn only_the_output_is_ever_removed() {
        let dir = earlier_output("remove").join("out");
        fs::write(dir.join("notes.txt"), "mine").unwrap();
        assert!(remove_output(&dir).is_err());
        assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "mine");
    }

    #[test]
    fn strings_of_cargo_json() {
        let json = r#"{"a":"x","files":["/a \"b\"/c\\d","/é"],"fresh":true}"#;
        assert_eq!(strings_after(json, r#""files":["#), [r#"/a "b"/c\d"#, "/é"]);
        assert_eq!(strings_after(json, r#""a":"#), ["x"]);
        assert!(strings_after(json, r#""none":"#).is_empty());
    }
}
