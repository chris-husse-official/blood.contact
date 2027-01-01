//! Which methods of a type Blood gets, and why not the others.

use super::function::Called;
use super::instances::Offered;
use super::{Collector, Function, NOT_LISTED, Skipped};
use crate::erased;
use crate::marks::{self, ExposedType, Methods};
use crate::traits;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;
use rustc_span::Symbol;

/// Whether the method or the `impl` it stands in is `#[doc(hidden)]`.
fn is_hidden(tcx: TyCtxt<'_>, method: DefId) -> bool {
    tcx.is_doc_hidden(method) || tcx.is_doc_hidden(tcx.parent(method))
}

impl<'tcx> Collector<'_, 'tcx> {
    pub fn methods(&mut self, t: &ExposedType) -> Vec<Function> {
        if let Methods::None = t.methods {
            return Vec::new();
        }
        if let Some(functions) = self.methods_of_closure(t) {
            return functions;
        }
        let tcx = self.tcx;
        let mut methods = self.own_methods(t);
        for mut some in self.methods_of_traits(t) {
            let of = tcx.parent(some.method.def_id);
            let is_taken = |name| methods.iter().any(|m: &Offered<'_>| m.name == name && tcx.parent(m.method.def_id) != of);
            if is_taken(some.name) {
                some.name = Symbol::intern(&format!("{}_", some.name));
            }
            if is_taken(some.name) {
                let reason = format!(
                    "`{}` has it, and the type has a method of its own, or of an earlier trait, with that name",
                    tcx.item_name(of)
                );
                self.skipped.push(Skipped { item: format!("{}::{}", t.name, some.name), reason });
            } else {
                methods.push(some);
            }
        }
        self.scope = t.elements.clone();
        let is_plain = !self.objects.contains_key(&self.erased(t.ty(tcx)));
        let of_traits: Vec<_> = (traits::METHODS.iter())
            .filter(|m| m.for_plain || !is_plain)
            .filter_map(|m| Some((m, m.find(tcx, t)?)))
            // A `Copy` type is copied in Blood itself.
            .filter(|(m, _)| {
                m.name != "duplicate" || self.objects[&self.erased(t.ty(tcx))].drop_symbol.is_some()
            })
            .collect();
        if let Methods::Listed(names) = &t.methods {
            let has = |name: Symbol| {
                methods.iter().any(|m| m.name == name)
                    || of_traits.iter().any(|(m, _)| m.name == name.as_str())
            };
            for name in names.iter().filter(|n| !has(n.name)) {
                let message = format!(
                    "has no public method `{name}`, neither of its own nor from a trait that Blood knows. For a \
                     method of another trait, name that: `traits = [Trait]`"
                );
                self.error(name.span, t.name.as_str(), &message);
            }
        }

        let no_self = self.why_no_self(t);
        let (mut functions, mut left_out) = (Vec::new(), Vec::new());
        for (of_trait, implemented) in of_traits {
            let item = format!("{}::{}", t.name, of_trait.name);
            let listed = match &t.methods {
                Methods::Listed(names) => match names.iter().find(|n| n.name.as_str() == of_trait.name) {
                    Some(name) => Some(name.span),
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
                _ => None,
            };
            if methods.iter().any(|m| m.name.as_str() == of_trait.name) {
                // Then this is the one that the list means, too.
                let reason = "the type has a method of its own with the name of this one from a trait".into();
                self.skipped.push(Skipped { item, reason });
                continue;
            }
            let function = implemented.and_then(|implemented| {
                let has_self = tcx.associated_item(implemented.0).is_method();
                match no_self.as_ref().filter(|_| has_self) {
                    Some(why) => Err(why.clone()),
                    None => self.function(implemented, Some(t), Called::ByTrait(of_trait)),
                }
            });
            match (function, listed) {
                (Ok(function), _) => functions.push(function),
                (Err(why), Some(span)) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. Take it out of `methods`"));
                }
                (Err(reason), None) => self.skipped.push(Skipped { item, reason }),
            }
        }
        let names: Vec<Symbol> = methods.iter().map(|some| some.name).collect();
        for (i, Offered { method, args, name, of }) in methods.into_iter().enumerate() {
            // The same for a value and for a borrow of it, say: the first one that can cross.
            if i > 0 && names[i - 1] == name && functions.last().is_some_and(|f: &Function| f.name == name.as_str()) {
                continue;
            }
            let is_last = names.get(i + 1) != Some(&name);
            let no_self = no_self.as_ref().filter(|_| method.is_method());
            let item = format!("{}::{name}", t.name);
            // Where to report a method that has to cross, and what to do about it.
            let with = t.with.iter().find(|with| {
                method.name() == with.method.name && (name == with.method.name || name == with.name())
            });
            let args = args.map_err(|why| with.map_or(why, |with| self.why_not_with(with)));
            let required = match &t.methods {
                _ if with.is_some() => with.map(|with| (with.method.span, "Take it out of `with`")),
                Methods::All if marks::is_marked(tcx, method.def_id, "skip") => {
                    self.skipped.push(Skipped { item, reason: "marked `blood::skip`".into() });
                    continue;
                }
                Methods::All => {
                    let fix = "Change the method, or skip it with `#[blood::skip]`";
                    Some((tcx.def_span(method.def_id), fix))
                }
                Methods::Possible if is_hidden(tcx, method.def_id) => {
                    let reason = "the crate hides it from its documentation".into();
                    left_out.push(Skipped { item, reason });
                    continue;
                }
                Methods::Possible | Methods::None => None,
                Methods::Listed(names) => match names.iter().find(|n| n.name == name) {
                    Some(name) => {
                        let fix =
                            "Take it out of `methods`, and write a free function around it if Blood needs it";
                        Some((name.span, fix))
                    }
                    None => {
                        self.skipped.push(Skipped { item, reason: NOT_LISTED.into() });
                        continue;
                    }
                },
            };
            let function = match no_self {
                Some(why) => Err(why.clone()),
                None => {
                    let is_serde = self.asks_serde(method.def_id);
                    let function = args.and_then(|args| {
                        // Its own type parameters come after those of the type.
                        if !is_serde {
                            let own = erased::new_parameters(tcx, method.def_id, args, t.elements.len());
                            self.scope.extend(own);
                        }
                        self.function((method.def_id, args), Some(t), Called::Method { name, of })
                    });
                    self.scope = t.elements.clone();
                    function
                }
            };
            match (function, required) {
                (Ok(function), _) => functions.push(function),
                (Err(_), _) if !is_last => {}
                (Err(why), Some((span, fix))) => {
                    self.error(span, &item, &format!("cannot be exposed: {why}. {fix}"));
                }
                (Err(reason), None) => left_out.push(Skipped { item, reason }),
            }
        }
        if !left_out.is_empty() {
            let message = format!("Blood does not get these methods of `{}`", t.name);
            let mut note = tcx.dcx().struct_span_note(t.span, message);
            left_out.iter().for_each(|s| {
                note.note(format!("`{}`: {}", s.item, s.reason));
            });
            note.emit();
        }
        self.skipped.extend(left_out);
        functions
    }

    /// Why a method of the type that takes `self` has to be asked for by name.
    pub fn why_no_self(&self, t: &ExposedType) -> Option<String> {
        let ty = t.ty(self.tcx);
        let is_possible = matches!(t.methods, Methods::Possible);
        if !is_possible || self.is_fixed_size(ty) || self.objects.contains_key(&self.erased(ty)) {
            return None;
        }
        Some(format!(
            "`{}` is data that Blood holds itself, so each call sends all of it to Rust: list the method in `methods` \
             if that is wanted",
            t.name
        ))
    }
}
