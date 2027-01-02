//! Which methods of a type Blood gets, and why not the others.

use super::function::Called;
use super::instances::Offered;
use super::{Collector, Function, NOT_LISTED, Skipped};
use crate::erased;
use crate::marks::{self, ExposedType, Methods};
use crate::{reader, reasons};
use crate::traits::{self, Method, TraitMethod};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, TyCtxt};
use rustc_span::{Span, Symbol};

/// A method from a trait of the standard library, and the one in the `impl`, or why Blood cannot have it.
type OfStd<'tcx> = (&'static TraitMethod, Result<Method<'tcx>, String>);

/// What a method that cannot cross does.
enum Otherwise {
    /// Stops the build, because the mark asks for the method: where to report it, and what to do about it.
    Error(Span, &'static str),
    /// Is left out, and a note says so.
    Note,
}

/// The methods that Blood does not get although nobody has said so.
#[derive(Default)]
struct LeftOut {
    skipped: Vec<Skipped>,
    /// For an import, of each trait of the standard library those of its methods that give something around the value itself.
    around: Vec<(DefId, Vec<Symbol>)>,
}

/// Whether an import takes no notice of the method, as of everything that is hidden, internal by its name or not stable yet.
pub fn is_internal(tcx: TyCtxt<'_>, method: &ty::AssocItem) -> bool {
    let is_unstable = tcx.lookup_stability(method.def_id).is_some_and(|stability| stability.is_unstable());
    is_unstable || is_hidden(tcx, method.def_id) || method.name().as_str().starts_with("__")
}

/// Whether the method or the `impl` it stands in is `#[doc(hidden)]`.
fn is_hidden(tcx: TyCtxt<'_>, method: DefId) -> bool {
    tcx.is_doc_hidden(method) || tcx.is_doc_hidden(tcx.parent(method))
}

impl<'tcx> Collector<'_, 'tcx> {
    pub fn methods(&mut self, t: &ExposedType) -> Vec<Function> {
        if let Methods::None = t.methods {
            return Vec::new();
        }
        self.begin(t, None);
        if let Some(functions) = self.methods_of_closure(t) {
            return functions;
        }
        let of_std = self.offered_by_std(t);
        let methods = self.offered(t, &of_std);
        self.scope = t.elements.clone();
        self.check_listed(t, &methods, &of_std);
        let no_self = self.why_no_self(t);
        let mut functions = Vec::new();
        for some in of_std {
            functions.extend(self.method_of_std(t, some, &methods, no_self.as_ref()));
        }
        let (names, mut left_out) = (methods.iter().map(|some| some.name).collect::<Vec<_>>(), LeftOut::default());
        for (i, some) in methods.into_iter().enumerate() {
            // The same for a value and for a borrow of it, say: the first one that can cross.
            let name = some.name;
            if i > 0
                && names[i - 1] == name
                && functions.last().is_some_and(|f: &Function| f.name == name.as_str())
            {
                continue;
            }
            let is_last = names.get(i + 1) != Some(&name);
            functions.extend(self.method(t, some, is_last, no_self.as_ref(), &mut left_out));
        }
        let LeftOut { skipped: mut left_out, around } = left_out;
        for (of, methods) in around {
            let (item, reason) = (format!("{}::{}", t.name, self.tcx.item_name(of)), reasons::around_itself(&methods));
            left_out.push(Skipped { methods, ..Skipped::new(item, reason) });
        }
        self.note(t, &left_out);
        self.skipped.extend(left_out);
        functions
    }

    /// The methods that the type has by itself and from the traits that its mark names. One from a trait gets a `_` if its
    /// name is taken. An import offers every trait, and `of_std` are the methods that Blood has in another way.
    fn offered(&mut self, t: &ExposedType, of_std: &[OfStd<'tcx>]) -> Vec<Offered<'tcx>> {
        let tcx = self.tcx;
        let mut methods = self.own_methods(t);
        if self.import.is_some() {
            let absent = self.absent(t, &methods);
            self.skipped.extend(absent);
        }
        let is_plain = !self.objects.contains_key(&self.erased(t.ty(tcx)));
        let is_known = |name: Symbol| of_std.iter().any(|(m, _)| m.name == name.as_str());
        for mut some in self.methods_of_traits(t) {
            let of = tcx.parent(some.method.def_id);
            let is_of_std = self.import.is_some() && reader::is_of_std(tcx, of);
            if is_of_std && self.is_from_table(&some, is_plain, &is_known) {
                continue;
            }
            // `Iterator` has an `eq` and a `cmp`, too, and those of the values themselves are the ones that everybody means.
            let is_taken = |name| {
                methods.iter().any(|m: &Offered<'_>| m.name == name && tcx.parent(m.method.def_id) != of)
                    || is_of_std && is_known(name)
            };
            if is_taken(some.name) {
                some.name = Symbol::intern(&format!("{}_", some.name));
            }
            if self.import.is_some() {
                let own = some.impls.iter().filter_map(|of| tcx.impl_item_implementor_ids(*of).get(&some.method.def_id));
                self.offered.extend(own.map(|own| (*own, format!("{}::{}", t.name, some.name))));
            }
            if is_taken(some.name) {
                let reason = format!(
                    "`{}` has it, and the type has a method of its own, or of an earlier trait, with that name",
                    tcx.item_name(of)
                );
                self.skipped.push(Skipped::new(format!("{}::{}", t.name, some.name), reason));
            } else {
                methods.push(some);
            }
        }
        methods
    }

    fn offered_by_std(&self, t: &ExposedType) -> Vec<OfStd<'tcx>> {
        let tcx = self.tcx;
        let is_plain = !self.objects.contains_key(&self.erased(t.ty(tcx)));
        (traits::METHODS.iter())
            .filter(|m| m.for_plain || !is_plain)
            .filter_map(|m| Some((m, m.find(tcx, t)?)))
            // A `Copy` type is copied in Blood itself.
            .filter(|(m, _)| {
                m.name != "duplicate" || self.objects[&self.erased(t.ty(tcx))].drop_symbol.is_some()
            })
            .collect()
    }

    /// Reports the methods in the list of the mark that are not there.
    fn check_listed(&self, t: &ExposedType, methods: &[Offered<'tcx>], of_std: &[OfStd<'tcx>]) {
        let Methods::Listed(names) = &t.methods else { return };
        let has = |name: Symbol| {
            methods.iter().any(|m| m.name == name) || of_std.iter().any(|(m, _)| m.name == name.as_str())
        };
        for name in names.iter().filter(|n| !has(n.name)) {
            let message = format!(
                "has no public method `{name}`, neither of its own nor from a trait that Blood knows. For a \
                 method of another trait, name that: `traits = [Trait]`"
            );
            self.error(name.span, t.name.as_str(), &message);
        }
    }

    /// Describes a method from a trait of the standard library, or says why not.
    fn method_of_std(
        &mut self,
        t: &ExposedType,
        (of_trait, implemented): OfStd<'tcx>,
        methods: &[Offered<'tcx>],
        no_self: Option<&String>,
    ) -> Option<Function> {
        let item = format!("{}::{}", t.name, of_trait.name);
        let listed = match &t.methods {
            Methods::Listed(names) => match names.iter().find(|n| n.name.as_str() == of_trait.name) {
                Some(name) => Some(name.span),
                None => {
                    self.skipped.push(Skipped::new(item, NOT_LISTED.into()));
                    return None;
                }
            },
            Methods::All | Methods::Possible | Methods::None => None,
        };
        if methods.iter().any(|m| m.name.as_str() == of_trait.name) {
            // Then this is the one that the list means, too.
            let reason = "the type has a method of its own with the name of this one from a trait".into();
            self.skipped.push(Skipped::new(item, reason));
            return None;
        }
        if let Some(reason) = self.ruled_out(&item) {
            self.skipped.push(Skipped::new(item, reason));
            return None;
        }
        let function = implemented.and_then(|implemented| {
            let has_self = self.tcx.associated_item(implemented.0).is_method();
            match no_self.filter(|_| has_self) {
                Some(why) => Err(why.clone()),
                None => self.function(implemented, Some(t), Called::ByTrait(of_trait)),
            }
        });
        match (function, listed) {
            (Ok(function), _) => return Some(function),
            (Err(why), Some(span)) => {
                self.error(span, &item, &format!("cannot be exposed: {why}. Take it out of `methods`"));
            }
            (Err(reason), None) => self.skipped.push(Skipped::new(item, reason)),
        }
        None
    }

    /// Describes one of the methods that [`Self::offered`] has found, or says why not. If there is another one with the name,
    /// only the last says it. What a note is for goes into `left_out`.
    fn method(
        &mut self,
        t: &ExposedType,
        Offered { method, args, name, of, impls: _ }: Offered<'tcx>,
        is_last: bool,
        no_self: Option<&String>,
        left_out: &mut LeftOut,
    ) -> Option<Function> {
        let (tcx, item) = (self.tcx, format!("{}::{name}", t.name));
        let no_self = no_self.filter(|_| method.is_method());
        let with = t.with.iter().find(|with| {
            method.name() == with.method.name && (name == with.method.name || name == with.name())
        });
        let args = args.map_err(|why| with.map_or(why, |with| self.why_not_with(with)));
        let otherwise = match (with, &t.methods) {
            (Some(with), _) => Otherwise::Error(with.method.span, "Take it out of `with`"),
            (None, Methods::All) if marks::is_marked(tcx, method.def_id, "skip") => {
                self.skipped.push(Skipped::new(item, "marked `blood::skip`".into()));
                return None;
            }
            (None, Methods::All) => {
                let fix = "Change the method, or skip it with `#[blood::skip]`";
                Otherwise::Error(tcx.def_span(method.def_id), fix)
            }
            (None, Methods::Possible) if self.import.is_some() && is_internal(tcx, method) => return None,
            (None, Methods::Possible) if is_hidden(tcx, method.def_id) => {
                let reason = "the crate hides it from its documentation".into();
                left_out.skipped.push(Skipped::new(item, reason));
                return None;
            }
            (None, Methods::Possible | Methods::None) => Otherwise::Note,
            (None, Methods::Listed(names)) => match names.iter().find(|n| n.name == name) {
                Some(name) => {
                    let fix =
                        "Take it out of `methods`, and write a free function around it if Blood needs it";
                    Otherwise::Error(name.span, fix)
                }
                None => {
                    self.skipped.push(Skipped::new(item, NOT_LISTED.into()));
                    return None;
                }
            },
        };
        let function = match no_self.cloned().or(self.ruled_out(&item)) {
            Some(why) => Err(why),
            None => {
                let is_serde = self.asks_serde(method.def_id);
                let function = args.and_then(|args| {
                    // Its own type parameters come after those of the type.
                    if !is_serde {
                        let own = erased::new_parameters(tcx, method.def_id, args, t.elements.len());
                        self.scope.extend(own.into_iter().map(|name| match self.import {
                            // The type has the names of its definition, and an `impl` can have others.
                            Some(_) if t.elements.contains(&name) => Symbol::intern(&format!("{name}2")),
                            _ => name,
                        }));
                    }
                    self.function((method.def_id, args), Some(t), Called::Method { name, of })
                });
                self.scope = t.elements.clone();
                function
            }
        };
        match (function, otherwise) {
            (Ok(function), _) => return Some(function),
            (Err(_), _) if !is_last => {}
            (Err(why), Otherwise::Error(span, fix)) => {
                self.error(span, &item, &format!("cannot be exposed: {why}. {fix}"));
            }
            (Err(_), Otherwise::Note) if self.import.is_some() && self.gives_around_itself(method.def_id) => {
                let of = tcx.parent(method.def_id);
                match left_out.around.iter_mut().find(|(other, _)| *other == of) {
                    Some((_, names)) => names.push(name),
                    None => left_out.around.push((of, vec![name])),
                }
            }
            (Err(reason), Otherwise::Note) => left_out.skipped.push(Skipped::new(item, reason)),
        }
        None
    }

    /// Says which methods Blood does not get although nobody has said so. Whoever imports a crate finds them in the view.
    fn note(&self, t: &ExposedType, left_out: &[Skipped]) {
        if left_out.is_empty() || self.import.is_some() {
            return;
        }
        let message = format!("Blood does not get these methods of `{}`", t.name);
        let mut note = self.tcx.dcx().struct_span_note(t.span, message);
        left_out.iter().for_each(|s| {
            note.note(format!("`{}`: {}", s.item, s.reason));
        });
        note.emit();
    }

    /// Why a method of the type that takes `self` has to be asked for by name.
    fn why_no_self(&self, t: &ExposedType) -> Option<String> {
        let ty = t.ty(self.tcx);
        // Nobody can list a method for an import, so all are there.
        let is_possible = matches!(t.methods, Methods::Possible) && self.import.is_none();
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
