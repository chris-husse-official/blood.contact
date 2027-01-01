//! `cargo blood build [-p CRATE] [--target T] [--out DIR]..`: builds one crate with `blood-rustc` into
//! `DIR/libblood_rust.a` and `DIR/view.bview.json`, for each `DIR`.
//!
//! The view lists the local files that the library was built from, each with its digest, and Blood refuses the
//! library when one of them has changed. Environment variables that the build reads, such as `RUSTFLAGS` or
//! those of `env!`, are not in the view: cargo builds again when they change, but Blood cannot see it.

mod json;
mod record;
mod sources;

use json::{member, string_member, strings};
use record::{Digests, Record, Run};
use sources::{Script, Sources};
use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};

const USAGE: &str = "usage: cargo blood build [-p CRATE] [--target T] [--out DIR]..";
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
    /// The same library goes to all of them, each with a view that names the sources from there.
    outs: Vec<PathBuf>,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Options> {
        // Cargo runs `cargo-blood blood build ..`.
        let mut args = args.skip_while(|a| a == "blood");
        if args.next().as_deref() != Some("build") {
            return Err(USAGE.into());
        }
        let mut options = Options { package: None, target: None, outs: Vec::new() };
        while let Some(option) = args.next() {
            let mut value = || args.next().ok_or(format!("`{option}` needs a value\n{USAGE}"));
            match option.as_str() {
                "-p" => options.package = Some(value()?),
                "--target" => options.target = Some(value()?),
                "--out" => options.outs.push(value()?.into()),
                _ => return Err(format!("unknown option `{option}`\n{USAGE}")),
            }
        }
        if options.outs.is_empty() {
            options.outs.push("rust-out".into());
        }
        Ok(options)
    }
}

fn build(options: &Options) -> Result<()> {
    let outs = options.outs.iter().map(|out| resolve(out)).collect::<Result<Vec<_>>>()?;
    outs.iter().try_for_each(|out| check_replaceable(out))?;
    let own = std::env::current_exe().map_err(|e| format!("cannot find myself: {e}"))?;
    let driver = own.with_file_name("blood-rustc");
    let metadata = output(cargo("metadata").args(["--format-version", "1", "--no-deps"]))?;
    let directory = |key: &str| {
        string_member(&metadata, key).map(PathBuf::from).ok_or(format!("cargo metadata has no `{key}`"))
    };
    let project =
        Project { target: directory("target_directory")?, build: directory("build_directory")?, metadata };
    let _alone = lock(&project.build)?;

    // The view may only claim what is certain: that what rustc has read is what the sources hold, and that
    // the others, which build scripts and cargo itself read, held the same before and after the run. The
    // first run also shows which files to look at, unless an earlier build has recorded them.
    const ATTEMPTS: usize = 5;
    let record = record_path(options, &project.target);
    let mut last = Record::read(&record)?;
    let mut changed = None;
    for attempt in 0..ATTEMPTS {
        let generated: Vec<_> =
            [&project.target, &project.build].into_iter().chain(&outs).filter_map(|d| d.canonicalize().ok()).collect();
        let before = digests(&driver, last.files.iter().filter(|f| f.is_file()))?;
        let inputs = rerun_scripts(&driver, &last, &generated)?;
        let built = compile(options, &driver, &project, attempt > 0)?;
        let Sources { files, scripts, read } = sources::find(&built, &project.metadata, &generated)?;
        let after = digests(&driver, &files)?;
        let mut scripts_are_certain = true;
        for script in &scripts {
            let run = run_of(&driver, script, &generated)?;
            if run.is_expired() {
                return Err(format!(
                    "cargo has not run the build script of {} again, so the library may be out of date: run \
                     `cargo clean`, then build again",
                    script.manifest.display()
                ));
            }
            if inputs.get(&script.output) == Some(&run.inputs) {
                run.record(script)?;
            } else if !run.inputs.is_empty() && !run.is_recorded(script)? {
                scripts_are_certain = false;
            }
        }
        // Only a generated file is not a source.
        let misread = read.iter().find(|(file, digest)| after.get(file).is_some_and(|d| d != digest));
        let certain = before == after && misread.is_none() && scripts_are_certain;
        last = Record { files: files.into_iter().collect(), scripts };
        if certain {
            last.write(&record)?;
            let line = digest_line(&built.digest);
            for out in &outs {
                let list = source_list(&driver, &resolved_out(out)?, &after)?;
                let view = built.view.replacen(&line, &format!("{line},\n\"sources\": {list}"), 1);
                publish(&built.library, &view, out)?;
            }
            return Ok(());
        }
        let differs = |file: &&PathBuf| before.get(*file) != after.get(*file);
        changed = after.keys().chain(before.keys()).find(differs).or(misread.map(|(file, _)| file)).cloned();
    }
    Err(format!(
        "{} changes whenever cargo builds, so the library may not match it: something, such as a build \
         script, writes it every time",
        changed.unwrap_or_default().display()
    ))
}

/// Waits until no other build uses cargo's directory `build`, and keeps others out as long as the file lives. Cargo's
/// own lock ends with cargo, and the next one may replace the library before this process has read it and its view.
fn lock(build: &Path) -> Result<File> {
    let path = build.join("blood-build.lock");
    let cannot = |e| format!("cannot lock {}: {e}", path.display());
    std::fs::create_dir_all(build).map_err(cannot)?;
    let file = File::options().create(true).append(true).open(&path).map_err(cannot)?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => eprintln!("    Blocking waiting for another `cargo blood build`"),
        Err(TryLockError::Error(e)) => return Err(cannot(e)),
    }
    file.lock().map_err(cannot)?;
    Ok(file)
}

/// What cargo says about the workspace.
struct Project {
    metadata: String,
    target: PathBuf,
    build: PathBuf,
}

/// Another crate or target has a record of its own.
fn record_path(options: &Options, target: &Path) -> PathBuf {
    let mut name = "blood-sources".to_string();
    for part in options.package.iter().chain(&options.target) {
        name += &format!("-{}", part.replace('/', "_"));
    }
    target.join(name)
}

/// Makes cargo run the build scripts whose last run is not certain to have seen the present inputs. Returns
/// the inputs of all scripts, by the file that holds the script's output.
fn rerun_scripts(driver: &Path, last: &Record, generated: &[PathBuf]) -> Result<BTreeMap<PathBuf, Digests>> {
    let mut inputs = BTreeMap::new();
    // Somebody may have removed what cargo has built. Then the script runs anyway.
    for script in last.scripts.iter().filter(|script| script.output.is_file()) {
        let run = run_of(driver, script, generated)?;
        if !run.inputs.is_empty() && !run.is_recorded(script)? {
            record::expire(script)?;
        }
        inputs.insert(script.output.clone(), run.inputs);
    }
    Ok(inputs)
}

fn run_of(driver: &Path, script: &Script, generated: &[PathBuf]) -> Result<Run> {
    Run::new(script, digests(driver, &script.inputs(generated)?)?)
}

struct Built {
    library: PathBuf,
    digest: String,
    /// As the driver wrote it: without the sources.
    view: String,
    view_file: PathBuf,
    /// What cargo printed.
    messages: String,
}

/// The CPU to compile the crate for: the one that Blood compiles the program for, by the same `BLOOD_CPU`, `choice`. No
/// library is for a newer one than its program. It also makes both move values with loads and stores of the same width:
/// the CPU waits for a while when a load needs the bytes of several stores before it.
///
/// `RUSTFLAGS` come later, and win.
fn cpu<'c>(target: &str, choice: &'c str) -> Option<&'c str> {
    match choice {
        _ if !target.starts_with("x86_64") => None,
        "" => Some("x86-64-v3"),
        "generic" | "none" => None,
        // Flags of Clang's.
        _ if choice.starts_with('-') => None,
        _ => Some(choice),
    }
}

/// Runs cargo. When it only checks what an earlier run did, there is nothing to tell the user.
fn compile(options: &Options, driver: &Path, project: &Project, again: bool) -> Result<Built> {
    let mut rustc = cargo("rustc");
    rustc
        .args(["--lib", "--crate-type", "staticlib", "--release"])
        // With `panic = "abort"` in the crate's profile a panic would end the Blood program.
        .args(["--config", "profile.release.panic=\"unwind\""])
        // The user's setting would make the paths in cargo's dep-info relative to another directory.
        .args(["--config", "build.dep-info-basedir=\".\""])
        // Compare what rustc has read by content. By time, a file that was put back would go unnoticed.
        .arg("-Zchecksum-freshness")
        .args(["--message-format", "json-render-diagnostics"])
        .args(options.package.iter().flat_map(|p| ["-p", p]))
        .args(options.target.iter().flat_map(|t| ["--target", t]))
        // Marks the consumer crate for the driver. Cargo does not notice a changed driver by itself, but
        // it does notice a changed argument.
        .args(["--", "--cfg", &format!("blood_driver=\"{}\"", digest(driver, driver)?)])
        .env("RUSTC_WORKSPACE_WRAPPER", driver);
    // The driver gives the dependencies to the cache, and keeps the crate itself out of it.
    if std::env::var_os("BLOOD_RUSTC_CACHE").is_some_and(|cache| !cache.is_empty()) {
        rustc.env("RUSTC_WRAPPER", driver);
    }
    let choice = std::env::var("BLOOD_CPU").unwrap_or_default();
    if let Some(cpu) = cpu(options.target.as_deref().unwrap_or(std::env::consts::ARCH), choice.trim()) {
        rustc.arg(format!("-Ctarget-cpu={cpu}"));
    }
    if let Some(target) = options.target.as_ref().filter(|t| t.contains("-wasi")) {
        // The C library that Rust's `std` needs is a part of the toolchain, and Blood brings none for WASI. Rust
        // expects the program's linker to add it.
        let libc = format!("native={SYSROOT}/lib/rustlib/{target}/lib/self-contained");
        rustc.args(["-l", "static:+bundle=c", "-L", &libc]);
    }
    let messages = if again { output_if_it_builds(&mut rustc)? } else { output(&mut rustc)? };
    // The crate itself is built last.
    let is_artifact = |line: &&str| string_member(line, "reason").as_deref() == Some("compiler-artifact");
    let artifact = messages.lines().rfind(is_artifact).ok_or("cargo reported no library")?;
    if let Some(package) = &options.package {
        let members = strings(member(&project.metadata, "workspace_members").unwrap_or_default());
        if string_member(artifact, "package_id").is_none_or(|id| !members.contains(&id)) {
            return Err(format!(
                "`{package}` is not a member of this workspace, and cargo runs `blood-rustc` only on members: \
                 build it in its own directory, or expose what you need from a crate of this workspace"
            ));
        }
    }
    let files = strings(member(artifact, "filenames").unwrap_or_default());
    let library = files.into_iter().find(|f| f.ends_with(".a")).ok_or("cargo reported no static library")?;
    let library = PathBuf::from(library);
    let digest = digest(driver, &library)?;
    let (view_file, view) = find_view(&library, &digest, &project.target, &project.build)?;
    Ok(Built { library, digest, view, view_file, messages })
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

/// The same, but the user sees the errors and warnings only if cargo had something to build. If not, they are
/// those of an earlier run.
fn output_if_it_builds(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|e| format!("cannot run {name}: {e}"))?;
    let messages = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() || messages.contains(" Compiling ") {
        eprint!("{messages}");
    }
    if !output.status.success() {
        return Err(format!("{name} failed ({})", output.status));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("{name} printed something unexpected: {e}"))
}

fn digest(driver: &Path, file: &Path) -> Result<String> {
    Ok(output(Command::new(driver).arg("--digest").arg(file))?.trim().to_string())
}

fn digests(driver: &Path, files: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<Digests> {
    let files: Vec<PathBuf> = files.into_iter().map(|f| f.as_ref().to_path_buf()).collect();
    let digests = output(Command::new(driver).arg("--digest").args(&files))?;
    Ok(files.into_iter().zip(digests.lines().map(str::to_string)).collect())
}

/// The `sources` of a view that will be in `out`, which names them relative to itself.
fn source_list(driver: &Path, out: &Path, sources: &Digests) -> Result<String> {
    let mut list = Command::new(driver);
    list.arg("--sources").arg(out);
    sources.iter().for_each(|(file, digest)| {
        list.arg(file).arg(digest);
    });
    Ok(output(&mut list)?.trim_end().to_string())
}

/// The line of the view that says which library it belongs to.
fn digest_line(digest: &str) -> String {
    format!("\"lib_digest\": \"{digest}\"")
}

/// The driver has written the view next to the library as rustc made it, in cargo's build directory. Cargo
/// has copied only the library from there, and may keep others, so the digest tells which view is right.
fn find_view(library: &Path, digest: &str, target: &Path, build: &Path) -> Result<(PathBuf, String)> {
    let profile = library.parent().and_then(|d| d.strip_prefix(target).ok());
    let deps = build.join(profile.ok_or("the library is outside cargo's target directory")?).join("deps");
    let entries = std::fs::read_dir(&deps).map_err(|e| format!("cannot read {}: {e}", deps.display()))?;
    let views = entries.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".bview.json"));
    let expected = digest_line(digest);
    let mut matching = views
        .filter_map(|v| std::fs::read_to_string(&v).ok().map(|text| (v, text)))
        .filter(|(_, text)| text.contains(&expected));
    matching.next().ok_or(format!(
        "cargo has the library but {} has no view for it: run `cargo clean`, then build again",
        deps.display()
    ))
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

/// The output directory without links in the path to it. It may not exist yet, but the one above it does then.
fn resolved_out(out: &Path) -> Result<PathBuf> {
    let parent = out.parent().unwrap_or(out);
    std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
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

    /// Then removes the directory.
    fn assert_only_earlier_output(dir: &Path) {
        let names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["out"]);
        for file in [LIBRARY, VIEW] {
            assert_eq!(fs::read_to_string(dir.join("out").join(file)).unwrap(), "earlier");
        }
        fs::remove_dir_all(dir).unwrap();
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
        let dir = earlier_output("remove");
        let out = dir.join("out");
        fs::write(out.join("notes.txt"), "mine").unwrap();
        assert!(remove_output(&out).is_err());
        assert_eq!(fs::read_to_string(out.join("notes.txt")).unwrap(), "mine");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_library_is_for_the_cpu_of_its_program() {
        assert_eq!(cpu("x86_64", ""), Some("x86-64-v3"));
        assert_eq!(cpu("x86_64-unknown-linux-gnu", "x86-64-v4"), Some("x86-64-v4"));
        assert_eq!(cpu("x86_64", "generic"), None);
        assert_eq!(cpu("x86_64", "-mno-sha"), None);
        assert_eq!(cpu("wasm32-wasip1", ""), None);
        assert_eq!(cpu("aarch64", "native"), None);
    }
}
