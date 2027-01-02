//! What a function lends of an object that Rust may copy. Blood has the bytes of such an object itself, and Rust may see a temporary
//! copy of them that ends with the call. So a text or a list that it lends crosses as a copy, too. Anything else that borrows from
//! one is refused in [`crate::borrows`].

use crate::borrows::{self, Known};
use crate::kinds::data::{Data, Nested, Passed};
use crate::subset::{Collector, Plain, PlainKind, Shape};
use rustc_middle::ty::{self, Region, Ty};

/// Why Blood cannot start such a function.
pub const OF_COPY: &str = "its result borrows from an object that is `Copy`, and only a result that owns its data outlives the call";

/// The lifetimes for which a function is lent such objects.
pub struct Lenders<'a, 'tcx> {
    known: &'a Known<'tcx>,
    lent_for: Vec<Region<'tcx>>,
}

impl<'a, 'tcx> Lenders<'a, 'tcx> {
    pub fn new(known: &'a Known<'tcx>, inputs: &[Ty<'tcx>], parameters: &[(String, Shape)]) -> Self {
        let lent_for = inputs.iter().zip(parameters).filter_map(|(ty, (_, shape))| {
            let Shape::Ref { to, .. } = shape.optional().unwrap_or(shape) else { return None };
            let Shape::Object(object) = &**to else { return None };
            // An `Option` of it has the same lifetime.
            let lent = ty.walk().filter_map(|part| part.as_type()).find_map(|ty| match *ty.kind() {
                ty::Ref(lifetime, ..) => Some(lifetime),
                _ => None,
            });
            lent.filter(|_| object.drop_symbol.is_none())
        });
        Lenders { known, lent_for: lent_for.collect() }
    }

    /// Whether something of the type `ty` may be of one of these, also if Blood only gets a copy of it.
    pub fn lend(&self, c: &Collector<'_, 'tcx>, ty: Ty<'tcx>) -> bool {
        borrows::lifetimes(c.tcx, ty).into_iter().any(|lifetime| self.reach(lifetime))
    }

    fn reach(&self, lifetime: Region<'tcx>) -> bool {
        self.lent_for.iter().any(|lent| self.known.outlives(*lent, lifetime))
    }

    /// Makes copies of the texts and lists in the result `shape` of the type `ty` that may be of one of these.
    pub fn copy(&self, c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &mut Shape) {
        match (&mut *shape, ty.kind()) {
            (Shape::Str | Shape::Slice { mutable: false, .. }, &ty::Ref(lifetime, to, _)) => {
                if self.reach(lifetime)
                    && let Some(copy) = copy_of(c, to, shape)
                {
                    *shape = copy;
                }
            }
            (Shape::Plain(Plain { kind: PlainKind::Option, variants, .. }), ty::Adt(_, args)) => {
                self.copy(c, args.type_at(0), &mut variants[1].fields[0].shape);
            }
            (Shape::Plain(Plain { kind: PlainKind::Tuple, variants, .. }), ty::Tuple(parts)) => {
                for (part, field) in parts.iter().zip(&mut variants[0].fields) {
                    self.copy(c, part, &mut field.shape);
                }
            }
            _ => {}
        }
    }
}

/// What owns a copy of the text or the list `lent`, which is a borrow of the type `to`.
fn copy_of<'tcx>(c: &Collector<'_, 'tcx>, to: Ty<'tcx>, lent: &Shape) -> Option<Shape> {
    let owned = match lent {
        Shape::Slice { element, .. } => match &**element {
            Shape::Scalar(name) => Shape::Vec(name),
            _ => {
                let &ty::Slice(element) = to.kind() else { return None };
                let of = c.data_type(element).ok().filter(|data| !data.moves())?;
                let flat = c.is_flat(element, &of);
                let source = format!("rt::vec::Vec<{}>", c.source(element));
                let data = Data::List { of: Box::new(of), flat };
                return Some(Shape::Nested(Nested { data, source, passed: Passed::AsSlice, is_deep: false }));
            }
        },
        _ => Shape::String,
    };
    // A `&Cow` leads to what may itself be a borrow.
    let is_cow = matches!(to.kind(), ty::Adt(adt, _) if !c.is_string(*adt) && !c.is_vec(*adt));
    Some(Shape::Copied(Box::new(if is_cow { Shape::Cow(Box::new(owned)) } else { owned })))
}
