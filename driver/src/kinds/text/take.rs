//! Which types are texts, and where they may stand: `&str`, `String` and a list `&[&str]` as a parameter, all but the last
//! as a result.

use crate::kinds::data::{Data, Lent, Nested, NotData, Passed};
use crate::subset::{Collector, Shape, UNSUPPORTED, scalar};
use rustc_hir::LangItem;
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Ty};

impl<'tcx> Collector<'_, 'tcx> {
    pub fn is_string(&self, adt: AdtDef<'tcx>) -> bool {
        self.tcx.is_lang_item(adt.did(), LangItem::String)
    }
}

/// A `Cow` of a text, or of a list of numbers.
pub fn cow(args: GenericArgsRef<'_>) -> Option<Shape> {
    let owned = match *args.type_at(1).kind() {
        ty::Str => Shape::String,
        ty::Slice(of) => Shape::Vec(scalar(of)?),
        _ => return None,
    };
    Some(Shape::Cow(Box::new(owned)))
}

/// A `Cow` inside of data of any size.
pub fn look_cow<'tcx>(ty: Ty<'tcx>, args: GenericArgsRef<'tcx>) -> Result<Data, NotData<'tcx>> {
    if args.type_at(1).is_str() { Ok(Data::String) } else { Err(NotData::of(ty, UNSUPPORTED)) }
}

/// `&str`, and `&mut str`, which is a `&mut` of one: as a parameter Rust changes a copy, and Blood gets that back.
pub fn shape(mutable: bool) -> Shape {
    if mutable { Shape::Ref { mutable, to: Box::new(Shape::Str) } } else { Shape::Str }
}

/// Whether it is a `&mut str`, and no `&mut &str`.
pub fn is_changed_text(ty: Ty<'_>) -> bool {
    matches!(*ty.kind(), ty::Ref(_, to, ty::Mutability::Mut) if to.is_str())
}

/// Whether it is `&[&str]`. Blood's texts are owned, so the wrapper borrows from each.
pub fn is_list_of_texts(ty: Ty<'_>) -> bool {
    let lent = |ty: Ty<'_>| matches!(ty.kind(), ty::Ref(_, _, mutability) if mutability.is_not());
    let list = ty.peel_refs();
    lent(ty)
        && matches!(ty.kind(), ty::Ref(_, to, _) if *to == list)
        && matches!(list.kind(), ty::Slice(of) if lent(*of)
        && matches!(of.kind(), ty::Ref(_, to, _) if to.is_str()))
}

/// The parameter for which [`is_list_of_texts`] holds.
pub fn list_of_texts() -> Shape {
    Shape::Nested(Nested {
        data: Data::List { of: Box::new(Data::String), flat: false },
        source: "rt::vec::Vec<rt::string::String>".into(),
        passed: Passed::AsLent(Lent::List),
        is_deep: false,
    })
}
