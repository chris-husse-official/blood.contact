//! `cargo blood build [-p CRATE] [--target T] [--out DIR]`: builds one crate with `blood-rustc` into
//! `DIR/libblood_rust.a` and `DIR/view.bview.json`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};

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
    check_replaceable(&options.out)?;
    let own = std::env::current_exe().map_err(|e| format!("cannot find myself: {e}"))?;
    let driver = own.with_file_name("blood-rustc");

    let mut rustc = cargo("rustc");
    rustc
        .args(["--lib", "--crate-type", "staticlib", "--release"])
        // With `panic = "abort"` in the crate's profile a panic would end the Blood program.
        .args(["--config", "profile.release.panic=\"unwind\""])
        .args(["--message-format", "json-render-diagnostics"])
        .args(options.package.iter().flat_map(|p| ["-p", p]))
        .args(options.target.iter().flat_map(|t| ["--target", t]))
        // Marks the consumer crate for the driver. Cargo does not notice a changed driver by itself, but
        // it does notice a changed argument.
        .args(["--", "--cfg", &format!("blood_driver=\"{}\"", digest(&driver, &driver)?)])
        .env("RUSTC_WORKSPACE_WRAPPER", &driver);
    let messages = output(&mut rustc)?;
    // The crate itself is built last.
    let artifact = messages.lines().rfind(|l| l.contains(r#""reason":"compiler-artifact""#));
    let files = artifact.map(|a| strings_after(a, r#""filenames":["#)).unwrap_or_default();
    let library = files.iter().find(|f| f.ends_with(".a")).ok_or("cargo reported no static library")?;
    let library = Path::new(library);

    let view = find_view(library, &digest(&driver, library)?)?;
    publish(library, &view, &options.out)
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

/// The driver has written the view next to the library as rustc made it, in cargo's build directory. Cargo
/// has copied only the library from there, and may keep others, so the digest tells which view is right.
fn find_view(library: &Path, digest: &str) -> Result<PathBuf> {
    let metadata = output(cargo("metadata").args(["--format-version", "1", "--no-deps"]))?;
    let directory = |key: &str| {
        let found = strings_after(&metadata, &format!("\"{key}\":"));
        found.into_iter().next().ok_or(format!("cargo metadata has no `{key}`"))
    };
    let (target, build) = (directory("target_directory")?, directory("build_directory")?);
    let profile = library.parent().and_then(|d| d.strip_prefix(&target).ok());
    let deps = Path::new(&build)
        .join(profile.ok_or("the library is outside cargo's target directory")?)
        .join("deps");
    let entries = std::fs::read_dir(&deps).map_err(|e| format!("cannot read {}: {e}", deps.display()))?;
    let views = entries.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".bview.json"));
    let expected = format!("\"lib_digest\": \"{digest}\"");
    let mut matching =
        views.filter(|v| std::fs::read_to_string(v).is_ok_and(|text| text.contains(&expected)));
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

/// The output directory is replaced as a whole, so it may hold nothing but an earlier output.
fn check_replaceable(out: &Path) -> Result<()> {
    let entries = match std::fs::read_dir(out) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot use {} for the output: {e}", out.display())),
    };
    match entries.flatten().map(|e| e.file_name()).find(|name| name != LIBRARY && name != VIEW) {
        None => Ok(()),
        Some(other) => Err(format!(
            "{} holds `{}`, which no build put there: `--out` needs a directory of its own",
            out.display(),
            other.display()
        )),
    }
}

/// Puts both files in place at once, so that Blood never sees one without the other.
fn publish(library: &Path, view: &Path, out: &Path) -> Result<()> {
    let sibling = |kind: &str| {
        let name = out.file_name().unwrap_or_default().display();
        out.with_file_name(format!(".{name}.{kind}-{}", std::process::id()))
    };
    let (new, old) = (sibling("new"), sibling("old"));
    let replace = || {
        std::fs::create_dir_all(&new)?;
        std::fs::copy(library, new.join(LIBRARY))?;
        std::fs::copy(view, new.join(VIEW))?;
        let replaces = out.exists();
        if replaces {
            std::fs::rename(out, &old)?;
        }
        std::fs::rename(&new, out)?;
        if replaces {
            for file in std::fs::read_dir(&old)? {
                std::fs::remove_file(file?.path())?;
            }
            std::fs::remove_dir(&old)?;
        }
        Ok(())
    };
    replace().map_err(|e: std::io::Error| format!("cannot write {}: {e}", out.display()))
}

#[cfg(test)]
mod tests {
    use super::strings_after;

    #[test]
    fn strings_of_cargo_json() {
        let json = r#"{"a":"x","files":["/a \"b\"/c\\d","/é"],"fresh":true}"#;
        assert_eq!(strings_after(json, r#""files":["#), [r#"/a "b"/c\d"#, "/é"]);
        assert_eq!(strings_after(json, r#""a":"#), ["x"]);
        assert!(strings_after(json, r#""none":"#).is_empty());
    }
}
