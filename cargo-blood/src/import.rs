//! `cargo-blood import REQUEST --lock FILE --out DIR [--offline] [--locked]`: builds one library from crates as they are,
//! and a view of each. The driver's `import` says what the request holds. With `--locked`, an import fails that would
//! change the lock.
//!
//! `DIR/current` has the last good import: the library, `<crate>/view.bview.json` for each crate, and `state.json`, which
//! says what it was made from, so that `blood` can tell without us whether it is current. It is replaced as a whole.
//! Cargo does all its work in `DIR/work`, on a crate that only names the others.

use crate::json::{items, member, quoted, string_member, strings};
use crate::record::Digests;
use crate::sources::read;
use crate::toolchain::{CHANNEL, Tools};
use crate::{
    Built, LIBRARY, Project, Result, VIEW, build_from_sources, digest_line, library_build, library_in, lock,
    profile_directory, removed, replace,
};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str = "usage: cargo-blood import REQUEST --lock FILE --out DIR [--offline] [--locked]";
/// The crate that names the others.
const PACKAGE: &str = "blood-imports";

pub struct Failure {
    pub code: i32,
    pub message: String,
}

impl From<String> for Failure {
    fn from(message: String) -> Failure {
        Failure { code: 1, message }
    }
}

/// Does what the arguments after `import` say.
pub fn run(args: impl Iterator<Item = String>) -> std::result::Result<(), Failure> {
    let options = Options::parse(args)?;
    let text = read(&options.request)?;
    let request =
        Request::parse(&text).ok_or(format!("{} is no list of crates", options.request.display()))?;
    let tools = Tools::find(&request.target).map_err(|message| Failure { code: 3, message })?;
    Ok(import(&options, &text, &request, &tools)?)
}

struct Options {
    request: PathBuf,
    lock: PathBuf,
    out: PathBuf,
    offline: bool,
    locked: bool,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Options> {
        let (mut request, mut lock, mut out) = (None, None, None);
        let (mut offline, mut locked) = (false, false);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--lock" => lock = args.next(),
                "--out" => out = args.next(),
                "--offline" => offline = true,
                "--locked" => locked = true,
                _ if request.is_none() && !arg.starts_with('-') => request = Some(arg),
                _ => return Err(format!("unknown option `{arg}`\n{USAGE}")),
            }
        }
        // Cargo runs in another directory.
        let whole = |path: Option<String>| {
            let path = path.ok_or(USAGE)?;
            std::path::absolute(&path).map_err(|e| format!("cannot use {path}: {e}"))
        };
        Ok(Options { request: whole(request)?, lock: whole(lock)?, out: whole(out)?, offline, locked })
    }
}

/// What cargo needs to know of a request. The rest is for the driver.
struct Request<'a> {
    target: String,
    /// The lines of the profile.
    profile: String,
    crates: Vec<Wanted<'a>>,
}

struct Wanted<'a> {
    /// As on crates.io.
    name: String,
    /// Its name in Blood.
    by: String,
    /// Where it is, if it is on this machine.
    path: Option<String>,
    json: &'a str,
}

impl Request<'_> {
    fn parse(text: &str) -> Option<Request<'_>> {
        let crates = items(member(text, "crates")?).into_iter().map(|json| {
            let text = |key: &str| string_member(json, key);
            Some(Wanted { name: text("name")?, by: text("as")?, path: text("path"), json })
        });
        let given = member(text, "profile").unwrap_or("{}");
        let settings = [("lto", "lto"), ("opt_level", "opt-level"), ("codegen_units", "codegen-units")];
        // A text, a number and a truth value are the same in TOML.
        let settings = settings.iter().filter_map(|(key, setting)| {
            Some(format!("{setting} = {}\n", member(given, key).filter(|value| *value != "null")?.trim()))
        });
        Some(Request {
            target: string_member(text, "target")?,
            profile: settings.collect(),
            crates: crates.collect::<Option<_>>()?,
        })
    }

    fn manifest(&self) -> String {
        let dependencies: String = self.crates.iter().map(Wanted::dependency).collect();
        format!(
            "[package]\nname = \"{PACKAGE}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n\n\
             [lib]\ncrate-type = [\"staticlib\"]\n\n[dependencies]\n{dependencies}\n\
             [profile.release]\npanic = \"unwind\"\n{}",
            self.profile
        )
    }

    fn source(&self) -> String {
        self.crates.iter().map(|krate| format!("extern crate {0} as {0};\n", krate.by)).collect()
    }
}

impl Wanted<'_> {
    fn dependency(&self) -> String {
        let from = match &self.path {
            Some(path) => format!("path = {}", quoted(path)),
            None => {
                format!("version = {}", quoted(&string_member(self.json, "version").unwrap_or("*".into())))
            }
        };
        let features = strings(member(self.json, "features").unwrap_or_default());
        let features: Vec<_> = features.iter().map(|feature| quoted(feature)).collect();
        let default = member(self.json, "default_features").is_none_or(|value| value.trim() != "false");
        format!(
            "{} = {{ package = {}, {from}, features = [{}], default-features = {default} }}\n",
            self.by,
            quoted(&self.name),
            features.join(", ")
        )
    }
}

/// Everything that lies in the output directory.
struct Places {
    current: PathBuf,
    next: PathBuf,
    old: PathBuf,
    work: PathBuf,
    /// The crate that names the others.
    krate: PathBuf,
    /// A copy, which nobody changes while cargo runs.
    request: PathBuf,
}

fn import(options: &Options, text: &str, request: &Request, tools: &Tools) -> Result<()> {
    let out = &options.out;
    let krate = out.join("work/crate");
    std::fs::create_dir_all(krate.join("src"))
        .map_err(|e| format!("cannot create {}: {e}", krate.display()))?;
    let out = out.canonicalize().map_err(|e| format!("cannot find {}: {e}", out.display()))?;
    let place = |name: &str| out.join(name);
    let places = Places {
        current: place("current"),
        next: place("next"),
        old: place("old"),
        work: place("work"),
        krate: place("work/crate"),
        request: place("work/request.json"),
    };
    let _alone = lock(&places.work, "another import of Rust crates")?;
    places.tidy()?;

    write(&places.request, text)?;
    write(&places.krate.join("Cargo.toml"), &request.manifest())?;
    write(&places.krate.join("src/lib.rs"), &request.source())?;
    let own_lock = places.krate.join("Cargo.lock");
    match std::fs::read_to_string(&options.lock) {
        Ok(text) => write(&own_lock, &text)?,
        Err(e) if e.kind() == ErrorKind::NotFound => remove_file(&own_lock)?,
        Err(e) => return Err(format!("cannot read {}: {e}", options.lock.display())),
    }

    // Cargo, and what looks for its files afterwards, start from here.
    std::env::set_current_dir(&places.krate)
        .map_err(|e| format!("cannot use {}: {e}", places.krate.display()))?;
    let target = places.work.join("target");
    // Here, as the user's settings may name others. All of this process's cargo runs get them.
    // SAFETY: this process has one thread.
    unsafe {
        std::env::set_var("CARGO_TARGET_DIR", &target);
        std::env::set_var("CARGO_BUILD_BUILD_DIR", &target);
    }
    let project = Project::new(tools, &format!("remove {}", places.work.display()))?;
    forget_new_places(request, &project, &places)?;
    let digest = format!("{}-{}", tools.digest(&tools.driver)?, tools.digest(&places.request)?);
    let outs = [places.current.clone()];
    let (built, sources) =
        build_from_sources(tools, &project, &places.work.join("sources"), &outs, |again| {
            let built = compile(options, request, tools, &project, &places, &digest, again)?;
            if views(request, &built)?.is_some() {
                return Ok(built);
            }
            // Cargo has kept this library from before another one, whose views have replaced its own.
            forget(PACKAGE, request, &project)?;
            compile(options, request, tools, &project, &places, &digest, again)
        })?;
    let views = views(request, &built)?.ok_or("the library and what describes it do not belong together")?;

    let lock = read(&own_lock)?;
    write(&options.lock, &lock)?;
    let versions = versions(&lock, request)?;
    // Those of the crate that names the others say nothing that the request does not.
    let sources = sources.into_iter().filter(|(file, _)| !file.starts_with(&out)).collect();
    let state = state(tools, &places, &sources, request, &versions)?;
    places.publish(&built.library, request, &views, &state)?;
    for ((krate, view), version) in request.crates.iter().zip(&views).zip(&versions) {
        let all = |key: &str| member(view, key).map(items).unwrap_or_default();
        // The others are there, under another path.
        let left_out = all("skipped").iter().filter(|one| member(one, "instead").is_none()).count();
        println!("{} {version}: {} functions, {left_out} left out", krate.by, all("functions").len());
    }
    Ok(())
}

impl Places {
    /// Brings order into what an interrupted import has left.
    fn tidy(&self) -> Result<()> {
        if self.old.exists() && !self.current.exists() {
            std::fs::rename(&self.old, &self.current)
                .map_err(|e| format!("cannot restore {}: {e}", self.current.display()))?;
        }
        [&self.old, &self.next].into_iter().try_for_each(|dir| remove(dir))
    }

    /// Puts all files in place at once.
    fn publish(&self, library: &Path, request: &Request, views: &[String], state: &str) -> Result<()> {
        let copy = || {
            std::fs::create_dir(&self.next)?;
            std::fs::copy(library, self.next.join(LIBRARY))?;
            for (krate, view) in request.crates.iter().zip(views) {
                std::fs::create_dir(self.next.join(&krate.by))?;
                std::fs::write(self.next.join(&krate.by).join(VIEW), view)?;
            }
            std::fs::write(self.next.join("state.json"), state)
        };
        let copied = copy().map_err(|e| format!("cannot write {}: {e}", self.next.display()));
        let replaced = copied.and_then(|()| replace(&self.next, &self.current, &self.old));
        if replaced.is_err() {
            // The first error is the one to report.
            let _ = remove(&self.next);
        }
        if replaced? {
            removed(&self.current, &self.old, std::fs::remove_dir_all(&self.old))?;
        }
        Ok(())
    }
}

fn compile(
    options: &Options,
    request: &Request,
    tools: &Tools,
    project: &Project,
    places: &Places,
    digest: &str,
    again: bool,
) -> Result<Built> {
    let flags = [(options.offline, "--offline"), (options.locked, "--locked")];
    let flags: Vec<_> = flags.into_iter().filter_map(|(given, flag)| given.then_some(flag)).collect();
    let mut rustc = library_build(tools, Some(&request.target), digest, &flags);
    let path = places.request.to_str().ok_or(format!("{} is not UTF-8", places.request.display()))?;
    rustc
        .args(["--cfg", &format!("blood_import={}", quoted(path))])
        .env("BLOOD_IMPORT", path)
        // Also for the other crates: what a local one requires is in its source.
        .env("RUSTC_WRAPPER", &tools.driver)
        // The driver reads sources where the libraries say that they are, and a cache can write other paths into them.
        .env_remove("BLOOD_RUSTC_CACHE")
        // Its messages are read.
        .env("CARGO_TERM_COLOR", "never");
    let messages = run_cargo(&mut rustc, again).map_err(|messages| {
        explain(&messages, request, &options.lock).unwrap_or("the Rust crates could not be built".into())
    })?;
    let (_, library) = library_in(&messages)?;
    let digest = tools.digest(&library)?;
    let original = original(&library, &digest, tools, project)?;
    Ok(Built { library, digest, view: String::new(), original, messages })
}

/// Runs cargo and returns what it prints, or its errors if it fails. The user sees those as they come, or if cargo only
/// checks `again` what it has done, in the end and only if there was something to do.
fn run_cargo(cargo: &mut Command, again: bool) -> Result<String> {
    let cannot = |e| format!("error: cannot run cargo: {e}");
    let mut running = cargo.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(cannot)?;
    let mut errors = BufReader::new(running.stderr.take().expect("it is a pipe"));
    let reader = std::thread::spawn(move || {
        let (mut all, mut line) = (Vec::new(), Vec::new());
        while errors.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
            if !again {
                let _ = std::io::stderr().write_all(&line);
            }
            all.append(&mut line);
        }
        String::from_utf8_lossy(&all).into_owned()
    });
    let output = running.wait_with_output().map_err(cannot)?;
    let errors = reader.join().expect("it does not panic");
    if again && (!output.status.success() || errors.contains(" Compiling ")) {
        eprint!("{errors}");
    }
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(errors)
    }
}

/// What the user can do about an error of cargo's or rustc's that doesn't say it. `lock` is the project's, and cargo names its copy.
fn explain(errors: &str, request: &Request, lock: &Path) -> Option<String> {
    let after = |text: &str, before: &str| {
        let (_, rest) = text.split_once(before)?;
        rest.split(['`', ' ', '@', '=']).next().map(str::to_string)
    };
    let newer = |krate: &str| format!("`{krate}` needs a newer Rust than {CHANNEL}");
    if let Some(line) = errors.lines().find(|line| line.contains(" requires rustc ")) {
        return Some(newer(line.trim().split('@').next()?));
    }
    // What is unstable in this version and not in the one that the crate was written for.
    if errors.contains("error[E0658]")
        && let Some(krate) = after(errors, "could not compile `").filter(|krate| krate != PACKAGE)
    {
        return Some(newer(&krate));
    }
    if let Some(krate) = lacks_something(errors, request) {
        let named = request.crates.iter().any(|one| one.name == krate);
        let older = if named { "it" } else { "the crate that needs it" };
        return Some(format!(
            "`{krate}` does not compile with Rust {CHANNEL}: it may need a newer one. An older version of {older} may work: \
             set its `version` in package.blood"
        ));
    }
    // Cargo goes on after a warning about the network. Only the last error counts.
    let last = &errors[errors.rfind("\nerror: ").map_or(0, |at| at + 1)..];
    // It advises `--offline` then, so this is not about the network.
    if last.contains("--locked was passed") {
        return Some(format!(
            "{} would have to change, and this command may not do that: run `blood check` to bring it up to date",
            lock.display()
        ));
    }
    const NO_NETWORK: [&str; 6] = [
        "--offline",
        "offline mode",
        "Could not resolve host",
        "Could not connect",
        "Failed to connect",
        "Timeout was reached",
    ];
    if !NO_NETWORK.iter().any(|text| last.to_lowercase().contains(&text.to_lowercase())) {
        return None;
    }
    let names = ["failed to download `", "package named `", "for the requirement `", "failed to get `"];
    let krate = names.iter().find_map(|before| after(last, before));
    let krate = krate.map_or("a crate".into(), |krate| format!("`{krate}`"));
    Some(format!("{krate} is not on this machine yet, and a network is needed to get it"))
}

/// The crate from a registry that uses a name or a method that is not there. It has compiled for its author, so our
/// version of `std` may be what lacks it.
fn lacks_something(errors: &str, request: &Request) -> Option<String> {
    const NOT_THERE: [&str; 8] = [
        "error[E0405]",
        "error[E0407]",
        "error[E0412]",
        "error[E0425]",
        "error[E0432]",
        "error[E0433]",
        "error[E0576]",
        "error[E0599]",
    ];
    let failed = || {
        errors.lines().filter_map(|line| line.strip_prefix("error: could not compile `")?.split('`').next())
    };
    let from_registry = |place: &str| {
        // Where cargo unpacks them: `<registry>/<name>-<version>/`.
        let (_, rest) = place.split_once("/registry/src/")?;
        let folder = rest.split('/').nth(1)?;
        let is_of = |name: &&str| {
            let version = folder.strip_prefix(name).and_then(|rest| rest.strip_prefix('-'));
            version.is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
        };
        let mut local = request.crates.iter().filter_map(|krate| krate.path.as_ref());
        if local.any(|path| Path::new(place).starts_with(path)) { None } else { failed().find(is_of) }
    };
    let mut lines = errors.lines();
    while let Some(line) = lines.next() {
        if NOT_THERE.iter().any(|error| line.starts_with(error))
            && let Some(place) = lines.find_map(|line| line.trim_start().strip_prefix("--> "))
            && let Some(krate) = from_registry(place)
        {
            return Some(krate.to_string());
        }
    }
    None
}

/// The library as rustc has made it, which cargo has copied. Others can lie beside it.
fn original(library: &Path, digest: &str, tools: &Tools, project: &Project) -> Result<PathBuf> {
    let deps = profile_directory(library, project)?.join("deps");
    let cannot = |e| format!("cannot read {}: {e}", deps.display());
    let length = library.metadata().map_err(cannot)?.len();
    for entry in std::fs::read_dir(&deps).map_err(cannot)?.flatten() {
        let path = entry.path();
        let is_one =
            path.extension().is_some_and(|e| e == "a") && entry.metadata().is_ok_and(|m| m.len() == length);
        if is_one && tools.digest(&path)? == digest {
            return Ok(path);
        }
    }
    Err(format!("{} is not in {}", library.display(), deps.display()))
}

/// What the driver has written for each crate, unless it belongs to another library.
fn views(request: &Request, built: &Built) -> Result<Option<Vec<String>>> {
    let line = digest_line(&built.digest);
    let view = |krate: &Wanted| match std::fs::read_to_string(
        built.original.with_file_name(format!("{}.bview.json", krate.by)),
    ) {
        Ok(text) => Ok(Some(text).filter(|text| text.contains(&line))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read what describes `{}`: {e}", krate.by)),
    };
    request.crates.iter().map(view).collect()
}

/// The driver compiles the local crates of the request in another way than those that they need. Cargo doesn't know that,
/// so it has to forget what was the one and is now the other.
fn forget_new_places(request: &Request, project: &Project, places: &Places) -> Result<()> {
    let list = places.work.join("local");
    let earlier = if list.exists() { read(&list)? } else { String::new() };
    let locals =
        request.crates.iter().filter_map(|krate| Some(format!("{}\t{}", krate.name, krate.path.as_ref()?)));
    let now: BTreeSet<String> = locals.collect();
    let earlier: BTreeSet<String> = earlier.lines().map(str::to_string).collect();
    for changed in now.symmetric_difference(&earlier) {
        forget(changed.split('\t').next().unwrap_or_default(), request, project)?;
    }
    write(&list, &now.into_iter().map(|line| line + "\n").collect::<String>())
}

/// Makes cargo compile a package again.
fn forget(package: &str, request: &Request, project: &Project) -> Result<()> {
    let all = project.build.join(&request.target).join("release/.fingerprint");
    for entry in std::fs::read_dir(&all).into_iter().flatten().flatten() {
        let name = entry.file_name();
        // `<package>-<hash>`
        if name.to_str().and_then(|name| name.rsplit_once('-')).is_some_and(|(name, _)| name == package) {
            remove(&entry.path())?;
        }
    }
    Ok(())
}

/// The version of each crate of the request, as the lock file has it.
fn versions(lock: &str, request: &Request) -> Result<Vec<String>> {
    let value = |package: &str, key: &str| {
        let value = package.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(" = \""))?;
        value.strip_suffix('"').map(str::to_string)
    };
    let packages: Vec<&str> = lock.split("[[package]]").skip(1).collect();
    let named = |name: &str| packages.iter().find(|package| value(package, "name").as_deref() == Some(name));
    let own = named(PACKAGE).copied().unwrap_or_default();
    let version = |krate: &Wanted| {
        // `"name",`, or `"name version",` if there are several.
        let needs = own.lines().filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\","));
        let mut needs =
            needs.map(|need| need.split(' ')).filter_map(|mut need| Some((need.next()?, need.next())));
        let (name, version) = needs.find(|(name, _)| *name == krate.name)?;
        version.map(str::to_string).or_else(|| value(named(name)?, "version"))
    };
    let version = |krate| version(krate).ok_or(format!("the lock file has no `{}`", krate.name));
    request.crates.iter().map(version).collect()
}

/// What the import was made from. `blood` compares all of it with what is there.
fn state(
    tools: &Tools,
    places: &Places,
    sources: &Digests,
    request: &Request,
    versions: &[String],
) -> Result<String> {
    let own = std::env::current_exe().map_err(|e| format!("cannot find myself: {e}"))?;
    let both = places.work.join("tools");
    let bytes = [&own, &tools.driver]
        .map(|file| std::fs::read(file).map_err(|e| format!("cannot read {}: {e}", file.display())));
    let [own, driver] = bytes;
    std::fs::write(&both, [own?, driver?].concat())
        .map_err(|e| format!("cannot write {}: {e}", both.display()))?;
    let variable = |name: &str| quoted(&std::env::var(name).unwrap_or_default());
    let mut list = Vec::new();
    for (file, digest) in sources {
        let file = file.to_str().ok_or(format!("{} is not UTF-8", file.display()))?;
        list.push(format!("  {{\"path\": {}, \"digest\": \"{digest}\"}}", quoted(file)));
    }
    let versions = request.crates.iter().zip(versions);
    let versions: Vec<_> =
        versions.map(|(krate, v)| format!("{}: {}", quoted(&krate.by), quoted(v))).collect();
    Ok(format!(
        "{{\n\"schema_version\": 1,\n\"request\": \"{}\",\n\"lock\": \"{}\",\n\"tools\": \"{}\",\n\"cpu\": {},\n\
         \"rustflags\": {},\n\"sources\": [\n{}\n],\n\"versions\": {{{}}}\n}}\n",
        tools.digest(&places.request)?,
        tools.digest(&places.krate.join("Cargo.lock"))?,
        tools.digest(&both)?,
        variable("BLOOD_CPU"),
        variable("RUSTFLAGS"),
        list.join(",\n"),
        versions.join(", ")
    ))
}

/// Leaves a file alone that has this text already.
fn write(path: &Path, text: &str) -> Result<()> {
    if std::fs::read(path).is_ok_and(|there| there == text.as_bytes()) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn remove_file(path: &Path) -> Result<()> {
    gone(path, std::fs::remove_file(path))
}

/// Removes a directory with all that is in it.
fn remove(path: &Path) -> Result<()> {
    gone(path, std::fs::remove_dir_all(path))
}

fn gone(path: &Path, removed: std::io::Result<()>) -> Result<()> {
    match removed {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("cannot remove {}: {e}", path.display())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_says_what_the_request_says() {
        let text = r#"{"target": "t", "profile": {"lto": true, "opt_level": null}, "crates": [
            {"name": "a-b", "as": "a_b", "version": "0.2, 0.2.5", "features": ["x", "y"], "default_features": false},
            {"name": "c", "as": "d", "path": "/q\"ä/c"}]}"#;
        let request = Request::parse(text).unwrap();
        let manifest = request.manifest();
        let a = r#"a_b = { package = "a-b", version = "0.2, 0.2.5", features = ["x", "y"], default-features = false }"#;
        let c = r#"d = { package = "c", path = "/q\"ä/c", features = [], default-features = true }"#;
        assert!(manifest.contains(&format!("[dependencies]\n{a}\n{c}\n")), "{manifest}");
        assert!(manifest.ends_with("[profile.release]\npanic = \"unwind\"\nlto = true\n"), "{manifest}");
        assert_eq!(request.source(), "extern crate a_b as a_b;\nextern crate d as d;\n");
    }

    #[test]
    fn the_version_is_that_of_the_crate_that_is_named() {
        let lock = "version = 4\n\n[[package]]\nname = \"blood-imports\"\nversion = \"0.0.0\"\ndependencies = [\n \"back\",\n \
                    \"syn 2.0.1\",\n]\n\n[[package]]\nname = \"syn\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"syn\"\n\
                    version = \"2.0.1\"\n\n[[package]]\nname = \"back\"\nversion = \"0.3.0\"\n";
        let text =
            r#"{"target": "t", "crates": [{"name": "syn", "as": "s"}, {"name": "back", "as": "back"}]}"#;
        assert_eq!(versions(lock, &Request::parse(text).unwrap()).unwrap(), ["2.0.1", "0.3.0"]);
        let text = r#"{"target": "t", "crates": [{"name": "other", "as": "other"}]}"#;
        assert!(versions(lock, &Request::parse(text).unwrap()).is_err());
    }

    #[test]
    fn only_the_last_error_is_about_the_network() {
        let lock = Path::new("rust.lock");
        let request = &Request::parse(r#"{"target": "t", "crates": []}"#).unwrap();
        let warned = "warning: spurious network error: Could not resolve host: x\nerror: could not compile `a` (lib)\n";
        assert_eq!(explain(warned, request, lock), None);
        let missing = "error: failed to select a version for the requirement `jiff = \"^9\"`\nAs a reminder, you're using offline mode";
        assert!(explain(missing, request, lock).unwrap().starts_with("`jiff` is not on this machine"));
    }

    #[test]
    fn what_our_rust_lacks_may_be_in_a_newer_one() {
        let registry = "/home/a b/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f";
        let text = format!(
            r#"{{"target": "t", "crates": [{{"name": "a-b", "as": "a_b"}}, {{"name": "own", "as": "own", "path": "{registry}/own-1.0.0"}}]}}"#
        );
        let request = &Request::parse(&text).unwrap();
        let said = |code: &str, place: &str, krate: &str| {
            let errors = format!(
                "   Compiling {krate} v1.0.0\nerror[{code}]: no method named `as_mut` found\n   --> {place}:5:7\n    |\n\n\
                 error: could not compile `{krate}` (lib) due to 1 previous error\n"
            );
            explain(&errors, request, Path::new("rust.lock"))
        };
        let (named, needed) =
            (format!("{registry}/a-b-1.0.0/src/lib.rs"), format!("{registry}/c-2-1.0.0/src/lib.rs"));
        let may = |krate: &str, older: &str| {
            Some(format!(
                "`{krate}` does not compile with Rust {CHANNEL}: it may need a newer one. An older version of {older} may work: \
                 set its `version` in package.blood"
            ))
        };
        for code in ["E0599", "E0425", "E0432", "E0433"] {
            assert_eq!(said(code, &named, "a-b"), may("a-b", "it"));
        }
        assert_eq!(said("E0599", &needed, "c-2"), may("c-2", "the crate that needs it"));
        // Another error, the crate that names the others, what a build script wrote, a local crate, and one that lies there.
        assert_eq!(said("E0308", &named, "a-b"), None);
        assert_eq!(said("E0433", "src/lib.rs", PACKAGE), None);
        assert_eq!(said("E0425", "/p/target/release/build/a-b-1/out/x.rs", "a-b"), None);
        assert_eq!(said("E0599", "/p/back/src/lib.rs", "back"), None);
        assert_eq!(said("E0599", &format!("{registry}/own-1.0.0/src/lib.rs"), "own"), None);
        // What is certain is said as before.
        assert_eq!(said("E0658", &named, "a-b"), Some(format!("`a-b` needs a newer Rust than {CHANNEL}")));
    }
}
