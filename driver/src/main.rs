//! `blood-rustc`: rustc for one crate that Blood imports. `cargo blood build` installs it as
//! `RUSTC_WORKSPACE_WRAPPER`, so it is called as `blood-rustc <path of rustc> <arguments>`.
//!
//! The consumer crate is the one compiled with `--cfg blood_driver`; every other call is handed to
//! rustc unchanged. The consumer crate is compiled twice in this process:
//!
//! 1. analysis only: find the marked items and describe them ([`subset`]), or refuse them;
//! 2. the real build, with the generated wrappers ([`wrappers`]) added to the crate.
//!
//! Both runs also have the type that stands for those of Blood ([`erased`]).
//!
//! Then the view ([`view`]) is written beside the library, where cargo caches both together.
//!
//! With `--cfg blood_import="<path>"` instead, the crate only names others, and the file there says what to import of them
//! ([`import`]). Then the second run can show that something has to be left out, and both are done again without that.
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
extern crate rustc_type_ir;

mod borrows;
mod encode;
mod erased;
mod generic;
mod given;
mod import;
#[path = "../../cargo-blood/src/json.rs"]
mod json;
mod kinds;
mod makers;
mod marks;
mod parcel;
mod registered;
mod reader;
mod reasons;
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
use rustc_span::{SourceFileHash, SourceFileHashAlgorithm, Symbol};
use rustc_target::spec::PanicStrategy;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};

/// A compiler cache for the dependencies, which are plain Rust. It knows nothing of the view, so the exposed crate and
/// the other members of its workspace never go through it.
const CACHE: &str = "BLOOD_RUSTC_CACHE";

/// The digest of this program, from `cargo-blood`. The crate depends on it as if it had asked for it with `env!`, so cargo
/// builds it again when the driver has changed. As an argument it would make another crate of it to rustc, and nothing
/// of the last build could be used again.
const DRIVER: &str = "BLOOD_DRIVER";

/// A directory for what is made of a crate: the wrappers, the view, and how to do it again. With `only` in front of it
/// nothing is built after that. `tools/same.py` compares two drivers with it.
const DUMP: &str = "BLOOD_DUMP";

/// Where the request of an import is, for the crates on this machine, which are compiled with the marks in them.
const IMPORT: &str = "BLOOD_IMPORT";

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
            let (rustc, args) = (text(command), rest.iter().map(text).collect::<Vec<_>>());
            match args.iter().find_map(|a| a.strip_prefix("blood_import=")) {
                Some(path) => import_crates(&rustc, &args, path),
                None => compile(&rustc, &args),
            }
        }
        _ => {
            let cache = std::env::var_os(CACHE).filter(|cache| !cache.is_empty());
            let error = match cache {
                Some(cache) => Command::new(cache).arg(command).args(rest).args(for_marks(rest)).exec(),
                None => Command::new(command).args(rest).args(for_marks(rest)).exec(),
            };
            fail(&format!("cannot run {}: {error}", command.display()));
        }
    }
}

fn is_consumer(args: &[OsString]) -> bool {
    args.windows(2).any(|w| w[0] == "--cfg" && (w[1] == "blood_driver" || w[1].as_encoded_bytes().starts_with(b"blood_import=")))
}

/// What a crate on this machine needs that says by marks what has to be there, if this is one that is imported.
fn for_marks(args: &[OsString]) -> &'static [&'static str] {
    let is_script = args.windows(2).any(|w| w[0] == "--crate-name" && w[1] == "build_script_build");
    let (Some(request), Some(own), false) =
        (std::env::var_os(IMPORT), std::env::var_os("CARGO_MANIFEST_DIR"), is_script)
    else {
        return &[];
    };
    let whole = |path: &Path| path.canonicalize().ok();
    let own = whole(Path::new(&own));
    let is_one = own.is_some()
        && request_at(Path::new(&request)).crates.iter().filter_map(|krate| krate.path.as_ref()).any(|path| whole(path) == own);
    if is_one { &MARKS } else { &[] }
}

/// What makes the marks known.
const MARKS: [&str; 4] =
    ["--cfg=blood", "--check-cfg=cfg(blood)", "-Zcrate-attr=feature(register_tool)", "-Zcrate-attr=register_tool(blood)"];

/// What the wrappers need of the compiler.
const FOR_WRAPPERS: [&str; 2] = [
    // For what keeps the statics of `registered`.
    "-Zcrate-attr=feature(used_with_arg)",
    // For the tag that a panic has on wasm.
    "-Zcrate-attr=feature(asm_experimental_arch)",
];

fn request_at(path: &Path) -> reader::Request {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| fail(&format!("cannot read {}: {e}", path.display())));
    reader::Request::parse(&text).unwrap_or_else(|| fail(&format!("{} is no list of crates", path.display())))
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
    args.extend(MARKS.iter().chain(&FOR_WRAPPERS).map(|arg| arg.to_string()));
    let own = [
        "--check-cfg=cfg(blood_driver)",
        // For a mark on the crate itself.
        "-Zcrate-attr=feature(custom_inner_attributes)",
        // For Blood they are: see `erased::written`.
        "-Atype_alias_bounds",
    ];
    args.extend(own.map(String::from));

    // Under a name of our own, because the crate can have renamed it.
    let own_serde = serde_of(&args);
    args.extend(own_serde.as_ref().map(|path| format!("--extern={}={path}", wrappers::SERDE)));

    let mut collect = Collect { found: None, has_serde: own_serde.is_some(), given: Default::default(), more: None };
    run(&args, &mut collect);
    // What a type gives that has got its name just now can have none either.
    while let Some(given) = collect.more.take() {
        collect.given = given;
        run(&args, &mut collect);
    }
    let given = given::module(&collect.given);
    // Without an error there is always a result, except for calls that only print something.
    let Some((mut krate, library)) = collect.found else {
        return;
    };
    krate.implements_with_serde = krate.implements && collect.has_serde;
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
        write("wrappers.rs", &format!("{wrappers}{given}"));
        write("view.json", &view::json(&krate, ""));
        write("any.rs", &format!("{}\n{}", erased::declared(collect.has_serde), erased::SOURCE));
        if only {
            return;
        }
    }
    let apart = (krate.apart.unwrap_or(0), kinds::apart::make::count_of_operations(&krate));
    let has_values = krate.implements || has_any(&wrappers);
    run(&args, &mut Build { wrappers, has_values, given, apart });
    let view = view::json(&krate, &digest(&library));
    let path = library.with_extension("bview.json");
    std::fs::write(&path, view).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", path.display())));
}

/// `path` is that of the request, as `--cfg` has it: between quotes.
fn import_crates(rustc: &str, args: &[String], path: &str) {
    reasons::set_import();
    let path = json::string_member(&format!("{{\"path\":{path}}}"), "path");
    let request = request_at(Path::new(&path.unwrap_or_else(|| fail("`blood_import` is no path"))));
    let mut args = [&[rustc.to_string()], args].concat();
    args.extend(["--check-cfg=cfg(blood_import, values(any()))", "-Atype_alias_bounds"].map(String::from));
    args.extend(FOR_WRAPPERS.map(String::from));

    let mut read = Read { request: &request, found: None };
    run(&args, &mut read);
    let Some(Found { source, serde, library }) = read.found else {
        return;
    };
    // One of the crates may have it, and then values of Blood have its traits.
    args.extend(serde.iter().map(|path| format!("--extern={}={path}", wrappers::SERDE)));
    let mut without = BTreeMap::new();
    let imported = loop {
        let mut collect =
            CollectImport { request: &request, source: &source, without: &without, has_serde: serde.is_some(), found: None };
        run(&args, &mut collect);
        let imported = collect.found.expect("without an error there is a result");
        let mut build = BuildImport { source: &source, wrappers: wrappers::module(&imported.krate), culprits: Vec::new() };
        run(&args, &mut build);
        if build.culprits.is_empty() {
            break imported;
        }
        if let Some(culprit) = imported.rule_out(build.culprits, &mut without) {
            eprintln!("error: {}", culprit.what);
            exit(1);
        }
    };
    let digest = digest(&library);
    for krate in &request.crates {
        let path = library.with_file_name(format!("{}.bview.json", krate.by));
        let view = view::of_one(&imported.krate.only(&krate.by), &krate.by, &digest);
        std::fs::write(&path, view).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", path.display())));
    }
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

/// Ends the process if nothing for Blood can be built in this way.
fn check_build(tcx: TyCtxt<'_>) {
    if tcx.crate_types() != [CrateType::StaticLib] {
        tcx.dcx().fatal("a crate for Blood is built as a `staticlib` and nothing else");
    }
    // On wasm it is a trap of the machine, unless `std` is built for more.
    if tcx.sess.panic_strategy() != PanicStrategy::Unwind && !tcx.sess.target.is_like_wasm {
        tcx.dcx().fatal(
            "this build does not unwind on a panic, so a panic would end the Blood program: \
             look for `-Cpanic` in `RUSTFLAGS` or in cargo's configuration",
        );
    }
}

fn library_of(tcx: TyCtxt<'_>) -> PathBuf {
    let (name, names) = (tcx.crate_name(LOCAL_CRATE), tcx.output_filenames(()));
    let library = rustc_session::output::out_filename(tcx.sess, CrateType::StaticLib, names, name);
    library.as_path().to_path_buf()
}

/// The first run.
struct Collect {
    /// The crate's description, and where the library will be.
    found: Option<(subset::Crate, PathBuf)>,
    has_serde: bool,
    /// The types that the driver has given a name, and the same with those that are new in the last run: see [`given`].
    given: given::Added,
    more: Option<given::Added>,
}

impl Callbacks for Collect {
    fn config(&mut self, config: &mut Config) {
        // The incremental cache belongs to the real build.
        config.opts.incremental = None;
        config.override_queries = Some(|_, providers| generic::provide(providers));
        // As plain rustc does: `Vec` in messages, not `std::vec::Vec`.
        config.opts.trimmed_def_paths = true;
        if !self.given.is_empty() {
            // The run before this one has reported the crate's own lints.
            config.opts.lint_cap = Some(rustc_lint_defs::Level::Allow);
        }
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        check_build(tcx);
        let krate = match subset::collect(tcx, &self.given) {
            Ok(krate) => krate,
            Err(more) => {
                tcx.dcx().reset_err_count();
                self.more = Some(more);
                return Compilation::Stop;
            }
        };
        tcx.dcx().abort_if_errors();
        // rustc takes it for a bug if short names are made and nothing is reported. The reasons in the view have some.
        tcx.dcx().reset_err_count();
        self.found = Some((krate, library_of(tcx)));
        Compilation::Stop
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        // Without `core`, a crate has no standard library beside it that the module could use.
        if !krate.attrs.iter().any(|a| a.has_name(rustc_span::sym::no_core)) {
            add_module(compiler, krate, "any", &erased::declared(self.has_serde));
        }
        if !self.given.is_empty() {
            add_module(compiler, krate, "given", &given::module(&self.given));
        }
        Compilation::Continue
    }
}

/// Adds a module to the crate that its source does not have. The `name` of each is different: rustc takes two texts
/// with one name for the same text.
fn add_module(compiler: &Compiler, krate: &mut rustc_ast::Crate, name: &str, source: &str) {
    use rustc_parse::parser::{AllowConstBlockItems, ForceCollect};
    erased::forget_module();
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
    given: String,
    /// Whether the crate or the wrappers name the types that stand for Blood's.
    has_values: bool,
    /// How many types of Blood the crate tells apart, and how many operations each can have.
    apart: (usize, usize),
}

impl Callbacks for Build {
    fn config(&mut self, config: &mut Config) {
        // The first run reported the crate's own lints. The wrappers are not the user's code: a crate
        // with `#![forbid(unsafe_code)]` has kept its promise.
        config.opts.lint_cap = Some(rustc_lint_defs::Level::Allow);
        // rustc uses what it knows from the last build as long as the crate is the same. What this driver answers
        // instead of rustc is not a part of the crate, so another answer has a directory of its own.
        if let Some(incremental) = &mut config.opts.incremental {
            incremental.push(told_apart::answers());
        }
        config.override_queries = Some(if self.has_values {
            |_, providers| {
                registered::provide(providers);
                providers.queries.resolve_instance_raw = told_apart::resolve;
            }
        } else {
            |_, providers| registered::provide(providers)
        });
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        depend_on_driver(compiler);
        if self.has_values {
            let (types, operations) = self.apart;
            let source = erased::SOURCE
                .replace("const APART: usize = 0;", &format!("const APART: usize = {types};"))
                .replace("const OPERATIONS: usize = 64;", &format!("const OPERATIONS: usize = {operations};"));
            add_module(compiler, krate, "any", &source);
        }
        if !self.given.is_empty() {
            add_module(compiler, krate, "given", &self.given);
        }
        add_module(compiler, krate, "wrappers", &self.wrappers);
        Compilation::Continue
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        if self.has_values {
            told_apart::check(tcx);
        }
        if self.has_values || has_serde_bridge(&self.wrappers) {
            makers::check(tcx);
        }
        tcx.dcx().abort_if_errors();
        Compilation::Continue
    }
}

fn depend_on_driver(compiler: &Compiler) {
    let driver = std::env::var(DRIVER).ok().map(|digest| Symbol::intern(&digest));
    compiler.sess.psess.env_depinfo.borrow_mut().insert((Symbol::intern(DRIVER), driver));
}

/// Whether the wrappers use the type that stands for those of Blood.
fn has_any(wrappers: &str) -> bool {
    wrappers.contains("crate::__blood_any::")
}

/// Whether Rust can make values of Blood.
fn can_make(wrappers: &str) -> bool {
    has_any(wrappers) || has_serde_bridge(wrappers)
}

fn has_serde_bridge(wrappers: &str) -> bool {
    wrappers.contains("mod serde_bridge")
}

fn add_wrappers(compiler: &Compiler, krate: &mut rustc_ast::Crate, wrappers: &str) {
    if has_any(wrappers) {
        add_module(compiler, krate, "any", erased::SOURCE);
    }
    add_module(compiler, krate, "wrappers", wrappers);
}

// ---- an import

/// The run that only looks at what the crates have.
struct Read<'a> {
    request: &'a reader::Request,
    found: Option<Found>,
}

struct Found {
    /// The module with the names for generic types.
    source: String,
    serde: Option<String>,
    library: PathBuf,
}

/// For every run before the last one.
fn only_look(config: &mut Config) {
    config.opts.incremental = None;
    config.override_queries = Some(|_, providers| generic::provide(providers));
    config.opts.trimmed_def_paths = true;
    config.opts.lint_cap = Some(rustc_lint_defs::Level::Allow);
}

impl Callbacks for Read<'_> {
    fn config(&mut self, config: &mut Config) {
        only_look(config);
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        check_build(tcx);
        let source = reader::read(tcx, self.request).source;
        tcx.dcx().abort_if_errors();
        tcx.dcx().reset_err_count();
        let of_name = |name: &str| tcx.crates(()).iter().find(|krate| tcx.crate_name(**krate).as_str() == name);
        let serde = of_name("serde_core").or_else(|| of_name("serde"));
        // Without texts, no value of Blood has its traits, and what asks for them is left out.
        let serde = serde.filter(|krate| erased::has_texts(tcx, **krate)).and_then(|krate| {
            let source = tcx.used_crate_source(*krate);
            source.rlib.as_ref().or(source.rmeta.as_ref())?.to_str().map(String::from)
        });
        self.found = Some(Found { source, serde, library: library_of(tcx) });
        Compilation::Stop
    }
}

/// The first of the two runs, with the names for generic types.
struct CollectImport<'a> {
    request: &'a reader::Request,
    source: &'a str,
    without: &'a BTreeMap<String, String>,
    has_serde: bool,
    found: Option<import::Library>,
}

impl Callbacks for CollectImport<'_> {
    fn config(&mut self, config: &mut Config) {
        only_look(config);
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        add_module(compiler, krate, "import", self.source);
        add_module(compiler, krate, "any", &erased::declared(self.has_serde));
        Compilation::Continue
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let import = reader::read(tcx, self.request);
        let library = import::collect(tcx, self.request, import, self.without);
        library.check_required(tcx, self.request);
        tcx.dcx().abort_if_errors();
        tcx.dcx().reset_err_count();
        self.found = Some(library);
        Compilation::Stop
    }
}

/// The second one. It ends before there is a library if it finds culprits.
struct BuildImport<'a> {
    source: &'a str,
    wrappers: String,
    culprits: Vec<import::Culprit>,
}

impl Callbacks for BuildImport<'_> {
    fn config(&mut self, config: &mut Config) {
        config.opts.lint_cap = Some(rustc_lint_defs::Level::Allow);
    }

    fn after_crate_root_parsing(&mut self, compiler: &Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        depend_on_driver(compiler);
        add_module(compiler, krate, "import", self.source);
        add_wrappers(compiler, krate, &self.wrappers);
        Compilation::Continue
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        if has_any(&self.wrappers) {
            self.culprits = told_apart::find(tcx);
        }
        if can_make(&self.wrappers) {
            self.culprits.extend(makers::find(tcx));
        }
        tcx.dcx().abort_if_errors();
        if self.culprits.is_empty() { Compilation::Continue } else { Compilation::Stop }
    }
}
