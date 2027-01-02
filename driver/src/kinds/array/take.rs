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

/// As many elements as an array in a stream may have that are no numbers: Blood makes one of those only with an expression for each
/// of them, and the compiler has to read all that.
const LISTED: u64 = 8192;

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
    if of.has_object() {
        // Alone it would be a tuple: see [`Collector::several`].
        return Err(NotData::of(ty, "is an array of objects: use a `Vec`"));
    }
    if len > LISTED && !matches!(of, Data::Scalar(name) if !is_loose(name)) {
        return Err(NotData::of(ty, reasons::advised("is an array of more than 8192 things that are no numbers: use a `Vec`")));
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
    of: Ty<'tcx>,
    len: usize,
) -> Result<Shape, Refusal<'tcx>> {
    Ok(plain_parts(PlainKind::Several, vec![c.result(of)?; len]))
}

/// A signature with an argument for each element of an array, and for each part of a tuple, that cannot cross as a whole.
pub struct OneByOne<'tcx> {
    pub signature: ty::FnSig<'tcx>,
    pub names: Vec<String>,
    pub joined: Vec<Joined>,
}

/// Arguments that are one for Rust.
#[derive(Clone)]
pub struct Joined {
    /// Which one is the first, and how many there are.
    pub at: usize,
    pub len: usize,
    pub is_tuple: bool,
}

pub fn one_by_one<'tcx>(
    c: &Collector<'_, 'tcx>,
    signature: ty::FnSig<'tcx>,
    names: Vec<String>,
) -> OneByOne<'tcx> {
    let (mut types, mut all, mut joined) = (Vec::new(), Vec::new(), Vec::new());
    for (ty, name) in signature.inputs().iter().zip(names) {
        let parts = match *ty.kind() {
            ty::Array(of, _) => c.several(*ty).map(|len| vec![of; len]),
            ty::Tuple(parts) => Some(parts.to_vec()).filter(|parts| TUPLES.contains(&parts.len())),
            _ => None,
        };
        // A borrow in it is one of an argument then, so that Blood sees for how long.
        // Of an empty one there is no argument.
        let parts = parts.filter(|parts| (parts.is_empty() || c.parameter(*ty).is_err()) && parts.iter().all(|part| c.parameter(*part).is_ok()));
        let Some(parts) = parts else {
            types.push(*ty);
            all.push(name);
            continue;
        };
        let len = parts.len();
        joined.push(Joined { at: types.len(), len, is_tuple: matches!(ty.kind(), ty::Tuple(_)) });
        types.extend(parts);
        let named = |i| if len == 1 { name.clone() } else { format!("{name}_{i}") };
        all.extend((0..len).map(named));
    }
    types.push(signature.output());
    let signature = ty::FnSig { inputs_and_output: c.tcx.mk_type_list(&types), ..signature };
    OneByOne { signature, names: all, joined }
}
