//! What is known about the crate while it is described.

use super::names::in_ascii;
use super::data;
use super::description::{Function, Skipped};
use super::paths::object_path;
use super::shape::Object;
use crate::erased::{self, Needs};
use crate::given::Added;
use crate::import::Context;
use crate::kinds::operation::marked::Runtime;
use crate::kinds::serde::take::{Serde, Value};
use crate::marks::{ExposedFunction, ExposedType, Marked, StandIn};
use crate::{reader, reasons};
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::ty::{Ty, TyCtxt};
use rustc_span::{Span, Symbol};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

/// The types that cannot be there, by their names, and why. What the others can do without them is open.
pub type Refused = Vec<(String, String)>;

pub struct Collector<'a, 'tcx> {
    pub tcx: TyCtxt<'tcx>,
    /// What every symbol of this crate starts with.
    pub prefix: String,
    pub paths: HashMap<DefId, String>,
    pub types: &'a [ExposedType],
    /// The exposed free functions.
    pub functions: &'a [ExposedFunction],
    pub runtime: Runtime,
    /// The type parameters of the function that is being described.
    pub values: Vec<Value>,
    pub serde: Serde,
    /// Every symbol so far, with the item it is for and where to report that one.
    pub symbols: HashMap<String, (String, Span)>,
    /// The opaque types without their lifetimes, once [`Self::exposed_type`] has described them.
    pub objects: HashMap<Ty<'tcx>, Object>,
    /// The names of the errors that cross as text, each with its type, if it has one of that name, and the
    /// first function that returns it.
    pub messages: HashMap<String, (Option<DefId>, String)>,
    pub skipped: Vec<Skipped>,
    /// See [`Crate::offered`](super::Crate::offered).
    pub offered: Vec<(DefId, String)>,
    /// What the values in each generic type have, by its name.
    pub elements: HashMap<Symbol, Needs>,
    /// The parameters of generic types for which a value can get in: see `leads.rs`.
    pub takers: BTreeSet<(Symbol, usize)>,
    /// The generic types of which Blood has every part.
    pub open_data: BTreeSet<Symbol>,
    /// The type parameters of what is described at the moment.
    pub scope: Vec<Symbol>,
    pub stand_ins: &'a [StandIn],
    pub generic_data: data::Generics,
    pub data: data::Cell<'tcx>,
    pub exact: Vec<usize>,
    /// The types that functions give and that have no name yet.
    pub given: std::cell::RefCell<Added>,
    /// Whether what is looked at is next to a value of a type parameter: see [`Self::beside_values`].
    pub is_beside: std::cell::Cell<bool>,
    /// Whether this run has found some that the last one had not.
    pub is_given_more: std::cell::Cell<bool>,
    /// Only for an import.
    pub import: Option<&'a Context>,
    /// What [`Self::error`] has refused for an import.
    refused: RefCell<Refused>,
    /// For an import, the crate of what is described at the moment, with a dot: the types that are made for it belong there.
    /// Empty while nothing is described.
    pub within: String,
    /// For an import, whether what is described says something about what its crate needs of the standard library. What a type
    /// of that library has by itself does not: one file would bring the sockets and the processes.
    is_need: bool,
}

impl<'a, 'tcx> Collector<'a, 'tcx> {
    pub fn new(
        tcx: TyCtxt<'tcx>,
        paths: HashMap<DefId, String>,
        marked: &'a Marked,
        generic_data: data::Generics,
    ) -> Self {
        Collector {
            tcx,
            prefix: format!("__blood_{}", tcx.crate_name(LOCAL_CRATE)),
            paths,
            types: &marked.types,
            functions: &marked.functions,
            runtime: Default::default(),
            values: Vec::new(),
            serde: None,
            symbols: HashMap::new(),
            objects: HashMap::new(),
            messages: HashMap::new(),
            skipped: Vec::new(),
            offered: Vec::new(),
            elements: HashMap::new(),
            takers: BTreeSet::new(),
            open_data: BTreeSet::new(),
            scope: Vec::new(),
            stand_ins: &marked.stand_ins,
            generic_data,
            data: Default::default(),
            exact: marked.exact.iter().copied().collect(),
            given: Default::default(),
            is_beside: Default::default(),
            is_given_more: Default::default(),
            import: None,
            refused: Default::default(),
            within: String::new(),
            is_need: false,
        }
    }

    /// The collector for an import. No name of Rust starts with a digit or has a dot, and every symbol has the crate of its item.
    pub fn for_import(
        tcx: TyCtxt<'tcx>,
        paths: HashMap<DefId, String>,
        marked: &'a Marked,
        context: &'a Context,
    ) -> Self {
        let collector = Collector::new(tcx, paths, marked, data::Generics::new());
        Collector { prefix: "__blood".into(), import: Some(context), ..collector }
    }

    /// Ends the process, or what an import has asked for, if something was refused.
    pub fn stop_if_refused(&self) -> Result<(), Refused> {
        self.tcx.dcx().abort_if_errors();
        let refused = self.refused.take();
        if refused.is_empty() { Ok(()) } else { Err(refused) }
    }

    /// Why an import has to do without this item, if it has been found out before.
    pub fn ruled_out(&self, item: &str) -> Option<String> {
        self.import?.without.get(item).cloned()
    }

    pub fn error(&self, span: Span, item: &str, message: &str) {
        if self.import.is_some() {
            return self.refused.borrow_mut().push((item.into(), message.into()));
        }
        self.tcx.dcx().span_err(span, format!("`{item}` {message}"));
    }

    pub fn exposed(&self, item: DefId) -> Option<&ExposedType> {
        self.types.iter().find(|t| t.item == item)
    }

    /// The type with what its parameters stand for, whatever its lifetimes are.
    pub fn exposed_as(&self, ty: Ty<'tcx>) -> Option<&ExposedType> {
        self.exposed_with(ty).map(|(t, _)| t)
    }

    /// The same, and which parameter stands for each of the type's own.
    pub fn exposed_with(&self, ty: Ty<'tcx>) -> Option<(&ExposedType, Vec<usize>)> {
        let ty = self.erased(ty);
        let found = self.types.iter().find_map(|t| Some((t, erased::matched(self.tcx, t, ty)?)));
        if let (None, Some(context)) = (&found, self.import.filter(|_| self.is_need)) {
            context.ask(self.tcx, &self.within, ty);
        }
        found
    }

    /// The opaque type as it is used in what is described at the moment.
    pub fn object(&self, ty: Ty<'tcx>) -> Option<Object> {
        if self.objects.is_empty() {
            return None;
        }
        let (t, of) = self.exposed_with(ty)?;
        let object = self.objects.get(&self.erased(t.ty(self.tcx)))?.clone();
        let path = object_path(&self.paths[&t.named()], object.lifetimes, &of);
        let of = of.iter().map(|p| self.scope[*p].to_string()).collect();
        Some(Object { path, of, ..object })
    }

    pub fn erased(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.tcx.erase_and_anonymize_regions(ty)
    }

    /// The symbol of the wrapper `name` for `item`, or why there can be none.
    pub fn symbol(&mut self, name: &str, item: String, span: Span) -> Result<String, String> {
        // `geom.flat.Point__new` is `geom__flat__0Point__new` in an import. A name inside of another one has a dot. No name of
        // Rust's starts with a digit, so none can have the symbol.
        let (name, between) = (in_ascii(name), if self.import.is_some() { "_" } else { "__" });
        let name = if self.import.is_some() { name.replacen('.', "__", 1) } else { name.into_owned() };
        let symbol = format!("{}{between}{}", self.prefix, name.replace('.', "__0"));
        if let Some((other, _)) = self.symbols.get(&symbol) {
            return Err(reasons::symbol_taken(&symbol, other));
        }
        self.symbols.insert(symbol.clone(), (item, span));
        Ok(symbol)
    }

    /// The symbol of one more wrapper for `f`. No function or type has a name that starts with a digit, so none can have such
    /// a symbol.
    pub fn symbol_beside(&self, f: &Function, what: &str) -> String {
        let krate = match self.import {
            Some(_) => f.owner.as_ref().unwrap_or(&f.name).split('.').next().unwrap_or_default().to_string(),
            None => self.tcx.crate_name(LOCAL_CRATE).to_string(),
        };
        let prefix = format!("__blood_{krate}__");
        let of = f.symbol.strip_prefix(&prefix).expect("every symbol starts with its crate");
        format!("{prefix}0{what}{of}")
    }

    // ---- what is described

    /// Begins with a type, or with its method `item`.
    pub fn begin(&mut self, t: &ExposedType, item: Option<DefId>) {
        self.within = crate_of(t.name);
        self.is_need = self.import.is_some()
            && (reader::named_in_std(self.tcx, t.ty(self.tcx)).is_none()
                || item.is_some_and(|item| !reader::is_of_std(self.tcx, item)));
    }

    /// Begins with a free function.
    pub fn begin_free(&mut self, f: &ExposedFunction) {
        self.within = crate_of(f.name);
        self.is_need = true;
    }

    pub fn end(&mut self) {
        self.within.clear();
        self.is_need = false;
    }
}

/// The crate at the start of a name of an import, with the dot. Names of a bridge have none.
fn crate_of(name: Symbol) -> String {
    name.as_str().split_once('.').map(|(krate, _)| format!("{krate}.")).unwrap_or_default()
}
