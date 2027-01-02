//! Closures that Rust gives. A `pub type` gives a `Box<dyn Fn(A) -> R>` a name, and with that it is an object like any
//! other, with one method: `call`. For what a function returns as `impl Fn(A) -> R` see [`super::boxed`].

use crate::borrows;
use crate::erased;
use crate::generic;
use crate::kinds::outcome;
use crate::marks::{ExposedType, Methods};
use crate::reasons;
use crate::subset::{Collector, Function, Refusal, Shape, Skipped};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, ClosureKind, FnSig, Region, Ty};
use rustc_span::sym;

/// The macro of the wrappers that calls a closure.
const CALL: &str = "called!";

impl<'tcx> Collector<'_, 'tcx> {
    /// The trait object that a box or a counted pointer holds.
    pub fn held(&self, ty: Ty<'tcx>) -> Option<&'tcx ty::List<ty::PolyExistentialPredicate<'tcx>>> {
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        let is_pointer = adt.is_box()
            || [sym::Arc, sym::Rc].iter().any(|name| self.tcx.is_diagnostic_item(*name, adt.did()));
        match *args.types().next().filter(|_| is_pointer)?.kind() {
            ty::Dynamic(bounds, _) => Some(bounds),
            _ => None,
        }
    }

    /// How the type is called, if it is a closure.
    fn call_kind(&self, ty: Ty<'tcx>) -> Option<ClosureKind> {
        self.tcx.fn_trait_kind_from_def_id(self.held(ty)?.principal_def_id()?)
    }

    /// The methods of `t`, if it is a closure.
    pub fn methods_of_closure(&mut self, t: &ExposedType) -> Option<Vec<Function>> {
        let kind = self.call_kind(t.ty(self.tcx))?;
        if let Methods::Listed(names) = &t.methods {
            let Some(other) = names.iter().find(|name| name.as_str() != "call") else {
                return Some(if names.is_empty() { Vec::new() } else { self.call_of(t, kind) });
            };
            self.error(other.span, t.name.as_str(), "is a closure, whose only method is `call`");
            return Some(Vec::new());
        }
        Some(self.call_of(t, kind))
    }

    fn call_of(&mut self, t: &ExposedType, kind: ClosureKind) -> Vec<Function> {
        self.scope = t.elements.clone();
        let item = format!("{}::call", t.name);
        match self.ruled_out(&item).map_or_else(|| self.call_method(t, kind), Err) {
            Ok(function) => vec![function],
            Err(why) => {
                let why = erased::readable(why, &self.scope);
                if reasons::is_import() {
                    self.skipped.push(Skipped::new(item, why));
                } else {
                    self.error(t.span, &item, &format!("cannot be exposed: {why}"));
                }
                Vec::new()
            }
        }
    }

    fn call_method(&mut self, t: &ExposedType, kind: ClosureKind) -> Result<Function, String> {
        let tcx = self.tcx;
        let alias = t.alias.expect("only a `pub type` can name one");
        let of_trait =
            self.held(t.ty(tcx)).and_then(|held| held.principal_def_id()).expect("a closure has one");
        // Whose parameters all lifetimes are, as for the methods of other types.
        let item = tcx.associated_items(of_trait).in_definition_order().find(|m| m.is_fn());
        let item = item.expect("the function that calls it").def_id;
        let lifetime =
            |of: DefId| Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(of)).into();
        let args = erased::arguments(tcx, alias, |_| erased::WORDS, |p| lifetime(p.def_id));
        let ty = tcx.type_of(alias).instantiate(tcx, args);
        let held = self.held(ty).expect("it was one with other lifetimes");
        let gets = held.principal().expect("the same").map_bound(|p| p.args.type_at(0));
        let gives = held.projection_bounds().next().map(|b| b.map_bound(|b| b.term.as_type()).transpose());
        let gives = gives.flatten().ok_or("it does not say what it gives")?;
        let free = |ty| generic::normalized(tcx, item, tcx.liberate_late_bound_regions(item, ty));
        let (gets, gives) = (free(gets), free(gives));
        let ty::Tuple(gets) = *gets.kind() else { return Err("its arguments are no list of types".into()) };

        // No lifetime of the arguments has this number.
        let of_call = Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
        let own = match kind {
            ClosureKind::Fn => Ty::new_imm_ref(tcx, of_call, ty),
            ClosureKind::FnMut => Ty::new_mut_ref(tcx, of_call, ty),
            ClosureKind::FnOnce => ty,
        };
        let refused = |name: &str, Refusal { ty, why }: Refusal<'tcx>| {
            reasons::parameter(name, ty, &why)
        };
        let mut parameters = vec![("self".to_string(), self.parameter(own).map_err(|e| refused("self", e))?)];
        for (i, ty) in gets.iter().enumerate() {
            let name = format!("arg{i}");
            if self.closure(&Default::default(), item, ty).is_some() {
                return Err(format!(
                    "`{name}` is a closure itself, and Blood can give one to a function only"
                ));
            }
            let shape = self.parameter(ty).map_err(|e| refused(&name, e))?;
            parameters.push((name, shape));
        }
        let signature: FnSig<'tcx> = tcx.mk_fn_sig(
            [own].into_iter().chain(gets.iter()),
            gives,
            false,
            rustc_hir::Safety::Safe,
            rustc_abi::ExternAbi::Rust,
        );
        let (ok, error) = outcome::take::split(self, gives);
        let result = self.result(ok).map_err(|Refusal { ty, why }| reasons::result(ty, &why))?;
        let error = error.map(|e| Ok::<_, String>((e, self.error_type(item, e)?))).transpose()?;
        let known = borrows::Known::in_body(tcx, item, args, signature, gives, Vec::new());
        let outputs: Vec<_> =
            [(ok, &result)].into_iter().chain(error.as_ref().map(|(ty, shape)| (*ty, shape))).collect();
        let borrows::Borrows { result: borrows, keeps } =
            borrows::sources(&known, signature, &outputs, &parameters, &|ty| self.alias(ty))
                .map_err(|why| reasons::advised(&why).to_string())?;
        let error = error.map(|(_, shape)| shape);
        let object = self.objects[&self.erased(t.ty(tcx))].clone();
        let symbol = self.symbol(&format!("{}__call", t.name), format!("{}::call", t.name), t.span)?;
        if let Some(Shape::Message { name, .. }) = &error {
            self.messages.entry(name.clone()).or_insert((None, format!("{}::call", t.name)));
        }
        Ok(Function {
            owner: Some(t.name.to_string()),
            name: "call".into(),
            path: CALL.into(),
            symbol,
            lent_symbol: None,
            by_place: Default::default(),
            generics: Vec::new(),
            parameters,
            result,
            error,
            borrows,
            keeps,
            elements: object.elements,
            awaited: None,
            around: Default::default(),
            through: "",
            joined: Vec::new(),
            for_ever: Vec::new(),
            pinned: Vec::new(),
            polled: None,
            unwrapped: Vec::new(),
            behind: Vec::new(),
            care: Default::default(),
            is_turned: false,
        })
    }
}
