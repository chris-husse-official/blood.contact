//! What is known about the crate while it is described.

use super::data;
use super::description::Skipped;
use super::paths::object_path;
use super::shape::Object;
use crate::erased::{self, Needs};
use crate::kinds::operation::marked::Runtime;
use crate::kinds::serde::take::{Serde, Value};
use crate::marks::{ExposedFunction, ExposedType, Marked, StandIn};
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::ty::{Ty, TyCtxt};
use rustc_span::{Span, Symbol};
use std::collections::{BTreeSet, HashMap};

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
    /// What the values in each generic type have, by its name.
    pub elements: HashMap<Symbol, Needs>,
    /// The parameters of generic types for which a value can get in: see `leads.rs`.
    pub takers: BTreeSet<(Symbol, usize)>,
    /// The type parameters of what is described at the moment.
    pub scope: Vec<Symbol>,
    pub stand_ins: &'a [StandIn],
    pub generic_data: data::Generics,
    pub data: data::Cell<'tcx>,
    pub exact: Vec<usize>,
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
            elements: HashMap::new(),
            takers: BTreeSet::new(),
            scope: Vec::new(),
            stand_ins: &marked.stand_ins,
            generic_data,
            data: Default::default(),
            exact: marked.exact.iter().copied().collect(),
        }
    }

    pub fn error(&self, span: Span, item: &str, message: &str) {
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
        self.types.iter().find_map(|t| Some((t, erased::matched(self.tcx, t, ty)?)))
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
        let symbol = format!("{}__{name}", self.prefix);
        if !symbol.is_ascii() {
            return Err(format!("its wrapper would be the symbol `{symbol}`, which is not ASCII"));
        }
        if let Some((other, _)) = self.symbols.get(&symbol) {
            return Err(format!("its wrapper would be `{symbol}`, and `{other}` has that one already"));
        }
        self.symbols.insert(symbol.clone(), (item, span));
        Ok(symbol)
    }
}
