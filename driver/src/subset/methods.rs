//! Which methods of a type Blood gets, and why not the others.

use super::function::Called;
use super::instances::Offered;
use super::{Collector, Function, NOT_LISTED, Skipped};
use crate::erased;
use crate::given;
use crate::kinds::object::fields::OpenField;
use crate::marks::{self, ExposedType, Methods};
use crate::{reader, reasons};
use crate::traits::{self, Method, TraitMethod};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, TyCtxt};
use rustc_span::{Span, Symbol};

/// A method from a trait of the standard library, and the one in the `impl`, or why Blood cannot have it.
pub(super) type OfStd<'tcx> = (&'static TraitMethod, Result<Method<'tcx>, String>);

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

/// Why Blood gets the method of a type of another crate only if the mark names it, if that is so.
pub(super) fn why_to_be_named(tcx: TyCtxt<'_>, method: DefId) -> Option<&'static str> {
    if is_hidden(tcx, method) {
        return Some(reasons::HIDDEN);
    }
    let is_unsafe = tcx.def_kind(method).is_fn_like()
        && tcx.fn_sig(method).skip_binder().safety().is_unsafe()
        && !tcx.codegen_fn_attrs(method).safe_target_features;
    is_unsafe.then(reasons::unsafe_to_be_named)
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
        let of_fields = self.open_fields(t);
        self.check_listed(t, &methods, &of_std, &of_fields);
        let no_self = self.why_no_self(t);
        let mut functions = Vec::new();
        for some in of_std {
            functions.extend(self.method_of_std(t, some, &methods, no_self.as_ref()));
        }
        for field in of_fields {
            // What a trait of std gives, as `hash`, has its name before a field.
            if functions.iter().any(|f: &Function| f.name == field.name) {
                let reason = "the type has another method with the name of this one".into();
                self.skipped.push(Skipped::new(format!("{}::{}", t.name, field.name), reason));
                continue;
            }
            functions.extend(self.method_of_field(t, field, &methods));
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
    pub(super) fn offered(&mut self, t: &ExposedType, of_std: &[OfStd<'tcx>]) -> Vec<Offered<'tcx>> {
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
    fn check_listed(
        &self,
        t: &ExposedType,
        methods: &[Offered<'tcx>],
        of_std: &[OfStd<'tcx>],
        of_fields: &[OpenField<'tcx>],
    ) {
        let names = t.methods.names();
        let has = |name: Symbol| {
            methods.iter().any(|m| m.name == name)
                || of_std.iter().any(|(m, _)| m.name == name.as_str())
                || of_fields.iter().any(|field| field.name == name.as_str())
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
        let listed = self.asked_for(t, of_trait.name, methods)?;
        let function = implemented.and_then(|implemented| {
            let has_self = self.tcx.associated_item(implemented.0).is_method();
            match no_self.filter(|_| has_self && listed.is_none()) {
                Some(why) => Err(why.clone()),
                None => self.function(implemented, Some(t), Called::ByTrait(of_trait)),
            }
        });
        self.or_reported(t, of_trait.name, function, listed)
    }

    /// The same for what it can do with a field.
    fn method_of_field(
        &mut self,
        t: &ExposedType,
        field: OpenField<'tcx>,
        methods: &[Offered<'tcx>],
    ) -> Option<Function> {
        let (name, listed) = (field.name.clone(), self.asked_for(t, &field.name, methods)?);
        let function = self.open_field(t, field).map_err(|why| erased::readable(why, &self.scope));
        self.or_reported(t, &name, function, listed)
    }

    /// Whether Blood gets what the driver offers as `name`, and where the mark lists it, if it does.
    fn asked_for(&mut self, t: &ExposedType, name: &str, methods: &[Offered<'tcx>]) -> Option<Option<Span>> {
        let item = format!("{}::{name}", t.name);
        let listed = match &t.methods {
            Methods::Listed(names) => match names.iter().find(|n| n.name.as_str() == name) {
                Some(name) => Some(name.span),
                None => {
                    self.skipped.push(Skipped::new(item, NOT_LISTED.into()));
                    return None;
                }
            },
            Methods::Beside(_) => t.methods.named(name).map(|name| name.span),
            Methods::All | Methods::Possible | Methods::None => None,
        };
        if methods.iter().any(|m| m.name.as_str() == name) {
            // Then this is the one that the list means, too. In an import somebody who looks for the name has found it.
            if !reasons::is_import() {
                let reason = "the type has a method of its own with the name of this one".into();
                self.skipped.push(Skipped::new(item, reason));
            }
            return None;
        }
        if let Some(reason) = self.ruled_out(&item) {
            self.skipped.push(Skipped::new(item, reason));
            return None;
        }
        Some(listed)
    }

    fn or_reported(
        &mut self,
        t: &ExposedType,
        name: &str,
        function: Result<Function, String>,
        listed: Option<Span>,
    ) -> Option<Function> {
        let item = format!("{}::{name}", t.name);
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
        let no_self = no_self.filter(|_| method.is_method() && t.methods.named(name.as_str()).is_none());
        let with = t.with.iter().find(|with| {
            let is_own = tcx.trait_of_assoc(method.def_id).is_none();
            method.name() == with.method.name && (is_own && name == with.method.name || name == with.name())
        });
        let args = args.map_err(|why| with.map_or(why, |with| self.why_not_with(with)));
        let taken = if of.behind == 0 && of.other.is_none() && method.is_method() { self.owner_with(t, method.def_id) } else { None };
        let (named, to_be_named) = (t.methods.named(name.as_str()), why_to_be_named(tcx, method.def_id));
        let fix = "Take it out of `methods`, and write a free function around it if Blood needs it";
        let otherwise = match (with, &t.methods) {
            (Some(with), _) => Otherwise::Error(with.method.span, "Take it out of `with`"),
            (None, Methods::All) if marks::is_marked(tcx, method.def_id, "skip") => {
                self.skipped.push(Skipped::new(item, "marked `blood::skip`".into()));
                return None;
            }
            (None, Methods::Beside(_)) if named.is_some() => Otherwise::Error(named.expect("it has been looked at").span, fix),
            (None, Methods::All | Methods::Possible | Methods::Beside(_)) if taken.is_some() => {
                let owner = taken.expect("it has been looked at");
                self.skipped.push(Skipped::new(item, format!("it is a method of `{owner}`, which it takes as `self`")));
                return None;
            }
            (None, Methods::All) => {
                let fix = "Change the method, or skip it with `#[blood::skip]`";
                Otherwise::Error(tcx.def_span(method.def_id), fix)
            }
            (None, Methods::Possible) if self.import.is_some() && is_internal(tcx, method) => return None,
            (None, Methods::Possible | Methods::Beside(_)) if to_be_named.is_some() => {
                left_out.skipped.push(Skipped::new(item, to_be_named.expect("it has been looked at").into()));
                return None;
            }
            (None, Methods::Possible | Methods::Beside(_) | Methods::None) => Otherwise::Note,
            // Nobody can list what the driver has added.
            (None, Methods::Listed(_)) if given::is_way(tcx, method.def_id) => Otherwise::Note,
            (None, Methods::Listed(names)) => match names.iter().find(|n| n.name == name) {
                Some(name) => Otherwise::Error(name.span, fix),
                None => {
                    self.skipped.push(Skipped::new(item, NOT_LISTED.into()));
                    return None;
                }
            },
        };
        let function = match no_self.cloned().or(self.ruled_out(&item)) {
            Some(why) => Err(why),
            None => {
                let function = args.and_then(|args| {
                    // Its own type parameters come after those of the type.
                    if !self.has_serde_values(method.def_id, args) {
                        let own = erased::new_parameters(tcx, method.def_id, args, &self.scope);
                        self.scope.extend(own);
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
        // Nobody has asked for more than what such a type is.
        if left_out.is_empty() || t.is_given || self.import.is_some() {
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
        let is_possible = matches!(t.methods, Methods::Possible | Methods::Beside(_)) && self.import.is_none();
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
