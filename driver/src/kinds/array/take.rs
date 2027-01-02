//! Arrays. A short one of data crosses as its words, a long one of numbers as a stream. One of anything else crosses
//! element by element: as arguments of their own, or as the parts of a tuple.

use crate::encode::words;
use crate::kinds::data::{Added, Data, NotData};
use crate::kinds::tuple::take::TUPLES;
use crate::reasons;
use crate::subset::{Collector, PlainKind, Refusal, Shape, UNSUPPORTED, is_loose, plain_parts};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty, TypingEnv};

/// An array of more words than this crosses as a stream.
const ARRAY_WORDS: u64 = 32;

impl<'tcx> Collector<'_, 'tcx> {
    /// How many an array has whose elements cross one by one: as arguments of their own, or as the parts of a tuple.
    pub fn several(&self, ty: Ty<'tcx>) -> Option<usize> {
        let ty::Array(_, len) = *ty.kind() else { return None };
        let len = self.array_len(len)? as usize;
        (len < 2 || TUPLES.contains(&len)).then_some(len)
    }

    /// The length of an array, which can be the value of a constant.
    pub fn array_len(&self, len: ty::Const<'tcx>) -> Option<u64> {
        let env = TypingEnv::fully_monomorphized();
        self.tcx.try_normalize_erasing_regions(env, len).unwrap_or(len).try_to_target_usize(self.tcx)
    }
}

/// A short one of plain data.
pub fn data<'tcx>(
    c: &Collector<'_, 'tcx>,
    of: Ty<'tcx>,
    len: ty::Const<'tcx>,
    unexposed: &mut Vec<DefId>,
) -> Option<Shape> {
    let len = c.array_len(len).filter(|len| (1..=ARRAY_WORDS).contains(len))?;
    let of = c.data(of, unexposed)?;
    // A value of Blood has no stream to cross in.
    let most = if of.holds_element() { ARRAY_WORDS * 4 } else { ARRAY_WORDS };
    (words(&of) as u64 * len <= most).then(|| plain_parts(PlainKind::Array, vec![of; len as usize]))
}

/// One inside of data of any size.
pub fn look<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    len: ty::Const<'tcx>,
    added: &mut Added<'tcx>,
) -> Result<Data, NotData<'tcx>> {
    let Some(len) = c.array_len(len) else { return Err(NotData::of(ty, UNSUPPORTED)) };
    let of = c.look(of, added)?;
    if len == 0 {
        return Err(NotData::of(ty, "is empty, and Blood has no such array"));
    }
    if len > 32 && !matches!(of, Data::Scalar(name) if !is_loose(name)) {
        return Err(NotData::of(ty, reasons::advised("is a long array of things that are no numbers: use a `Vec`")));
    }
    Ok(Data::Array(Box::new(of), len))
}

/// One of anything that crosses, for which [`Collector::several`] says how many.
pub fn shape<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, of: Ty<'tcx>) -> Result<Shape, Refusal<'tcx>> {
    let len = c.several(ty).expect("it is");
    let shape = c.shape(of).map_err(|why| why.in_whole(ty))?;
    Ok(plain_parts(PlainKind::Several, vec![shape; len]))
}

/// One with `len` elements that are no data.
pub fn result<'tcx>(
    c: &Collector<'_, 'tcx>,
    ty: Ty<'tcx>,
    of: Ty<'tcx>,
    len: usize,
) -> Result<Shape, Refusal<'tcx>> {
    let shape = c.result(of)?;
    let some = shape.optional().unwrap_or(&shape);
    let of_objects = shape.lent_mut().is_some() && len > 1;
    if of_objects || matches!(some, Shape::Nested(_)) {
        return Err(Refusal::of(ty, format!("holds a `{of}`, which can be no part of an array for Blood")));
    }
    Ok(plain_parts(PlainKind::Several, vec![shape; len]))
}

/// A signature with an argument for each element of an array that cannot cross as a whole.
pub struct OneByOne<'tcx> {
    pub signature: ty::FnSig<'tcx>,
    pub names: Vec<String>,
    /// Where the arguments for an array begin, and how many it has.
    pub arrays: Vec<(usize, usize)>,
}

pub fn one_by_one<'tcx>(
    c: &Collector<'_, 'tcx>,
    signature: ty::FnSig<'tcx>,
    names: Vec<String>,
) -> OneByOne<'tcx> {
    let (mut types, mut all, mut arrays) = (Vec::new(), Vec::new(), Vec::new());
    for (ty, name) in signature.inputs().iter().zip(names) {
        if let ty::Array(of, _) = *ty.kind()
            && let Some(len) = c.several(*ty)
            && c.parameter(*ty).is_err()
            && c.parameter(of).is_ok()
        {
            arrays.push((types.len(), len));
            types.extend((0..len).map(|_| of));
            let named = |i| if len == 1 { name.clone() } else { format!("{name}_{i}") };
            all.extend((0..len).map(named));
        } else {
            types.push(*ty);
            all.push(name);
        }
    }
    types.push(signature.output());
    let signature = ty::FnSig { inputs_and_output: c.tcx.mk_type_list(&types), ..signature };
    OneByOne { signature, names: all, arrays }
}
