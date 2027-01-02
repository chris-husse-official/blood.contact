//! A `&mut` of an object that Rust may copy, or of data of any size, which a closure gets: Blood has the bytes or a copy, and
//! they go back when the closure ends.

use super::{Given, Helped};
use crate::subset::{Collector, Refusal, Shape};
use rustc_middle::ty::{self, Ty};

const BORROWS: &str = "is a `&mut` of something that borrows: Blood could put a borrow into it that ends too early. Let the closure \
                       give a new one";

impl<'tcx> Collector<'_, 'tcx> {
    /// The argument of a closure, if it is such a one.
    pub fn given_to_change(&self, ty: Ty<'tcx>) -> Option<Result<Given, Refusal<'tcx>>> {
        let ty::Ref(_, to, ty::Mutability::Mut) = *ty.kind() else { return None };
        let object = self.object(to).filter(|object| object.drop_symbol.is_none())?;
        if object.lifetimes > 0 {
            return Some(Err(Refusal { ty, why: BORROWS.into() }));
        }
        let changed = Helped { source: object.path.clone(), value: "value", shape: None, symbol: String::new() };
        let shape = Shape::Object(object);
        Some(Ok(Given { shape, changed: Some(changed), taken: Vec::new(), put_into: None }))
    }
    /// The same of data that crosses as a stream.
    pub fn data_to_change(&self, ty: Ty<'tcx>) -> Option<Result<Given, Refusal<'tcx>>> {
        let ty::Ref(lifetime, to, ty::Mutability::Mut) = *ty.kind() else { return None };
        let Ok(Shape::Nested(own)) = self.shape(to) else { return None };
        if own.data.has_object() {
            return None;
        }
        Some(self.parameter(to).and_then(|back| {
            let shape = self.result(Ty::new_imm_ref(self.tcx, lifetime, to))?;
            let changed = Helped { source: self.source(to), value: "value", shape: Some(back), symbol: String::new() };
            Ok(Given { shape, changed: Some(changed), taken: Vec::new(), put_into: None })
        }))
    }
}
