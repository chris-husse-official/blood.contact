//! Statics that the linker finds by their section: functions that run before `main` (`.init_array`), and lists that
//! crates put together over all of a program. Nobody asks for their symbols, and a linker takes an object out of a
//! static library only if somebody does. rustc asks for all of them where it links a program itself. Here the object
//! of the wrappers does, which is a part of every program that calls the crate.

use rustc_hir::def_id::{CrateNum, DefId};
use rustc_middle::middle::codegen_fn_attrs::CodegenFnAttrFlags;
use rustc_middle::middle::exported_symbols::ExportedSymbol;
use rustc_middle::ty::{Instance, TyCtxt};
use rustc_middle::util::Providers;
use rustc_session::cstore::CrateDepKind;
use std::fmt::Write;

/// Their symbols, in the crate and in everything that it depends on, without `std`.
pub fn symbols(tcx: TyCtxt<'_>) -> Vec<String> {
    let is_linked = |krate: CrateNum| tcx.dep_kind(krate) != CrateDepKind::MacrosOnly && !is_std(tcx, krate);
    let others = tcx.crates(()).iter().filter(|&&krate| is_linked(krate)).flat_map(|&krate| {
        tcx.exported_non_generic_symbols(krate).iter().filter_map(|(symbol, _)| match symbol {
            ExportedSymbol::NonGeneric(item) => Some(*item),
            _ => None,
        })
    });
    let name = |item| tcx.symbol_name(Instance::mono(tcx, item)).name.to_string();
    // For a static library rustc exports nothing of the crate itself but what has a name of C's.
    let own = tcx.hir_body_owners().map(|item| item.to_def_id());
    let mut symbols: Vec<_> = others.chain(own).filter(|&item| is_registered(tcx, item)).map(name).collect();
    symbols.sort();
    symbols.dedup();
    symbols
}

/// Whether the crate is a part of Rust itself.
fn is_std(tcx: TyCtxt<'_>, krate: CrateNum) -> bool {
    tcx.lookup_stability(krate.as_def_id()).is_some()
}

fn is_registered(tcx: TyCtxt<'_>, item: DefId) -> bool {
    if !tcx.is_static(item) {
        return false;
    }
    let attributes = tcx.codegen_fn_attrs(item);
    let used = CodegenFnAttrFlags::USED_COMPILER | CodegenFnAttrFlags::USED_LINKER;
    attributes.flags.intersects(used)
        && !attributes.flags.contains(CodegenFnAttrFlags::THREAD_LOCAL)
        && attributes.link_section.is_some()
}

/// Of the crate itself, rustc would keep these symbols inside of their object, as nobody outside of a static library
/// can ask for them.
pub fn provide(providers: &mut Providers) {
    providers.queries.is_reachable_non_generic = |tcx, item| {
        let default = rustc_interface::DEFAULT_QUERY_PROVIDERS.queries.is_reachable_non_generic;
        default(tcx, item) || is_registered(tcx, item.to_def_id())
    };
}

/// What makes the object of the wrappers ask for them. It has to stay when the linker removes what nobody uses, or the
/// lists go with it.
pub fn source(symbols: &[String]) -> String {
    if symbols.is_empty() {
        return String::new();
    }
    let mut source = String::from("\n    unsafe extern \"C\" {\n");
    for (i, symbol) in symbols.iter().enumerate() {
        let _ = writeln!(source, "        #[link_name = {symbol:?}] static REGISTERED_{i}: u8;");
    }
    source += "    }\n    #[repr(transparent)]\n    struct Registered(#[allow(dead_code)] *const u8);\n    unsafe impl rt::marker::Sync for Registered {}\n";
    let _ = write!(source, "    #[used(linker)]\n    static REGISTERED: [Registered; {}] = [", symbols.len());
    (0..symbols.len()).for_each(|i| {
        let _ = write!(source, "Registered(&raw const REGISTERED_{i}), ");
    });
    source + "];\n"
}
