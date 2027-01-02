//! Which types are slices, and lists of numbers that cross as their buffer. A slice may be a parameter and a result, in an
//! `Option` as well, where a parameter is no `&mut`. A `Vec` of numbers may be both, and a parameter also behind a `&mut`.

use crate::kinds::data::{Data, Nested, Passed};
use crate::kinds::object::listed;
use crate::reasons;
use crate::subset::{Collector, Plain, PlainKind, Refusal, Shape};
use rustc_middle::ty::{self, AdtDef, Ty, TypingEnv};
use rustc_span::sym;

/// Why there is no parameter `&&[T]` or `&&str`.
pub const BORROWS_TWICE: &str = "borrows a borrow: take it without the first `&`";

impl<'tcx> Collector<'_, 'tcx> {
    pub fn is_vec(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_diagnostic_item(sym::Vec, adt.did())
    }

    /// The element of a slice, which both languages read in place.
    pub fn element(&self, ty: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
        let plain = self.plain(ty).filter(|shape| !shape.owns_buffer());
        let why = match plain {
            // A list of these is another one in Rust: the wrapper moves the values.
            Some(shape @ Shape::Element { .. }) => return Ok(shape),
            Some(shape) if self.c_layout(ty).is_some_and(|(size, _)| size > 0) => return Ok(shape),
            Some(Shape::Plain(Plain { kind: PlainKind::Struct(_), .. })) => reasons::no_c_layout(),
            _ => "cannot be the element of a slice",
        };
        Err(Refusal::of(ty, why))
    }

    /// Size and alignment, if the type has the layout that C gives its fields in declaration order.
    pub fn c_layout(&self, ty: Ty<'tcx>) -> Option<(u64, u64)> {
        let layout = self.tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(ty)).ok()?;
        let (size, align) = (layout.size.bytes(), layout.align.abi.bytes());
        // Blood has another type for these.
        let is_phantom = ty.ty_adt_def().is_some_and(|adt| adt.is_phantom_data());
        if is_phantom || self.known(ty).is_some() || ty.ty_adt_def().is_some_and(|adt| self.is_range(ty, adt)) {
            return None;
        }
        match *ty.kind() {
            // In Blood these have 64 bits on every target.
            ty::Int(ty::IntTy::Isize) | ty::Uint(ty::UintTy::Usize) => (size == 8).then_some((size, align)),
            ty::Bool | ty::Int(_) | ty::Uint(_) | ty::Float(_) => Some((size, align)),
            ty::Adt(adt, args) if adt.is_struct() => {
                let (mut end, mut max_align) = (0u64, 1);
                for (i, field) in adt.non_enum_variant().fields.iter().enumerate() {
                    let (size, align) = self.c_layout(field.ty(self.tcx, args))?;
                    let offset = end.next_multiple_of(align);
                    if layout.fields.offset(i).bytes() != offset {
                        return None;
                    }
                    end = offset + size;
                    max_align = align.max(max_align);
                }
                (end.next_multiple_of(max_align) == size && max_align == align).then_some((size, align))
            }
            _ => None,
        }
    }
}

/// `&[element]` and `&mut [element]`. One that Blood cannot lay out crosses as a stream, and comes back as one if Rust changes it.
pub fn shape<'tcx>(
    c: &Collector<'_, 'tcx>,
    element: Ty<'tcx>,
    mutable: bool,
) -> Result<Shape, Refusal<'tcx>> {
    if let Some(object) = c.object(element).and_then(|object| listed::element(element, object)) {
        return Ok(Shape::Slice { mutable, element: Box::new(object?), is_vec: false });
    }
    match c.element(element) {
        Ok(element) => Ok(Shape::Slice { mutable, element: Box::new(element), is_vec: false }),
        Err(why) => {
            let data = c.data_type(element).ok().filter(|data| !data.moves());
            let of = Box::new(data.ok_or(why)?);
            let list = Shape::Nested(Nested {
                data: Data::List { of, flat: false },
                source: format!("rt::vec::Vec<{}>", c.source(element)),
                passed: Passed::AsSlice,
                is_deep: false,
            });
            Ok(if mutable { Shape::Ref { mutable, to: Box::new(list) } } else { list })
        }
    }
}

/// The result `&of`, where `of` is a `Vec` of numbers or a `Cow` of a slice: the slice.
pub fn lent_result<'tcx>(c: &Collector<'_, 'tcx>, of: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let ty::Adt(_, args) = of.kind() else { unreachable!("a `Vec` or a `Cow` is one") };
    let of = args.types().next().expect("the elements, or a slice of them");
    let of = if let ty::Slice(element) = *of.kind() { element } else { of };
    Ok(Shape::Slice { mutable: false, element: Box::new(c.element(of)?), is_vec: false })
}
