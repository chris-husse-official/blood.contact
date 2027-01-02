//! Constants and statics: for Blood each is a function without parameters, which Rust answers.
//!
//! A `const` gives a new value each time, as it does where Rust names it. What a `static` holds stays where it is, so that is lent for
//! ever, or copied if nothing can change it: `rust.LIMIT().fetch_add(1)` is the one `LIMIT` of the program. One that is there only to
//! lead to something else, as a `LazyLock`, gives that.
//!
//! Of a `static mut`, only the caller can know that nobody changes it at the same time. So reading it is as an `unsafe` function is, and
//! so is `set_COUNT`, which gives it another value.

use super::function::{Asked, Called};
use super::instances::{Of, Offered};
use super::{Care, Collector, Function, Skipped};
use crate::borrows;
use crate::generic;
use crate::kinds::{forever, scalar};
use crate::marks::{ExposedFunction, ExposedType};
use crate::subset::names::Names;
use rustc_abi::ExternAbi;
use rustc_hir::Safety;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Mutability, Ty, TyCtxt, TypingEnv};
use rustc_span::Symbol;

/// How many steps lead from a static to what Blood gets of it.
const STEPS: usize = 4;

pub fn is_one(tcx: TyCtxt<'_>, item: DefId) -> bool {
    matches!(tcx.def_kind(item), DefKind::Const | DefKind::AssocConst | DefKind::Static { .. })
}

/// Whether only the caller can know that a use of it is sound.
fn is_unsafe(tcx: TyCtxt<'_>, item: DefId) -> bool {
    matches!(tcx.def_kind(item), DefKind::Static { mutability, safety, .. } if mutability.is_mut() || safety.is_unsafe())
}

/// A function that takes and gives nothing.
fn bare(name: Symbol, symbol: String) -> Function {
    Function {
        owner: None,
        name: name.to_string(),
        path: String::new(),
        symbol,
        lent_symbol: None,
        by_place: Default::default(),
        generics: Vec::new(),
        parameters: Vec::new(),
        result: scalar::take::unit(),
        error: None,
        borrows: Vec::new(),
        keeps: Vec::new(),
        elements: Vec::new(),
        awaited: None,
        around: Default::default(),
        is_turned: false,
        through: "",
        joined: Vec::new(),
        for_ever: Vec::new(),
        pinned: Vec::new(),
        polled: None,
        unwrapped: Vec::new(),
        behind: Vec::new(),
        care: Default::default(),
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The public constants that the type has by itself.
    pub(super) fn own_constants(&self, t: &ExposedType) -> Vec<Offered<'tcx>> {
        let tcx = self.tcx;
        // An import says itself that a constant is none of its items.
        if self.import.is_some() {
            return Vec::new();
        }
        let items = tcx.inherent_impls(t.item).iter().flat_map(|of| tcx.associated_items(*of).in_definition_order());
        let constants = items.filter(|item| is_one(tcx, item.def_id) && tcx.visibility(item.def_id).is_public());
        let offered = constants.filter_map(|item| {
            let args = generic::arguments(tcx, t, item.def_id)?;
            Some(Offered { method: item, args, name: item.name(), of: Of::own(t), impls: Vec::new() })
        });
        offered.collect()
    }

    /// Describes one of a type, of a trait or of a module, or says why it cannot cross.
    pub(super) fn constant(&mut self, asked: &Asked<'_, 'tcx>) -> Result<Function, String> {
        let (tcx, item, args) = (self.tcx, asked.item, asked.args);
        let ty = generic::normalized(tcx, item, tcx.type_of(item).instantiate(tcx, args));
        let Names { path, symbol, blood } = self.names(asked)?;
        let is_unsafe = is_unsafe(tcx, item);
        let (gives, value) = match tcx.def_kind(item) {
            DefKind::Static { .. } if is_unsafe => {
                let (gives, value) = self.in_static(item, ty, &format!("(*&raw const {path})"));
                (gives, format!("unsafe {{ {value} }}"))
            }
            DefKind::Static { .. } => self.in_static(item, ty, &path),
            _ if ty.is_unit() => return Err("it is a `()`, which says nothing".into()),
            _ => self.in_constant(item, ty, &path),
        };
        let result = self.result(gives).map_err(|e| self.about_value(e));
        let result = result.map_err(|e| format!("its type `{}` {}", e.ty, e.why))?;
        let signature = tcx.mk_fn_sig([], gives, false, Safety::Safe, ExternAbi::Rust);
        let elements = self.elements_of((item, args), false, signature, &Default::default(), Default::default())?;
        let known = borrows::Known::in_body(tcx, item, args, signature, gives, Vec::new());
        let borrows = borrows::sources(&known, signature, &[(gives, &result)], &[], &|ty| self.alias(ty))?.result;
        let span = asked.owner.map(|owner| owner.span).filter(|_| !item.is_local()).unwrap_or(tcx.def_span(item));
        let symbol = self.symbol(&symbol, blood, span)?;
        Ok(Function {
            owner: asked.owner.map(|owner| owner.name.to_string()),
            result,
            borrows,
            elements,
            // What stands in front of it makes the `()` of a call a statement.
            around: ("{ let () = ".into(), format!("; {value} }}")),
            care: Care { is_unsafe, features: None },
            ..bare(asked.name(), symbol)
        })
    }

    /// For a `static mut`, the function that gives it another value.
    pub fn setter(&mut self, f: &ExposedFunction) -> Option<Function> {
        let DefKind::Static { mutability: Mutability::Mut, .. } = self.tcx.def_kind(f.item) else { return None };
        let name = Symbol::intern(&format!("set_{}", f.name));
        let named = ExposedFunction { with: Vec::new(), name, ..*f };
        match self.set(&named) {
            Ok(function) => Some(function),
            Err(reason) => {
                self.skipped.push(Skipped::new(name.to_string(), reason));
                None
            }
        }
    }

    fn set(&mut self, f: &ExposedFunction) -> Result<Function, String> {
        let (tcx, item) = (self.tcx, f.item);
        let ty = tcx.type_of(item).instantiate_identity();
        let asked = Asked::new(item, ty::GenericArgs::empty(), None, Called::Free(f));
        let Names { path, symbol, blood } = self.names(&asked)?;
        let value = self.parameter(ty).map_err(|e| self.about_value(e));
        let value = value.map_err(|e| format!("its type `{}` {}", e.ty, e.why))?;
        let for_ever = if forever::take::is_one(ty, &value) { vec![0] } else { Vec::new() };
        let symbol = self.symbol(&symbol, blood, tcx.def_span(item))?;
        Ok(Function {
            path: format!("*&raw mut {path} = "),
            parameters: vec![("value".into(), value)],
            for_ever,
            around: ("{ ".into(), "; }".into()),
            care: Care { is_unsafe: true, features: None },
            ..bare(f.name, symbol)
        })
    }

    /// The value, or a slice of an array that is too long for one.
    fn in_constant(&self, item: DefId, ty: Ty<'tcx>, path: &str) -> (Ty<'tcx>, String) {
        let env = TypingEnv::non_body_analysis(self.tcx, item);
        // Rust keeps such a value for ever, if a `&` is asked of it.
        match self.as_slice(ty).filter(|_| ty.is_freeze(self.tcx, env) && !ty.needs_drop(self.tcx, env)) {
            Some(slice) => (slice, format!("&{path}")),
            None => (ty, path.into()),
        }
    }

    fn in_static(&self, item: DefId, ty: Ty<'tcx>, path: &str) -> (Ty<'tcx>, String) {
        let tcx = self.tcx;
        if let Some(slice) = self.as_slice(ty) {
            return (slice, format!("&{path}"));
        }
        let env = TypingEnv::non_body_analysis(tcx, item);
        if ty.is_freeze(tcx, env) && tcx.type_is_copy_modulo_regions(env, ty) {
            return (ty, path.into());
        }
        let lent = |ty| Ty::new_imm_ref(tcx, tcx.lifetimes.re_static, ty);
        let mut behind = Some(ty);
        for step in 0..STEPS {
            let Some(ty) = behind else { break };
            if self.result(lent(ty)).is_ok() {
                return (lent(ty), format!("&{}{path}", "*".repeat(step)));
            }
            behind = self.target(item, ty);
        }
        (lent(ty), format!("&{path}"))
    }

    /// What the type derefs to.
    fn target(&self, item: DefId, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let (tcx, env) = (self.tcx, TypingEnv::non_body_analysis(self.tcx, item));
        let deref = tcx.lang_items().deref_trait().filter(|deref| generic::implements(tcx, env, *deref, ty))?;
        debug_assert!(tcx.is_lang_item(deref, rustc_hir::LangItem::Deref));
        Some(generic::normalized(tcx, item, Ty::new_projection(tcx, tcx.lang_items().deref_target()?, [ty])))
    }

    /// The slice that stands for an array which Blood cannot have as one.
    fn as_slice(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Array(of, _) = *ty.kind() else { return None };
        let slice = Ty::new_ref(self.tcx, self.tcx.lifetimes.re_static, Ty::new_slice(self.tcx, of), Mutability::Not);
        (self.result(ty).is_err() && self.result(slice).is_ok()).then_some(slice)
    }
}
