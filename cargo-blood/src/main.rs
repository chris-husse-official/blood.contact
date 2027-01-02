//! `cargo blood build [-p CRATE] [--target T] [--features F] [--out DIR]..`: builds one crate with `blood-rustc` into
//! `DIR/libblood_rust.a` and `DIR/view.bview.json`, for each `DIR`.
//!
//! The view lists the local files that the library was built from, each with its digest, and Blood refuses the
//! library when one of them has changed. Environment variables that the build reads, such as `RUSTFLAGS` or
//! those of `env!`, are not in the view: cargo builds again when they change, but Blood cannot see it.
//!
//! `cargo-blood import`, which `blood` runs, builds one library from crates as they are: see [`import`].

mod import;
mod json;
mod record;
mod sources;
mod toolchain;

use json::{member, string_member, strings};
use record::{Digests, Record, Run};
use sources::{Script, Sources};
use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use toolchain::Tools;

const USAGE: &str = "usage: cargo blood build [-p CRATE] [--target T] [--features F].. [--no-default-features] \
                     [--all-features] [--out DIR]..";
const LIBRARY: &str = "libblood_rust.a";
const VIEW: &str = "view.bview.json";

type Result<T> = std::result::Result<T, String>;

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|command| command == "import").is_some() {
        if let Err(failure) = import::run(args) {
            eprintln!("{}", failure.message);
            exit(failure.code);
        }
        return;
    }
    if let Err(message) = Options::parse(args).and_then(|options| build(&options)) {
        eprintln!("cargo blood: {message}");
        exit(1);
    }
}

struct Options {
    package: Option<String>,
    target: Option<String>,
    /// What chooses the features of the crate, as cargo takes it.
    features: Vec<String>,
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
        let mut options = Options { package: None, target: None, features: Vec::new(), outs: Vec::new() };
        while let Some(option) = args.next() {
            let mut value = || args.next().ok_or(format!("`{option}` needs a value\n{USAGE}"));
            match option.as_str() {
                "-p" => options.package = Some(value()?),
                "--target" => options.target = Some(value()?),
                "--features" | "-F" => options.features.extend(["--features".into(), value()?]),
                "--no-default-features" | "--all-features" => options.features.push(option),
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
    let tools = Tools::find(options.target.as_deref().unwrap_or(env!("BLOOD_HOST")))?;
    let project = Project::new(&tools, "run `cargo clean`")?;
    let _alone = lock(&project.build, "another `cargo blood build`")?;
    let record = record_path(options, &project.target);
    let (built, sources) =
        build_from_sources(&tools, &project, &record, &outs, |again| compile(options, &tools, &project, again))?;
    let line = digest_line(&built.digest);
    for out in &outs {
        let list = tools.source_list(&resolved_out(out)?, &sources)?;
        let view = built.view.replacen(&line, &format!("{line},\n\"sources\": {list}"), 1);
        publish(&built.library, &view, out)?;
    }
    Ok(())
}

/// Runs `compile` until it is certain which sources the library was made from, and returns them with it. What lies in
/// `outs` is not a source. `compile` gets whether it only checks what an earlier run did.
fn build_from_sources(
    tools: &Tools,
    project: &Project,
    record: &Path,
    outs: &[PathBuf],
    compile: impl Fn(bool) -> Result<Built>,
) -> Result<(Built, Digests)> {
    // The view may only claim what is certain: that what rustc has read is what the sources hold, and that
    // the others, which build scripts and cargo itself read, held the same before and after the run. The
    // first run also shows which files to look at, unless an earlier build has recorded them.
    const ATTEMPTS: usize = 5;
    let mut last = Record::read(record)?;
    let mut changed = None;
    for attempt in 0..ATTEMPTS {
        let generated: Vec<_> =
            [&project.target, &project.build].into_iter().chain(outs).filter_map(|d| d.canonicalize().ok()).collect();
        let before = tools.digests(last.files.iter().filter(|f| f.is_file()))?;
        let inputs = rerun_scripts(tools, &last, &generated)?;
        let built = compile(attempt > 0)?;
        let Sources { files, scripts, read } = sources::find(tools, &built, &project.metadata, &generated)?;
        let after = tools.digests(&files)?;
        let mut scripts_are_certain = true;
        for script in &scripts {
            let run = run_of(tools, script, &generated)?;
            if run.is_expired() {
                return Err(format!(
                    "cargo has not run the build script of {} again, so the library may be out of date: {}, then \
                     build again",
                    script.manifest.display(),
                    project.clean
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
            last.write(record)?;
            return Ok((built, after));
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

/// Waits until nobody else, `other`, uses cargo's directory `build`, and keeps them out as long as the file lives. Cargo's
/// own lock ends with cargo, and the next one may replace the library before this process has read it and its view.
fn lock(build: &Path, other: &str) -> Result<File> {
    let path = build.join("blood-build.lock");
    let cannot = |e| format!("cannot lock {}: {e}", path.display());
    std::fs::create_dir_all(build).map_err(cannot)?;
    let file = File::options().create(true).append(true).open(&path).map_err(cannot)?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => eprintln!("    Blocking waiting for {other}"),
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
    /// How the user has everything built from nothing.
    clean: String,
}

impl Project {
    /// That of the current directory.
    fn new(tools: &Tools, clean: &str) -> Result<Project> {
        let metadata = output(tools.cargo("metadata").args(["--format-version", "1", "--no-deps"]))?;
        let directory = |key: &str| {
            string_member(&metadata, key).map(PathBuf::from).ok_or(format!("cargo metadata has no `{key}`"))
        };
        let (target, build) = (directory("target_directory")?, directory("build_directory")?);
        Ok(Project { metadata, target, build, clean: clean.into() })
    }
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
fn rerun_scripts(tools: &Tools, last: &Record, generated: &[PathBuf]) -> Result<BTreeMap<PathBuf, Digests>> {
    let mut inputs = BTreeMap::new();
    // Somebody may have removed what cargo has built. Then the script runs anyway.
    for script in last.scripts.iter().filter(|script| script.output.is_file()) {
        let run = run_of(tools, script, generated)?;
        if !run.inputs.is_empty() && !run.is_recorded(script)? {
            record::expire(script)?;
        }
        inputs.insert(script.output.clone(), run.inputs);
    }
    Ok(inputs)
}

fn run_of(tools: &Tools, script: &Script, generated: &[PathBuf]) -> Result<Run> {
    Run::new(script, tools.digests(script.inputs(generated)?)?)
}

struct Built {
    library: PathBuf,
    digest: String,
    /// As the driver wrote it: without the sources. An import has more than one, and none here.
    view: String,
    /// A file of the library's name that lies where rustc made it. Cargo has copied the library from there.
    original: PathBuf,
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

/// Cargo, about to build the library of a crate. What is added are arguments for rustc. `driver` is what the crate
/// depends on besides its sources, and `options` are cargo's.
fn library_build(tools: &Tools, target: Option<&str>, driver: &str, options: &[&str]) -> Command {
    let mut rustc = tools.cargo("rustc");
    rustc
        .args(["--lib", "--crate-type", "staticlib", "--release"])
        // With `panic = "abort"` in the crate's profile a panic would end the Blood program.
        .args(["--config", "profile.release.panic=\"unwind\""])
        // The user's setting would make the paths in cargo's dep-info relative to another directory.
        .args(["--config", "build.dep-info-basedir=\".\""])
        // Compare what rustc has read by content. By time, a file that was put back would go unnoticed.
        .arg("-Zchecksum-freshness")
        .args(["--message-format", "json-render-diagnostics"])
        .args(options)
        .args(target.iter().flat_map(|t| ["--target", t]))
        // Marks the consumer crate for the driver.
        .args(["--", "--cfg", "blood_driver"])
        // Cargo does not notice a changed driver by itself, but the driver names this variable as one that it has read.
        .env("BLOOD_DRIVER", driver)
        .env("RUSTC_WORKSPACE_WRAPPER", &tools.driver);
    let choice = std::env::var("BLOOD_CPU").unwrap_or_default();
    if let Some(cpu) = cpu(target.unwrap_or(std::env::consts::ARCH), choice.trim()) {
        rustc.arg(format!("-Ctarget-cpu={cpu}"));
    }
    if let Some(target) = target.filter(|t| t.contains("-wasi")) {
        // The C library that Rust's `std` needs is a part of the toolchain, and Blood brings none for WASI. Rust
        // expects the program's linker to add it.
        let libc = format!("native={}/lib/rustlib/{target}/lib/self-contained", tools.sysroot.display());
        rustc.args(["-l", "static:+bundle=c", "-L", &libc]);
    }
    rustc
}

/// Runs cargo. When it only checks what an earlier run did, there is nothing to tell the user.
fn compile(options: &Options, tools: &Tools, project: &Project, again: bool) -> Result<Built> {
    let package = options.package.iter().flat_map(|p| ["-p", p]);
    let chosen: Vec<&str> = package.chain(options.features.iter().map(String::as_str)).collect();
    let mut rustc = library_build(tools, options.target.as_deref(), &tools.digest(&tools.driver)?, &chosen);
    // The driver gives the dependencies to the cache, and keeps the crate itself out of it.
    if std::env::var_os("BLOOD_RUSTC_CACHE").is_some_and(|cache| !cache.is_empty()) {
        rustc.env("RUSTC_WRAPPER", &tools.driver);
    }
    let messages = if again { output_if_it_builds(&mut rustc)? } else { output(&mut rustc)? };
    let (artifact, library) = library_in(&messages)?;
    if let Some(package) = &options.package {
        let members = strings(member(&project.metadata, "workspace_members").unwrap_or_default());
        if string_member(artifact, "package_id").is_none_or(|id| !members.contains(&id)) {
            return Err(format!(
                "`{package}` is not a member of this workspace, and cargo runs `blood-rustc` only on members: \
                 build it in its own directory, or expose what you need from a crate of this workspace"
            ));
        }
    }
    let digest = tools.digest(&library)?;
    let (original, view) = find_view(&library, &digest, project)?;
    Ok(Built { library, digest, view, original, messages })
}

/// The library that cargo reports, after what it says about it.
fn library_in(messages: &str) -> Result<(&str, PathBuf)> {
    // The crate itself is built last.
    let is_artifact = |line: &&str| string_member(line, "reason").as_deref() == Some("compiler-artifact");
    let artifact = messages.lines().rfind(is_artifact).ok_or("cargo reported no library")?;
    let files = strings(member(artifact, "filenames").unwrap_or_default());
    let library = files.into_iter().find(|f| f.ends_with(".a")).ok_or("cargo reported no static library")?;
    Ok((artifact, library.into()))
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

/// The line of the view that says which library it belongs to.
fn digest_line(digest: &str) -> String {
    format!("\"lib_digest\": \"{digest}\"")
}

/// Where cargo keeps what it has made for the library and for what that needs.
fn profile_directory(library: &Path, project: &Project) -> Result<PathBuf> {
    let profile = library.parent().and_then(|d| d.strip_prefix(&project.target).ok());
    Ok(project.build.join(profile.ok_or("the library is outside cargo's target directory")?))
}

/// The driver has written the view next to the library as rustc made it, in cargo's build directory. Cargo
/// has copied only the library from there, and may keep others, so the digest tells which view is right.
fn find_view(library: &Path, digest: &str, project: &Project) -> Result<(PathBuf, String)> {
    let deps = profile_directory(library, project)?.join("deps");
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
    if replace(new, out, old)? { removed(out, old, remove_output(old)) } else { Ok(()) }
}

/// Moves `new` to `out`, and what was there, if there was anything, to `old`.
fn replace(new: &Path, out: &Path, old: &Path) -> Result<bool> {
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
    Ok(replaces)
}

fn removed(out: &Path, old: &Path, removed: std::io::Result<()>) -> Result<()> {
    removed.map_err(|e| {
        format!("{} is up to date, but the earlier one in {} is not removed: {e}", out.display(), old.display())
    })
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
