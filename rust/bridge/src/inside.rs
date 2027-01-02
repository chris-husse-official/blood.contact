//! Values that are a part of data of any size, and cross alone in another way: an `Ordering`, a `Bound`, a list in a box or an `Arc`.

use std::cmp::Ordering;
use std::ops::Bound;
use std::rc::Rc;
use std::sync::Arc;

/// One field for each.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub struct InsideAll {
    pub order: Ordering,
    pub orders: Vec<Ordering>,
    pub from: Bound<String>,
    pub to: Bound<Vec<String>>,
    pub ends: Vec<(Bound<u8>, Option<Ordering>)>,
    pub word: Box<str>,
    pub words: Box<[String]>,
    pub bytes: Box<[u8]>,
}

fn inside(n: usize) -> InsideAll {
    let orders = [Ordering::Less, Ordering::Equal, Ordering::Greater];
    let bounds = [Bound::Included(1), Bound::Excluded(2), Bound::Unbounded];
    let words: Vec<String> = (0..n).map(|i| "é".repeat(i)).collect();
    InsideAll {
        order: orders[n % 3],
        orders: orders.iter().copied().cycle().take(n).collect(),
        from: [Bound::Unbounded, Bound::Included("a".into()), Bound::Excluded("bc".into())][n % 3].clone(),
        to: [Bound::Included(words.clone()), Bound::Excluded(words.clone()), Bound::Unbounded][n % 3].clone(),
        ends: (0..n).map(|i| (bounds[i % 3], [Some(orders[i % 3]), None][i % 2])).collect(),
        word: words.concat().into(),
        words: words.into(),
        bytes: (0..n).map(|i| i as u8).collect(),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_made(n: usize) -> InsideAll {
    inside(n)
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_is_made(all: &InsideAll, n: usize) -> bool {
    *all == inside(n)
}

/// An `Ordering` next to a text, in a list, in a box, and as what may fail.
#[cfg_attr(blood, blood::visible)]
pub fn inside_ordering(x: (Ordering, String), more: Vec<Ordering>, one: Box<Ordering>) -> Result<Vec<(String, Ordering)>, Vec<Ordering>> {
    let all: Vec<_> = more.iter().copied().chain([x.0, *one]).collect();
    if x.1.is_empty() { Err(all) } else { Ok(all.into_iter().map(|one| (x.1.clone(), one.reverse())).collect()) }
}

/// A `Bound` of a text and one of a list, as an argument and as a result.
#[cfg_attr(blood, blood::visible)]
pub fn inside_bound(x: Bound<String>) -> Bound<Vec<String>> {
    x.map(|text| text.split(' ').map(String::from).collect())
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_bound_back(x: &Bound<Vec<String>>, y: Option<Bound<String>>) -> (Bound<String>, bool) {
    (x.as_ref().map(|all| all.concat()), y.is_some())
}

/// Lists and texts without room for more.
#[cfg_attr(blood, blood::visible)]
pub fn inside_boxed(text: Box<str>, bytes: Box<[u8]>, words: &Box<[String]>) -> (Box<str>, Option<Box<[u8]>>, Result<Box<[String]>, Box<str>>) {
    let bytes = (!bytes.is_empty()).then(|| bytes.iter().rev().copied().collect());
    (text.to_uppercase().into(), bytes, if words.is_empty() { Err(text) } else { Ok(words.clone()) })
}

/// The same for what is shared: Blood gets a copy, and nobody shares what it gives.
#[cfg_attr(blood, blood::visible)]
pub fn inside_shared(text: Arc<str>, bytes: Rc<[u8]>, words: &Arc<[String]>) -> (Arc<str>, Option<Rc<[u8]>>, Vec<Arc<[String]>>) {
    assert_eq!((Arc::strong_count(&text), Rc::strong_count(&bytes)), (1, 1));
    (text.clone(), Some(bytes.clone()), vec![words.clone(), words.clone()])
}

/// What a closure gets and gives.
#[cfg_attr(blood, blood::visible)]
pub fn inside_closure(ask: impl Fn(Box<str>, Vec<Ordering>, Bound<String>) -> (Box<[String]>, Ordering, Bound<String>)) -> Vec<(Box<[String]>, Ordering, Bound<String>)> {
    vec![ask("a".into(), vec![Ordering::Less], Bound::Unbounded), ask("b".into(), vec![], Bound::Excluded("x".into()))]
}

#[cfg_attr(blood, blood::visible)]
pub async fn inside_later(words: Box<[String]>, order: Vec<Ordering>, end: Bound<String>) -> (Box<str>, Vec<Ordering>, Bound<Vec<String>>) {
    std::future::ready(()).await;
    (words.concat().into(), order, end.map(|end| vec![end]))
}

/// Objects move with a boxed list as with any other.
#[cfg_attr(blood, blood::visible)]
pub fn inside_objects(all: Box<[crate::held::objects::HeldItem]>) -> Box<[crate::held::objects::HeldItem]> {
    all
}

/// Arrays without elements, and long ones of what is no number.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible)]
pub struct InsideArrays {
    pub none: [String; 0],
    pub no_numbers: [u8; 0],
    pub words: [String; 33],
    pub pairs: [(u8, Option<String>); 40],
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_arrays(from: &InsideArrays, more: [Vec<u8>; 0], name: &str) -> InsideArrays {
    let mut all = from.clone();
    all.none = more.map(|_| String::new());
    all.words.rotate_left(1);
    all.words[32] = name.into();
    all.pairs.reverse();
    all
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_arrays_made() -> InsideArrays {
    InsideArrays {
        none: [],
        no_numbers: [],
        words: std::array::from_fn(|i| i.to_string()),
        pairs: std::array::from_fn(|i| (i as u8, (i % 2 == 0).then(|| i.to_string()))),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_empty(x: [String; 0], f: impl Fn([String; 0], [u16; 0]) -> [String; 0]) -> ([String; 0], Vec<[u64; 0]>, [u8; 0]) {
    (f(x, []), vec![[], []], [])
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_long_made() -> [String; 1024] {
    std::array::from_fn(|i| i.to_string())
}

#[cfg_attr(blood, blood::visible)]
pub fn inside_long(mut all: [String; 1024]) -> [String; 1024] {
    all.reverse();
    all
}
