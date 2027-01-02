//! The toolchain that `blood-rustc` works with: it loads its library of rustc, and every crate has to come from the same
//! one. Rustup knows where it is. Nothing here ever installs one.

use crate::record::Digests;
use crate::{Result, output};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CHANNEL: &str = env!("BLOOD_TOOLCHAIN");

/// The root of the toolchain, if it can compile for `target`. If not, the message says what to install.
pub fn find(target: &str) -> Result<PathBuf> {
    let for_target = if target == env!("BLOOD_HOST") { String::new() } else { format!(" --target {target}") };
    let install = format!("  rustup toolchain install {CHANNEL} --profile minimal{for_target}");
    let needs = "this package uses Rust crates, which needs";
    let rustup = Command::new("rustup")
        .args(["which", "rustc", "--toolchain", CHANNEL])
        .env("RUSTUP_AUTO_INSTALL", "0")
        .output()
        .map_err(|_| {
            format!("{needs} rustup: https://rustup.rs\nwith it, install Rust {CHANNEL}:\n{install}")
        })?;
    let rustc = PathBuf::from(String::from_utf8_lossy(&rustup.stdout).trim());
    let sysroot = rustc.ancestors().nth(2).filter(|_| rustup.status.success() && rustc.is_file());
    let sysroot = sysroot.filter(|sysroot| sysroot.join("lib/rustlib").join(target).is_dir());
    Ok(sysroot.ok_or(format!("{needs} Rust {CHANNEL}\n{install}"))?.to_path_buf())
}

/// What a build runs.
pub struct Tools {
    pub sysroot: PathBuf,
    /// `blood-rustc`, which lies beside this program.
    pub driver: PathBuf,
}

impl Tools {
    pub fn find(target: &str) -> Result<Tools> {
        let own = std::env::current_exe().map_err(|e| format!("cannot find myself: {e}"))?;
        Ok(Tools { sysroot: find(target)?, driver: own.with_file_name("blood-rustc") })
    }

    /// Cargo from the driver's toolchain, whatever toolchain the crate's directory selects.
    pub fn cargo(&self, command: &str) -> Command {
        let mut cargo = self.command(&self.sysroot.join("bin/cargo"));
        // Compiler caches know nothing of the view, so a cached library would come without one.
        cargo.arg(command).env("RUSTC", self.sysroot.join("bin/rustc")).env("RUSTC_WRAPPER", "");
        // A build script can run rustup's own `cargo`.
        cargo.env("RUSTUP_AUTO_INSTALL", "0");
        cargo
    }

    /// A program that is the driver or runs it.
    fn command(&self, program: &Path) -> Command {
        const PATH: &str = "LD_LIBRARY_PATH";
        let mut path: OsString = self.sysroot.join("lib").into();
        if let Some(more) = std::env::var_os(PATH).filter(|more| !more.is_empty()) {
            path.push(":");
            path.push(more);
        }
        let mut command = Command::new(program);
        command.env(PATH, path);
        command
    }

    pub fn digest(&self, file: &Path) -> Result<String> {
        Ok(output(self.command(&self.driver).arg("--digest").arg(file))?.trim().to_string())
    }

    pub fn digests(&self, files: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<Digests> {
        let files: Vec<PathBuf> = files.into_iter().map(|f| f.as_ref().to_path_buf()).collect();
        let digests = output(self.command(&self.driver).arg("--digest").args(&files))?;
        Ok(files.into_iter().zip(digests.lines().map(str::to_string)).collect())
    }

    /// The `sources` of a view that will be in `out`, which names them relative to itself.
    pub fn source_list(&self, out: &Path, sources: &Digests) -> Result<String> {
        let mut list = self.command(&self.driver);
        list.arg("--sources").arg(out);
        sources.iter().for_each(|(file, digest)| {
            list.arg(file).arg(digest);
        });
        Ok(output(&mut list)?.trim_end().to_string())
    }
}
