//! The names that an operation has in Blood, which others may have already.

use crate::marks::ExposedType;
use crate::subset::{Collector, Crate, Function, Skipped};
use std::collections::HashSet;

impl Collector<'_, '_> {
    /// Whether the crate has a function `name` where this one would be.
    pub(super) fn is_name_taken(&self, owner: Option<&ExposedType>, name: &str) -> bool {
        let tcx = self.tcx;
        match owner {
            Some(owner) => {
                let impls = tcx.inherent_impls(owner.item).iter();
                impls
                    .flat_map(|i| tcx.associated_items(*i).in_definition_order())
                    .any(|other| other.opt_name().is_some_and(|other| other.as_str() == name))
            }
            None => self.functions.iter().any(|f| f.name.as_str() == name),
        }
    }
}

/// The name of the type that the operation has, inside of the type that has the function, or of the service of the library:
/// no type of the crate can be there.
pub(super) fn type_name(function: &Function) -> String {
    let owner = function.owner.as_deref().unwrap_or("Rust");
    function.name.split('_').fold(format!("{owner}.Started"), |name, part| {
        let mut letters = part.chars();
        letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).fold(name, |mut name, c| {
            name.push(c);
            name
        })
    })
}

/// Leaves out each start whose type would have the name of another one: of `a_b` and `a__b` only the first can be started.
pub fn check_names(krate: &mut Crate) {
    let mut names = HashSet::new();
    for f in &mut krate.functions {
        let name = start_name(f);
        let Some(awaited) = &mut f.awaited else { continue };
        if let Some(start) = &awaited.start
            && !names.insert(start.type_name.clone())
        {
            let reason = format!("its type would be the second one named `{}`", start.type_name);
            krate.skipped.push(Skipped { item: name, reason });
            awaited.start = None;
        }
    }
}

pub fn start_name(f: &Function) -> String {
    let owner = f.owner.as_ref().map(|owner| format!("{owner}::")).unwrap_or_default();
    format!("{owner}start_{}", f.name)
}
