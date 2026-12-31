//! `blood-rustc`: rustc for one crate that Blood imports. `cargo blood build` installs it as
//! `RUSTC_WORKSPACE_WRAPPER`, so it is called as `blood-rustc <path of rustc> <arguments>`.
//!
//! The consumer crate is the one compiled with `--cfg blood_driver="<hash>"`; every other call is handed to
//! rustc unchanged. The consumer crate is compiled twice in this process:
//!
//! 1. analysis only: find the marked items and describe them ([`subset`]), or refuse them;
//! 2. the real build, with the generated wrappers ([`wrappers`]) added to the crate.
//!
//! Both runs also have the type that stands for those of Blood ([`erased`]).
//!
//! Then the view ([`view`]) is written beside the library, where cargo caches both together.
#![feature(rustc_private)]

extern crate rustc_abi;
extern crate rustc_ast;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_infer;
extern crate rustc_interface;
extern crate rustc_lint_defs;
extern crate rustc_middle;
extern crate rustc_parse;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_target;
extern crate rustc_trait_selection;

mod borrows;
mod closures;
mod encode;
mod erased;
mod generic;
mod marks;
mod operations;
mod parcel;
mod subset;
mod told_apart;
mod traits;
mod view;
mod wrappers;

use rustc_driver::{Callbacks, Compilation};
use rustc_hir::def_id::LOCAL_CRATE;
use rustc_interface::interface::{Compiler, Config};
use rustc_middle::ty::TyCtxt;
use rustc_session::config::CrateType;
use rustc_span::{SourceFileHash, SourceFileHashAlgorithm};
use rustc_target::spec::PanicStrategy;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some((command, rest)) = args.split_first() else { fail("this is run by `cargo blood build`") };
    match command.to_str() {
        // These two are for `cargo-blood`: the digests of files, and the `sources` of a view in a directory
        // from files that are each followed by their digest.
        Some("--digest") => rest.iter().for_each(|f| println!("{}", digest(Path::new(f)))),
        Some("--sources") => {
            let [directory, files @ ..] = rest else { fail("`--sources` needs a directory") };
            println!("{}", view::sources(Path::new(directory), files));
        }
        _ if is_consumer(rest) => {
            let text = |a: &OsString| match a.to_str() {
                Some(a) => a.to_string(),
                None => fail(&format!("the argument `{}` is not UTF-8", a.display())),
            };
            compile(&text(command), &rest.iter().map(text).collect::<Vec<_>>());
        }
        _ => {
            let error = Command::new(command).args(rest).exec();
            fail(&format!("cannot run {}: {error}", command.display()));
        }
    }
}

fn is_consumer(args: &[OsString]) -> bool {
    let is_mark = |a: &OsString| a.as_encoded_bytes().starts_with(b"blood_driver=");
    args.windows(2).any(|w| w[0] == "--cfg" && is_mark(&w[1]))
}

fn compile(rustc: &str, args: &[String]) {
    let mut args = [&[rustc.to_string()], args].concat();
    let own = [
        "--cfg=blood",
        "--check-cfg=cfg(blood)",
        "--check-cfg=cfg(blood_driver, values(any()))",
        "-Zcrate-attr=feature(register_tool)",
        "-Zcrate-attr=register_tool(blood)",
        // For Blood they are: see `erased::written`.
        "-Atype_alias_bounds",
    ];
    args.extend(own.map(String::from));

    let mut collect = Collect { found: None };
    run(&args, &mut collect);
    // Without an error there is always a result, except for calls that only print something.
    let Some((krate, library)) = collect.found else {
        return;
    };
    if let Some(serde) = &krate.serde {
        let path = serde.to_str().unwrap_or_else(|| fail("the path of serde is not UTF-8"));
        args.push(format!("--extern={}={path}", wrappers::SERDE));
    }
    run(&args, &mut Build { wrappers: wrappers::module(&krate) });
    let view = view::json(&krate, &digest(&library));
    let path = library.with_extension("bview.json");
    std::fs::write(&path, view).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", path.display())));
}

/// Runs the compiler, and ends the process if it reports an error.
fn run(args: &[String], callbacks: &mut (dyn Callbacks + Send)) {
    let status = rustc_driver::catch_with_exit_code(|| rustc_driver::run_compiler(args, callbacks));
    if status != 0 {
        exit(status);
    }
}

fn digest(path: &Path) -> String {
    let hash = std::fs::File::open(path)
        .and_then(|f| SourceFileHash::new(SourceFileHashAlgorithm::Blake3, f))
        .unwrap_or_else(|e| fail(&format!("cannot read {}: {e}", path.display())));
    hash.hash_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn fail(message: &str) -> ! {
    eprintln!("blood-rustc: {message}");
    exit(1)
}

/// The first run.
struct Collect {
    /// The crate's description, and where the library will be.
    found: Option<(subset::Crate, PathBuf)>,
}

impl Callbacks for Collect {
    fn config(&mut self, config: &mut Config) {
        // The incremental cache belongs to the real build.
        config.opts.incremental = None;
        // As plain rustc does: `Vec` in messages, not `std::vec::Vec`.
        config.opts.trimmed_def_paths = true;
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        if tcx.crate_types() != [CrateType::StaticLib] {
            tcx.dcx().fatal("a crate for Blood is built as a `staticlib` and nothing else");
        }
        // Wasm cannot unwind; a panic is a trap there.
        if tcx.sess.panic_strategy() != PanicStrategy::Unwind && !tcx.sess.target.is_like_wasm {
            tcx.dcx().fatal(
                "this build does not unwind on a panic, so a panic would end the Blood program: \
                 look for `-Cpanic` in `RUSTFLAGS` or in cargo's configuration",
            );
        }
        if tcx.sess.target.is_like_wasm
            && let Some(own) =
                tcx.crates(()).iter().chain([&LOCAL_CRATE]).find(|&&krate| tcx.has_global_allocator(krate))
        {
            tcx.dcx().fatal(format!(
                "`{}` has a `#[global_allocator]`. On wasm, Rust and Blood share one memory, so both must use Blood's \
                 allocator: put `#[cfg(not(target_family = \"wasm\"))]` on it",
                tcx.crate_name(*own)
            ));
        }
        let krate = subset::collect(tcx);
        tcx.dcx().abort_if_errors();
        let name = tcx.crate_name(LOCAL_CRATE);
        let library = rustc_session::output::out_filename(
            tcx.sess,
            CrateType::StaticLib,
            tcx.output_filenames(()),
            name,
        );
        self.found = Some((krate, library.as_path().to_path_buf()));
        Compilation::Stop
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        // Without `core`, a crate has no standard library beside it that the module could use.
        if !krate.attrs.iter().any(|a| a.has_name(rustc_span::sym::no_core)) {
            add_module(compiler, krate, "any", erased::DECLARED);
        }
        Compilation::Continue
    }
}

/// Adds a module to the crate that its source does not have. The `name` of each is different: rustc takes two texts
/// with one name for the same text.
fn add_module(compiler: &Compiler, krate: &mut rustc_ast::Crate, name: &str, source: &str) {
    use rustc_parse::parser::{AllowConstBlockItems, ForceCollect};
    let name = rustc_span::FileName::Custom(format!("blood {name}"));
    let strip = rustc_parse::lexer::StripTokens::Nothing;
    let parser = rustc_parse::new_parser_from_source_str(&compiler.sess.psess, name, source.into(), strip);
    let mut parser = rustc_parse::unwrap_or_emit_fatal(parser);
    match parser.parse_item(ForceCollect::No, AllowConstBlockItems::No) {
        Ok(item) => krate.items.push(item.expect("it is one module")),
        Err(error) => {
            error.emit();
        }
    }
}

/// The second run.
struct Build {
    wrappers: String,
}

impl Callbacks for Build {
    fn config(&mut self, config: &mut Config) {
        // The first run reported the crate's own lints. The wrappers are not the user's code: a crate
        // with `#![forbid(unsafe_code)]` has kept its promise.
        config.opts.lint_cap = Some(rustc_lint_defs::Level::Allow);
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        if self.wrappers.contains("crate::__blood_any::") {
            add_module(compiler, krate, "any", erased::SOURCE);
        }
        add_module(compiler, krate, "wrappers", &self.wrappers);
        Compilation::Continue
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        if self.wrappers.contains("crate::__blood_any::") {
            told_apart::check(tcx);
            tcx.dcx().abort_if_errors();
        }
        Compilation::Continue
    }
}
