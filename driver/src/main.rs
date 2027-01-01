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
mod exact;
mod generic;
mod kinds;
mod makers;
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

/// A compiler cache for the dependencies, which are plain Rust. It knows nothing of the view, so the exposed crate and
/// the other members of its workspace never go through it.
const CACHE: &str = "BLOOD_RUSTC_CACHE";

/// A directory for what is made of a crate: the wrappers, the view, and how to do it again. With `only` in front of it
/// nothing is built after that. `tools/same.py` compares two drivers with it.
const DUMP: &str = "BLOOD_DUMP";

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
        // As `RUSTC_WRAPPER` in front of `RUSTC_WORKSPACE_WRAPPER`, which is this program too.
        Some(wrapped)
            if rest.len() > 1 && std::env::current_exe().is_ok_and(|own| own == Path::new(wrapped)) =>
        {
            let error = Command::new(command).args(rest).env_remove(CACHE).exec();
            fail(&format!("cannot run {}: {error}", command.display()));
        }
        _ if is_consumer(rest) => {
            let text = |a: &OsString| match a.to_str() {
                Some(a) => a.to_string(),
                None => fail(&format!("the argument `{}` is not UTF-8", a.display())),
            };
            compile(&text(command), &rest.iter().map(text).collect::<Vec<_>>());
        }
        _ => {
            let cache = std::env::var_os(CACHE).filter(|cache| !cache.is_empty());
            let error = match cache {
                Some(cache) => Command::new(cache).arg(command).args(rest).exec(),
                None => Command::new(command).args(rest).exec(),
            };
            fail(&format!("cannot run {}: {error}", command.display()));
        }
    }
}

fn is_consumer(args: &[OsString]) -> bool {
    let is_mark = |a: &OsString| a.as_encoded_bytes().starts_with(b"blood_driver=");
    args.windows(2).any(|w| w[0] == "--cfg" && is_mark(&w[1]))
}

fn compile(rustc: &str, args: &[String]) {
    if let Ok(dump) = std::env::var(DUMP)
        && !dump.starts_with("only:")
    {
        let name = args.windows(2).find(|w| w[0] == "--crate-name").map_or("crate", |w| &w[1]);
        let here = std::env::current_dir().unwrap_or_default();
        let lines = [&[here.display().to_string(), rustc.to_string()], args].concat().join("\n");
        let _ = std::fs::write(Path::new(&dump).join(format!("{name}.args")), lines);
    }
    let mut args = [&[rustc.to_string()], args].concat();
    let own = [
        "--cfg=blood",
        "--check-cfg=cfg(blood)",
        "--check-cfg=cfg(blood_driver, values(any()))",
        "-Zcrate-attr=feature(register_tool)",
        // For a mark on the crate itself.
        "-Zcrate-attr=feature(custom_inner_attributes)",
        "-Zcrate-attr=register_tool(blood)",
        // For Blood they are: see `erased::written`.
        "-Atype_alias_bounds",
    ];
    args.extend(own.map(String::from));

    // Under a name of our own, because the crate can have renamed it.
    let own_serde = serde_of(&args);
    args.extend(own_serde.as_ref().map(|path| format!("--extern={}={path}", wrappers::SERDE)));

    let mut collect = Collect { found: None, has_serde: own_serde.is_some() };
    run(&args, &mut collect);
    // Without an error there is always a result, except for calls that only print something.
    let Some((krate, library)) = collect.found else {
        return;
    };
    if let (None, Some(serde)) = (own_serde, &krate.serde) {
        let path = serde.to_str().unwrap_or_else(|| fail("the path of serde is not UTF-8"));
        args.push(format!("--extern={}={path}", wrappers::SERDE));
    }
    let wrappers = wrappers::module(&krate);
    if let Ok(dump) = std::env::var(DUMP) {
        let (directory, only) = dump.strip_prefix("only:").map_or((&*dump, false), |d| (d, true));
        let write = |kind: &str, text: &str| {
            let path = Path::new(directory).join(format!("{}.{kind}", krate.name));
            std::fs::write(&path, text)
                .unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", path.display())));
        };
        write("wrappers.rs", &wrappers);
        write("view.json", &view::json(&krate, ""));
        write("any.rs", &format!("{}\n{}", erased::declared(collect.has_serde), erased::SOURCE));
        if only {
            return;
        }
    }
    run(&args, &mut Build { wrappers });
    let view = view::json(&krate, &digest(&library));
    let path = library.with_extension("bview.json");
    std::fs::write(&path, view).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", path.display())));
}

/// Where the library is if the crate names serde, or the half of it with the traits, as a dependency.
fn serde_of(args: &[String]) -> Option<String> {
    let externs = args.windows(2).filter(|w| w[0] == "--extern").map(|w| &w[1]);
    let paths = externs.chain(args.iter().filter(|a| a.starts_with("--extern="))).filter_map(|e| {
        let (_, path) = e.trim_start_matches("--extern=").split_once('=')?;
        let file = Path::new(path).file_stem()?.to_str()?;
        let name = file.strip_prefix("lib")?.split('-').next()?;
        matches!(name, "serde" | "serde_core").then(|| path.to_string())
    });
    paths.last()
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
    has_serde: bool,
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
        // rustc takes it for a bug if short names are made and nothing is reported. The reasons in the view have some.
        tcx.dcx().reset_err_count();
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
            add_module(compiler, krate, "any", &erased::declared(self.has_serde));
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
        if self.wrappers.contains("crate::__blood_any::") {
            config.override_queries =
                Some(|_, providers| providers.queries.resolve_instance_raw = told_apart::resolve);
        }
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
        }
        if self.wrappers.contains("crate::__blood_any::") || self.wrappers.contains("mod serde_bridge") {
            makers::check(tcx);
        }
        tcx.dcx().abort_if_errors();
        Compilation::Continue
    }
}
