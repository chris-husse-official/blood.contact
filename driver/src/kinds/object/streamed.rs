//! An object as a part of data of any size, in a `Vec` for example: its bytes, in as many words as they fill. That is all that
//! it takes to move a value in Rust. Whoever has written the bytes has the object no more, and whoever reads them has it,
//! unless the type is `Copy`.

use crate::erased;
use crate::kinds::data::make::implement_for;
use crate::kinds::data::{Added, Data, Foreign, NotData};
use crate::kinds::exact::make as exact;
use crate::marks::ExposedType;
use crate::subset::{Collector, object_path};
use rustc_middle::ty::{self, Ty};
use rustc_span::sym;

/// Why no field has one. A struct with public fields that holds one is an object, and the fields are asked for one by one.
const IN_A_FIELD: &str = "has a private field, so Blood cannot see into it";

const IS_SHARED: &str = "is shared by all who hold it, and Blood would get a copy";

impl<'tcx> Collector<'_, 'tcx> {
    /// The type as data, if it is an object. It has to borrow nothing, as data owns all its parts.
    pub fn look_object(&self, ty: Ty<'tcx>, added: &mut Added<'tcx>) -> Option<Data> {
        // These have an implementation for whatever is in them, so a list with a name crosses here as any other list.
        if self.is_made_of_parts(ty) {
            return None;
        }
        let object = self.object(ty)?;
        if object.lifetimes > 0 {
            return None;
        }
        let moves = object.drop_symbol.is_some();
        let words = object.size.div_ceil(8).max(1);
        // One for the type, whatever parameters of a function stand for its own.
        let (exposed, _) = self.exposed_with(ty)?;
        let (key, forms) = (self.erased(exposed.ty(self.tcx)), self.forms(exposed)?);
        self.add_foreign(key, Foreign::Object { source: object.path, forms, words, moves }, added);
        Some(Data::Object { name: object.name, of: object.of, size: object.size, moves })
    }

    /// The forms of the type, or `None` if the same type could have two names here: two `impl`s for it would be one too many.
    fn forms(&self, t: &ExposedType) -> Option<Vec<Form>> {
        let (tcx, ty) = (self.tcx, self.erased(t.ty(self.tcx)));
        let path = &self.paths[&t.named()];
        if t.elements.is_empty() {
            return Some(vec![Form { declared: String::new(), source: object_path(path, 0, &[]) }]);
        }
        let is_same = |other: &ExposedType| other.ty(tcx).ty_adt_def().is_some() && other.ty(tcx).ty_adt_def() == ty.ty_adt_def();
        if !self.exact.is_empty() && self.types.iter().filter(|other| is_same(other)).count() > 1 {
            return None;
        }
        let is_bits = |p: usize| {
            let parts = ty.walk().filter_map(|part| part.as_type());
            parts.into_iter().any(|ty| erased::parameter(tcx, ty) == Some(p) && erased::is_bits(tcx, ty))
        };
        let own: Vec<usize> = (0..t.elements.len()).collect();
        // Any value of Blood, and each number that stands for itself.
        let choices = vec![[&[erased::WORDS], &self.exact[..]].concat(); own.len()];
        let form = |sizes: Vec<usize>| {
            let (mut declared, mut source) = (Vec::new(), object_path(path, 0, &own));
            for (p, size) in sizes.into_iter().enumerate() {
                let by = exact::name(size).map(str::to_string).unwrap_or_else(|| {
                    declared.push(format!("const N{p}: usize, const P{p}: usize"));
                    erased::path_of_number(p, is_bits(p))
                });
                source = source.replace(&erased::path(p), &by);
            }
            let declared = if declared.is_empty() { String::new() } else { format!("<{}>", declared.join(", ")) };
            Form { declared, source }
        };
        Some(erased::choices(&choices).into_iter().map(form).collect())
    }

    /// Whether the type is one of std's that [`crate::kinds::data`] takes apart. What has no size has none to be taken apart.
    fn is_made_of_parts(&self, ty: Ty<'tcx>) -> bool {
        let ty::Adt(adt, args) = *ty.kind() else { return matches!(ty.kind(), ty::Tuple(_) | ty::Array(..)) };
        let of_std = [sym::VecDeque, sym::HashMap, sym::BTreeMap, sym::HashSet, sym::BTreeSet];
        let is_sized_box = adt.is_box() && args.type_at(0).is_sized(self.tcx, ty::TypingEnv::fully_monomorphized());
        is_sized_box || self.is_vec(adt) || self.is_option(adt) || self.is_result(adt) || self.is_range(ty, adt) || of_std.iter().any(|name| self.tcx.is_diagnostic_item(*name, adt.did()))
    }

    /// Refuses one in the field `data`, whose type is `ty`, and a part that is shared.
    pub fn check_field(&self, ty: Ty<'tcx>, data: Data) -> Result<Data, NotData<'tcx>> {
        // Whoever has the value shares this part. As an object the type keeps that, and gives a copy of the part if it is asked.
        if let Some(shared) = ty.walk().filter_map(|part| part.as_type()).find(|ty| self.is_shared(*ty)) {
            return Err(NotData::of(shared, IS_SHARED));
        }
        if !data.has_object() {
            return Ok(data);
        }
        let held = ty.walk().filter_map(|part| part.as_type());
        let held = held.into_iter().find(|ty| self.object(*ty).is_some()).unwrap_or(ty);
        Err(NotData::of(held, IN_A_FIELD))
    }
}

/// An object as the `impl` has it: a type parameter stands for values of Blood of any size, or for a number.
#[derive(Clone)]
pub struct Form {
    /// The parameters of the `impl`.
    declared: String,
    source: String,
}

/// What it is in a stream. The bytes are a value because only this has written them: in Blood they are private. It has
/// as many `words` whatever its type parameters are, as Blood has one size for all.
pub fn implementation(forms: &[Form], words: u64, moves: bool) -> String {
    let get = format!("unsafe {{ from.object({words}) }}");
    let give = format!(
        "
            const MOVES: bool = true;
            fn give(self, to: &mut Parcel) {{ to.object(&rt::mem::ManuallyDrop::new(self), {words}) }}"
    );
    let one = |Form { declared, source }: &Form| match moves {
        false => implement_for(declared, source, &format!("to.object(self, {words})"), &get, ""),
        // What has one gives it, and is never only looked at: the driver refuses a `&` of it.
        true => implement_for(declared, source, "let _ = to; rt::unreachable!()", &get, &give),
    };
    forms.iter().map(one).collect()
}

/// What the two methods do, as methods of `Parcel` and of `Reader`. A value without a size has a word in Blood, too.
pub const STREAM: &str = r#"
        impl Parcel {
            /// The value as it is, and as many words more as it is short of `count`.
            fn object<T>(&mut self, value: &T, count: usize) {
                rt::assert!(rt::mem::size_of::<T>() <= 8 * count);
                self.words.reserve(count);
                let end = self.words.len();
                // The words have no values yet, and need none.
                unsafe {
                    let to = self.words.as_mut_ptr().add(end).cast::<u8>();
                    rt::ptr::copy_nonoverlapping(rt::ptr::from_ref(value).cast::<u8>(), to, rt::mem::size_of::<T>());
                    self.words.set_len(end + count);
                }
            }
        }

        impl Reader<'_> {
            /// # Safety
            /// The next words have to be what [`Parcel::object`] has written for this type, and nobody may read them again
            /// unless it is `Copy`.
            unsafe fn object<T>(&mut self, count: usize) -> T {
                let words = self.words.as_slice();
                rt::assert!(rt::mem::size_of::<T>() <= 8 * count);
                if count > words.len() {
                    too_long()
                }
                self.words = words[count..].iter();
                unsafe { words.as_ptr().cast::<T>().read_unaligned() }
            }
        }
"#;
