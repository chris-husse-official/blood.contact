//! Parameters with borrowed texts or lists inside of something: `&[(&str, u8)]`, `Vec<&str>`, `HashMap<&str, &str>`. Blood gives data
//! with texts and lists of its own, and the wrapper borrows from each part of that, for the length of the call.

use super::{Data, Lent, Nested, Passed};
use crate::kinds::scalar::take::scalar;
use crate::kinds::tuple::take::TUPLES;
use crate::subset::{Collector, Shape};
use crate::wrappers::Argument;
use rustc_middle::ty::{self, Ty};
use rustc_span::sym;

impl Lent {
    /// The value with the borrows that is made of `a`, and as what the function gets that.
    pub fn of(self, a: &str) -> (String, impl Fn(&str) -> String) {
        let made = match self {
            Lent::Itself | Lent::Behind => format!("stream::Lend::lend(&{a})"),
            Lent::List => format!("stream::lent_list(&{a})"),
            Lent::ListIfSome => format!("stream::lent_list_if_some(&{a})"),
        };
        let passed = move |made: &str| match self {
            Lent::Itself => made.to_string(),
            Lent::Behind => format!("&{made}"),
            Lent::List => format!("&{made}[..]"),
            Lent::ListIfSome => format!("{made}.as_deref()"),
        };
        (made, passed)
    }
}

/// What has the borrows gets a variable of its own, so that the result may borrow from it until it is a copy. Gives the statement
/// for that, which an operation has inside of its future, with what it borrows from.
pub fn kept(a: &str, shape: &Shape, argument: Argument) -> (String, Argument) {
    let Shape::Nested(Nested { passed: Passed::AsLent(lent), .. }) = shape else { return (String::new(), argument) };
    let (made, passed) = lent.of(a);
    (format!("let {a}_lent = {made}; "), Argument { passed: passed(&format!("{a}_lent")), ..argument })
}

/// What stands for a type: what Blood gives, and that as Rust source.
struct Owned {
    data: Data,
    source: String,
    /// Whether something in the type borrows.
    lends: bool,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// Such a parameter. A tuple and an array are not among them: their parts cross one by one, and can lend for longer.
    pub fn lent_parameter_of_parts(&self, ty: Ty<'tcx>) -> Option<Shape> {
        let list = |ty: Ty<'tcx>| match *ty.kind() {
            ty::Ref(_, to, ty::Mutability::Not) => match *to.kind() {
                ty::Slice(of) => Some(of),
                _ => None,
            },
            _ => None,
        };
        let (owned, lent) = if let Some(of) = list(ty) {
            (self.owned(of).map(listed)?, Lent::List)
        } else if let Some(some) = self.optional_part(ty)
            && let Some(of) = list(some)
        {
            let of = listed(self.owned(of)?);
            let source = format!("rt::option::Option<{}>", of.source);
            (Owned { data: Data::Option(Box::new(of.data)), source, lends: of.lends }, Lent::ListIfSome)
        } else {
            match *ty.kind() {
                ty::Ref(_, to, ty::Mutability::Not) if matches!(to.kind(), ty::Adt(..)) => (self.owned(to)?, Lent::Behind),
                ty::Adt(..) => (self.owned(ty)?, Lent::Itself),
                _ => return None,
            }
        };
        let Owned { data, source, lends } = owned;
        lends.then(|| Shape::Nested(Nested { data, source, passed: Passed::AsLent(lent), is_deep: false }))
    }

    fn optional_part(&self, ty: Ty<'tcx>) -> Option<Ty<'tcx>> {
        let ty::Adt(adt, args) = *ty.kind() else { return None };
        self.tcx.is_diagnostic_item(sym::Option, adt.did()).then(|| args.type_at(0))
    }

    fn owned(&self, ty: Ty<'tcx>) -> Option<Owned> {
        if let Some(name) = scalar(ty) {
            return Some(Owned { data: Data::Scalar(name), source: self.source(ty), lends: false });
        }
        let text = |lends| Owned { data: Data::String, source: "rt::string::String".into(), lends };
        match *ty.kind() {
            ty::Char => Some(Owned { data: Data::Scalar("char"), source: "char".into(), lends: false }),
            ty::Ref(_, to, ty::Mutability::Not) => match *to.kind() {
                ty::Str => Some(text(true)),
                ty::Slice(of) => {
                    scalar(of)?;
                    let data = Data::List { flat: self.is_flat(of, &self.owned(of)?.data), of: Box::new(self.owned(of)?.data) };
                    Some(Owned { data, source: format!("rt::vec::Vec<{}>", self.source(of)), lends: true })
                }
                _ => None,
            },
            ty::Tuple(parts) if TUPLES.contains(&parts.len()) => {
                let parts = parts.iter().map(|part| self.owned(part)).collect::<Option<Vec<_>>>()?;
                Some(tuple(parts))
            }
            // A type that the crate has named is an object, or crosses in its own way.
            ty::Adt(..) if self.exposed_as(ty).is_some() => None,
            ty::Adt(adt, _) if self.is_string(adt) => Some(text(false)),
            ty::Adt(adt, args) => {
                let is = |name| self.tcx.is_diagnostic_item(name, adt.did());
                let of = |i| self.owned(args.type_at(i));
                let (key, hasher) = match () {
                    _ if is(sym::Option) => {
                        let Owned { data, source, lends } = of(0)?;
                        let source = format!("rt::option::Option<{source}>");
                        return Some(Owned { data: Data::Option(Box::new(data)), source, lends });
                    }
                    _ if self.is_vec(adt) => {
                        let item = of(0)?;
                        let flat = self.is_flat(args.type_at(0), &item.data);
                        let mut list = listed(item);
                        list.data = match list.data {
                            Data::List { of, .. } => Data::List { of, flat },
                            other => other,
                        };
                        return self.has_global_allocator(args.type_at(1)).then_some(list);
                    }
                    _ if is(sym::HashMap) => (of(0)?, Some(args.type_at(2))),
                    _ if is(sym::HashSet) => (of(0)?, Some(args.type_at(1))),
                    _ if is(sym::BTreeMap) && self.has_global_allocator(args.type_at(2)) => (of(0)?, None),
                    _ if is(sym::BTreeSet) && self.has_global_allocator(args.type_at(1)) => (of(0)?, None),
                    _ => return None,
                };
                if hasher.is_some_and(|hasher| !self.has_default(hasher)) {
                    return None;
                }
                let sorted = hasher.is_none();
                // In the stream a map is the list of its pairs. The wrapper makes the map when it has borrowed from each.
                if is(sym::HashSet) || is(sym::BTreeSet) {
                    let Owned { data, source, lends } = key;
                    let source = format!("rt::vec::Vec<{source}>");
                    return Some(Owned { data: Data::Set { of: Box::new(data), sorted }, source, lends });
                }
                let value = of(1)?;
                let source = format!("rt::vec::Vec<({}, {})>", key.source, value.source);
                let lends = key.lends || value.lends;
                let (key, value) = (Box::new(key.data), Box::new(value.data));
                Some(Owned { data: Data::Map { key, value, sorted }, source, lends })
            }
            _ => None,
        }
    }
}

fn listed(Owned { data, source, lends }: Owned) -> Owned {
    Owned { data: Data::List { of: Box::new(data), flat: false }, source: format!("rt::vec::Vec<{source}>"), lends }
}

fn tuple(parts: Vec<Owned>) -> Owned {
    let source = parts.iter().map(|part| format!("{}, ", part.source)).collect::<String>();
    let lends = parts.iter().any(|part| part.lends);
    Owned { data: Data::Tuple(parts.into_iter().map(|part| part.data).collect()), source: format!("({source})"), lends }
}

/// What is pasted into the crate: a value with borrows in it, of one that owns all.
pub const STREAM: &str = r#"
        pub trait Lend<'a, To> {
            fn lend(&'a self) -> To;
        }

        pub fn lent_list<'a, T: Lend<'a, To>, To>(all: &'a [T]) -> Vec<To> {
            all.iter().map(T::lend).collect()
        }

        pub fn lent_list_if_some<'a, T: Lend<'a, To>, To>(all: &'a Option<Vec<T>>) -> Option<Vec<To>> {
            all.as_ref().map(|all| lent_list(all))
        }

        macro_rules! lend_copies {
            ($($of:ident)*) => {$(
                impl<'a> Lend<'a, $of> for $of {
                    fn lend(&'a self) -> $of {
                        *self
                    }
                }
            )*};
        }
        lend_copies! { bool char u8 u16 u32 u64 usize i8 i16 i32 i64 isize f32 f64 }

        impl<'a> Lend<'a, String> for String {
            fn lend(&'a self) -> String {
                self.clone()
            }
        }

        impl<'a> Lend<'a, &'a str> for String {
            fn lend(&'a self) -> &'a str {
                self
            }
        }

        impl<'a> Lend<'a, rt::io::IoSlice<'a>> for Vec<u8> {
            fn lend(&'a self) -> rt::io::IoSlice<'a> {
                rt::io::IoSlice::new(self)
            }
        }

        impl<'a, T> Lend<'a, &'a [T]> for Vec<T> {
            fn lend(&'a self) -> &'a [T] {
                self
            }
        }

        impl<'a, T: Lend<'a, To>, To> Lend<'a, Option<To>> for Option<T> {
            fn lend(&'a self) -> Option<To> {
                self.as_ref().map(T::lend)
            }
        }

        impl<'a, T: Lend<'a, To>, To> Lend<'a, Vec<To>> for Vec<T> {
            fn lend(&'a self) -> Vec<To> {
                lent_list(self)
            }
        }

        impl<'a, T: Lend<'a, To>, To: Hash + Eq, S: BuildHasher + rt::default::Default> Lend<'a, HashSet<To, S>> for Vec<T> {
            fn lend(&'a self) -> HashSet<To, S> {
                self.iter().map(T::lend).collect()
            }
        }

        impl<'a, T: Lend<'a, To>, To: Ord> Lend<'a, BTreeSet<To>> for Vec<T> {
            fn lend(&'a self) -> BTreeSet<To> {
                self.iter().map(T::lend).collect()
            }
        }

        impl<'a, K: Lend<'a, A>, V: Lend<'a, B>, A: Hash + Eq, B, S: BuildHasher + rt::default::Default> Lend<'a, HashMap<A, B, S>> for Vec<(K, V)> {
            fn lend(&'a self) -> HashMap<A, B, S> {
                self.iter().map(|(key, value)| (key.lend(), value.lend())).collect()
            }
        }

        impl<'a, K: Lend<'a, A>, V: Lend<'a, B>, A: Ord, B> Lend<'a, BTreeMap<A, B>> for Vec<(K, V)> {
            fn lend(&'a self) -> BTreeMap<A, B> {
                self.iter().map(|(key, value)| (key.lend(), value.lend())).collect()
            }
        }

        macro_rules! lend_tuples {
            ($($one:ident $to:ident $i:tt),*; $($more:ident $more_to:ident $j:tt),*) => {
                impl<'a, $($one: Lend<'a, $to>, $to),*> Lend<'a, ($($to,)*)> for ($($one,)*) {
                    fn lend(&'a self) -> ($($to,)*) {
                        ($(self.$i.lend(),)*)
                    }
                }
                lend_tuples! { @next $($one $to $i),*; $($more $more_to $j),* }
            };
            (@next $($one:ident $to:ident $i:tt),*;) => {};
            (@next $($one:ident $to:ident $i:tt),*; $next:ident $next_to:ident $k:tt $(, $more:ident $more_to:ident $j:tt)*) => {
                lend_tuples! { $($one $to $i,)* $next $next_to $k; $($more $more_to $j),* }
            };
        }
        lend_tuples! { A A1 0; B B1 1, C C1 2, D D1 3, E E1 4, F F1 5, G G1 6, H H1 7, I I1 8, J J1 9, K K1 10, L L1 11 }
"#;
