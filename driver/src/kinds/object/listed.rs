//! A slice of objects. Those of Blood are each in a box, so Rust gets the bytes of all of them next to each other for the time
//! of a call, and gives them back at its end if it may have changed them. A slice that Rust lends stays where it is, and Blood
//! gets a reference to each object in it: see `object_list.blood`.

use crate::encode::put;
use crate::subset::{Collector, Object, Refusal, Shape};
use crate::wrappers::{Argument, length};
use rustc_middle::ty::{self, Ty, TypingEnv};

/// Of one that Rust lends: with the distance from one object to the next.
pub const WORDS: usize = 3;

/// The element `object` of a slice, unless Rust may copy it: see [`super::streamed`].
pub fn element<'tcx>(ty: Ty<'tcx>, object: Object) -> Option<Result<Shape, Refusal<'tcx>>> {
    object.drop_symbol.as_ref()?;
    Some(if object.lifetimes == 0 {
        Ok(Shape::Object(object))
    } else {
        Err(Refusal::of(ty, "borrows, so Blood has no slice of it: take or give them one by one"))
    })
}

/// Whether a parameter can be the slice `ty`, or an `Option` of it.
pub fn parameter<'tcx>(c: &Collector<'_, 'tcx>, ty: Ty<'tcx>, shape: &Shape) -> Result<(), Refusal<'tcx>> {
    let Shape::Slice { mutable, element, .. } = shape.optional().unwrap_or(shape) else { return Ok(()) };
    let Shape::Object(object) = &**element else { return Ok(()) };
    let of = ty.walk().filter_map(|part| part.as_type()).find_map(|ty| match *ty.kind() {
        ty::Slice(of) => Some(of),
        _ => None,
    });
    let of = of.expect("a slice");
    if !object.elements.is_empty() || !object.of.is_empty() {
        return Err(Refusal::of(of, "has type parameters, so Blood lends no slice of it: take them one by one"));
    }
    // Rust looks at a copy of the bytes. Nobody may change what they say meanwhile, and a `Cell` could.
    if !mutable && !of.is_freeze(c.tcx, TypingEnv::fully_monomorphized()) {
        let why = "can be changed behind a `&`, which would change a copy: take a `&mut` slice of it, or a `Vec`";
        return Err(Refusal::of(of, why));
    }
    Ok(())
}

pub fn encode(value: &str, at: usize) -> String {
    put(at, &format!("{value}.as_ptr() as usize as u64"))
        + &put(at + 1, &format!("{value}.len() as u64"))
        + &put(at + 2, &format!("step_of({value})"))
}

/// The same of a `&mut` slice. The address is good for all of them, as Blood goes from one to the next itself.
pub fn encode_mut(value: &str, at: usize) -> String {
    format!(
        "{{ let all = {value}; let step = step_of(&*all); {}{}{}}} ",
        put(at + 1, "all.len() as u64"),
        put(at + 2, "step"),
        put(at, "all.as_mut_ptr() as usize as u64"),
    )
}

/// The objects that Blood gets as `&mut` in a value of this shape, alone or in a slice.
pub fn lent_mut(shape: &Shape) -> Vec<&Object> {
    match shape {
        Shape::Slice { mutable: true, element, .. } => match &**element {
            Shape::Object(object) => vec![object],
            _ => Vec::new(),
        },
        Shape::Plain(plain) => plain.shapes().flat_map(lent_mut).collect(),
        _ => shape.lent_mut().into_iter().collect(),
    }
}

/// Blood passes a list of where each object is.
pub fn argument(a: &str, mutable: bool, object: &Object) -> Argument {
    let (how, mutable, passed) =
        if mutable { ("GatheredMut", "mut ", format!("&mut *{a}")) } else { ("Gathered", "", format!("&*{a}")) };
    Argument {
        prepared: format!("let {mutable}{a} = unsafe {{ {how}::<{}>::from({a}, {}) }};", object.path, length(a)),
        passed,
        ..Argument::new(a, format!("{a}: *const u64, {a}_len: u64"), String::new())
    }
}

pub const LISTS: &str = r#"
    /// Objects of Blood's next to each other, as their bytes. They stay Blood's: nothing drops them here.
    pub struct Gathered<T>(rt::vec::Vec<rt::mem::MaybeUninit<T>>);

    impl<T> Gathered<T> {
        /// # Safety
        /// `places` leads to `count` addresses of objects, which nobody changes while this is there.
        unsafe fn from(places: *const u64, count: usize) -> Self {
            let places = unsafe { slice(places, count) };
            Gathered(places.iter().map(|place| unsafe { (*place as usize as *const rt::mem::MaybeUninit<T>).read() }).collect())
        }
    }

    impl<T> rt::ops::Deref for Gathered<T> {
        type Target = [T];
        fn deref(&self) -> &[T] {
            unsafe { rt::slice::from_raw_parts(self.0.as_ptr().cast(), self.0.len()) }
        }
    }

    /// The same to be changed. Each place has an object again at the end, whatever happens.
    pub struct GatheredMut<'a, T> {
        all: Gathered<T>,
        places: &'a [u64],
    }

    impl<T> GatheredMut<'_, T> {
        /// # Safety
        /// As above, and nobody else looks at the objects.
        unsafe fn from(places: *const u64, count: usize) -> Self {
            unsafe { GatheredMut { all: Gathered::from(places, count), places: slice(places, count) } }
        }
    }

    impl<T> rt::ops::Deref for GatheredMut<'_, T> {
        type Target = [T];
        fn deref(&self) -> &[T] {
            &self.all
        }
    }

    impl<T> rt::ops::DerefMut for GatheredMut<'_, T> {
        fn deref_mut(&mut self) -> &mut [T] {
            unsafe { rt::slice::from_raw_parts_mut(self.all.0.as_mut_ptr().cast(), self.all.0.len()) }
        }
    }

    impl<T> Drop for GatheredMut<'_, T> {
        fn drop(&mut self) {
            for (one, place) in self.all.0.drain(..).zip(self.places) {
                unsafe { (*place as usize as *mut rt::mem::MaybeUninit<T>).write(one) };
            }
        }
    }

    /// How far one is from the next.
    fn step_of<T>(_: &[T]) -> u64 {
        rt::mem::size_of::<T>() as u64
    }
"#;
