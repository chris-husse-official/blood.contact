//! A union is an object. Rust may make one of any public field, and put a value into one, but to read a field is unsafe: nothing
//! says which one is there. So Blood has `new_<field>` and `set_<field>`, and reads with the functions that the crate has.

use super::fields::OpenField;
use crate::marks::ExposedType;
use crate::subset::Collector;
use rustc_middle::ty::{self, GenericArgsRef, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    /// Both for each open field of the union `ty`, which `t` exposes, with `args` for what it is generic over. `own` is a `&mut`
    /// of it.
    pub fn union_fields(
        &self,
        t: &ExposedType,
        args: GenericArgsRef<'tcx>,
        ty: Ty<'tcx>,
        own: Ty<'tcx>,
    ) -> Vec<OpenField<'tcx>> {
        let ty::Adt(adt, of) = *ty.kind() else { return Vec::new() };
        let path = &self.paths[&t.named()];
        let mut all = Vec::new();
        for (name, ident, field) in self.fields_in(adt, of) {
            all.push(OpenField {
                name: format!("new_{name}"),
                args,
                parameters: vec![("value".into(), field)],
                gives: ty,
                path: format!("(|value| {path} {{ {ident}: value }})"),
                around: Default::default(),
            });
            // No field of a union has a drop, so what was there just goes.
            all.push(OpenField {
                name: format!("set_{name}"),
                args,
                parameters: vec![("self".into(), own), ("value".into(), field)],
                gives: self.tcx.types.unit,
                path: String::new(),
                around: ("{ let (this, value) = ".into(), format!("; this.{ident} = value; }}")),
            });
        }
        all
    }
}
