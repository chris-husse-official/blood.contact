//! The description of one function: the steps in their order, each in a module of its own. The first step that refuses says why
//! the function does not cross, so another order would give other reasons.

use super::instances::Of;
use super::names::Names;
use super::{Awaited, Collector, Function, Shape, Skipped, callable, constant, parameters};
use crate::borrows::Borrows;
use crate::erased;
use crate::kinds::{forever, rows};
use crate::kinds::array::take::{OneByOne, one_by_one};
use crate::kinds::object::boxed;
use crate::kinds::object::lends::OF_COPY;
use crate::kinds::operation::names::start_name;
use crate::marks::{ExposedFunction, ExposedType};
use crate::reasons;
use crate::traits::{Method, TraitMethod, VARIANT};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::GenericArgsRef;
use rustc_span::Symbol;

/// Which function of a type or of a module is described.
#[derive(Clone, Copy)]
pub enum Called<'a> {
    /// One that the type has by itself or from a trait that its mark names.
    Method {
        name: Symbol,
        of: Of,
    },
    ByTrait(&'a TraitMethod),
    Free(&'a ExposedFunction),
}

/// What every step is asked about.
pub struct Asked<'a, 'tcx> {
    /// For a method that `owner` has from a trait, the one in the `impl`.
    pub item: DefId,
    pub args: GenericArgsRef<'tcx>,
    pub owner: Option<&'a ExposedType>,
    called: Called<'a>,
}

impl<'a, 'tcx> Asked<'a, 'tcx> {
    pub fn new(
        item: DefId,
        args: GenericArgsRef<'tcx>,
        owner: Option<&'a ExposedType>,
        called: Called<'a>,
    ) -> Self {
        Asked { item, args, owner, called }
    }

    pub fn of_trait(&self) -> Option<&'a TraitMethod> {
        match self.called {
            Called::ByTrait(of) => Some(of),
            Called::Method { .. } | Called::Free(_) => None,
        }
    }

    /// What the wrapper calls `Self`.
    pub fn self_is(&self) -> Of {
        match self.called {
            Called::Method { of, .. } => of,
            Called::ByTrait(_) | Called::Free(_) => Of { by: "", behind: 0, other: None },
        }
    }

    /// The name in Blood, without that of the type.
    pub fn name(&self) -> Symbol {
        match self.called {
            Called::ByTrait(m) => Symbol::intern(m.name),
            Called::Free(free) => free.name,
            Called::Method { name, .. } => name,
        }
    }

    /// Whether it is the one that takes an enum apart: see [`crate::kinds::parts`].
    pub fn takes_apart(&self) -> bool {
        self.of_trait().is_some_and(|of| of.name == VARIANT)
    }

    pub fn is_of_alias(&self) -> bool {
        self.owner.is_some_and(|owner| owner.alias.is_some())
    }
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Describes a method of `owner` or a free function, or says why it cannot cross. For a method that `owner` has
    /// from a trait, `item` is the one in the `impl`.
    pub fn function(
        &mut self,
        (item, args): Method<'tcx>,
        owner: Option<&ExposedType>,
        called: Called<'_>,
    ) -> Result<Function, String> {
        self.described(Asked { item, args, owner, called }).map_err(|why| erased::readable(why, &self.scope))
    }

    fn described(&mut self, asked: Asked<'_, 'tcx>) -> Result<Function, String> {
        let tcx = self.tcx;
        let Asked { item, args, owner, called } = asked;
        if let Some(owner) = owner {
            self.begin(owner, Some(item));
        }
        callable::check_stable(tcx, item)?;
        if constant::is_one(tcx, item) {
            return self.constant(&asked);
        }
        if reasons::is_import() {
            if let Called::Free(free) = called
                && let Some(why) = self.ruled_out(free.name.as_str())
            {
                return Err(why);
            }
            if tcx.asyncness(item).is_async() {
                return Err(reasons::ASYNC.into());
            }
        }
        // For all other functions with type parameters, `args` has a type for each that stands for no closure.
        let closures = self.closure_bounds(item, args)?;
        self.values = if asked.of_trait().is_none() && self.has_serde_values(item, args) {
            self.values(item, &closures)?
        } else {
            Vec::new()
        };
        let signature = tcx.liberate_late_bound_regions(item, tcx.fn_sig(item).instantiate(tcx, args));
        let care = callable::care(tcx, item, signature)?;
        let signature = closures.in_signature(tcx, item, args, signature);

        let (signature, through) = self.receiver(&asked, signature)?;
        let mut names = parameters::names(tcx, &asked);
        let polled = self.polled(item, signature, &mut names)?;
        let (signature, polled) = polled.map_or((signature, None), |(signature, polled)| (signature, Some(polled)));
        let (signature, pins) = self.without_pins(item, signature, &names)?;
        // As the crate has it, in front of what the next steps make of it.
        let written = signature.output();
        let boxed = self.boxed(&asked, signature, &closures)?;
        let mut needed = self.needs_of_copies(written);
        needed.extend(rows::take::needs(tcx, signature.inputs().iter().copied().chain(closures.results())));
        let signature = boxed.as_ref().map_or(signature, |boxed| boxed.signature(tcx, signature));
        let signature = self.with_trait_objects(signature);
        let OneByOne { signature, names, joined } = one_by_one(self, signature, names);
        let (signature, behind) = self.with_one_borrow(item, signature);
        // One of these may be a trait object.
        let signature = if behind.is_empty() { signature } else { self.with_trait_objects(signature) };
        let elements = self.elements_of((item, args), asked.of_trait().is_some(), signature, &closures, needed)?;
        let parameters = self.parameters((item, args), signature, names, &closures)?;
        self.check_made(&parameters, &elements)?;
        let mut gives = self.gives(&asked, signature, polled.is_some())?;
        let said = self.said_by_bounds(&asked, &closures)?;
        let for_ever = (signature.inputs().iter().zip(&parameters).enumerate())
            .filter(|(_, (ty, (_, shape)))| forever::take::is_one(**ty, shape))
            .map(|(i, _)| i)
            .collect();
        let unwrapped = self.unwrapped(owner, signature);
        let signature = self.without_closures(signature, gives.output, &parameters)?;
        let Borrows { result: mut borrows, mut keeps } =
            self.borrowed(&asked, signature, &parameters, &mut gives, said.clone(), &closures)?;
        // A box for what borrows for several lifetimes has one that is as short as any of them.
        for output in boxed.iter().flat_map(|boxed| &boxed.others) {
            let signature = boxed::with_output(tcx, signature, *output);
            let mut gives = self.gives(&asked, signature, polled.is_some())?;
            let more = self.borrowed(&asked, signature, &parameters, &mut gives, said.clone(), &closures)?;
            let new: Vec<_> = more.keeps.into_iter().filter(|keep| !keeps.contains(keep)).collect();
            keeps.extend(new);
            for (all, more) in borrows.iter_mut().zip(more.result) {
                let new: Vec<_> = more.into_iter().filter(|source| !all.contains(source)).collect();
                all.extend(new);
                // What a parameter borrows itself outlives what is borrowed from it.
                let lends: Vec<_> =
                    all.iter().filter(|s| s.lifetime.is_none()).map(|s| s.parameter).collect();
                all.retain(|s| s.lifetime.is_none() || !lends.contains(&s.parameter));
            }
        }
        let Names { path, symbol, blood } = self.names(&asked)?;
        let block_on = gives.is_future.then(|| self.block_on()).transpose()?;

        // Last, because these reserve the names.
        let free = if let Called::Free(free) = called { Some(free) } else { None };
        let named_at = owner.map(|owner| owner.span).or(free.map(|free| free.span));
        let span = named_at.filter(|_| !item.is_local()).unwrap_or(tcx.def_span(item));
        let symbol = self.symbol(&symbol, blood.clone(), span)?;
        let mut function = Function {
            owner: owner.map(|o| o.name.to_string()),
            name: asked.name().to_string(),
            path,
            symbol,
            lent_symbol: None,
            by_place: Default::default(),
            generics: std::mem::take(&mut self.values),
            parameters,
            result: gives.result,
            error: gives.error,
            borrows,
            keeps,
            elements,
            awaited: None,
            around: pins.result.with(boxed.map(|boxed| boxed.around).unwrap_or_default()),
            is_turned: gives.is_turned,
            through,
            pinned: pins.arguments,
            polled,
            joined,
            for_ever,
            unwrapped,
            behind,
            care,
        };
        if let Some(block_on) = block_on {
            let start = if gives.is_of_copy { Err(OF_COPY.into()) } else { self.start(item, owner, signature, gives.output, &function) };
            let start = match start {
                Ok(start) => Some(start),
                Err(reason) => {
                    self.skipped.push(Skipped::new(start_name(&function), reason));
                    None
                }
            };
            function.awaited = Some(Awaited { block_on, with_local: false, start });
        }
        if let Some(Shape::Message { name, .. }) = &function.error {
            self.messages.entry(name.clone()).or_insert((gives.message_type, blood));
        }
        Ok(function)
    }
}
