//! Structs and enums of public data with a type parameter, whose values are Blood's: each is a generic type there, too.

/// Two values of one type.
#[derive(Clone, Debug, PartialEq)]
pub struct Both<T> {
    pub first: T,
    pub second: T,
}

#[cfg_attr(blood, blood::expose)]
pub type GenericBoth<T> = Both<T>;

/// A value, and plain data beside it.
pub struct Named<K, V>(pub K, pub V, pub u32);

#[cfg_attr(blood, blood::expose)]
pub type GenericNamed<V, K> = Named<K, V>;

/// What to do with a value.
#[derive(Debug, PartialEq)]
pub enum Act<T> {
    Keep(T),
    Change { to: T, times: u32 },
    Drop,
}

#[cfg_attr(blood, blood::expose)]
pub type GenericAct<T> = Act<T>;

/// A value that did not get where it should.
#[derive(Debug)]
pub enum Back<T> {
    Full(T),
    Closed(T),
}

#[cfg_attr(blood, blood::expose)]
pub type GenericBack<T> = Back<T>;

/// With lists, and another generic one inside.
pub struct Rest<T> {
    pub all: Vec<T>,
    pub both: Option<Both<T>>,
    pub text: String,
}

#[cfg_attr(blood, blood::expose)]
pub type GenericRest<T> = Rest<T>;

#[cfg_attr(blood, blood::visible)]
pub fn both_of<T>(first: T, second: T) -> GenericBoth<T> {
    Both { first, second }
}

#[cfg_attr(blood, blood::visible)]
pub fn both_turned<T>(both: GenericBoth<T>) -> GenericBoth<T> {
    Both { first: both.second, second: both.first }
}

#[cfg_attr(blood, blood::visible)]
pub fn are_same<T: PartialEq>(both: GenericBoth<T>) -> bool {
    both.first == both.second
}

#[cfg_attr(blood, blood::visible)]
pub fn named<K, V>(key: K, value: V) -> GenericNamed<V, K> {
    Named(key, value, 7)
}

#[cfg_attr(blood, blood::visible)]
pub fn unnamed<K, V>(named: GenericNamed<V, K>) -> (V, K) {
    (named.1, named.0)
}

/// `Keep`, `Change` and `Drop` in turn.
#[cfg_attr(blood, blood::visible)]
pub fn act_of<T>(kind: u32, value: T) -> GenericAct<T> {
    match kind {
        0 => Act::Keep(value),
        1 => Act::Change { to: value, times: 3 },
        _ => Act::Drop,
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn value_of_act<T>(act: GenericAct<T>) -> Option<T> {
    match act {
        Act::Keep(value) => Some(value),
        Act::Change { to, times } if times > 1 => Some(to),
        Act::Change { .. } | Act::Drop => None,
    }
}

/// Says when it ends.
#[cfg_attr(blood, blood::visible)]
pub struct LoudPart(u32);

impl LoudPart {
    pub fn new(number: u32) -> Self {
        LoudPart(number)
    }
}

impl Drop for LoudPart {
    fn drop(&mut self) {
        eprintln!("ended {}", self.0);
    }
}

/// Panics, and the value ends with that.
#[cfg_attr(blood, blood::visible)]
pub fn panic_with_act<T>(_act: GenericAct<T>) {
    panic!("nobody acts")
}

/// The closure says what to do with each.
#[cfg_attr(blood, blood::visible)]
pub fn act_on<T>(all: Vec<T>, act: impl Fn(u32) -> GenericAct<T>) -> Vec<T> {
    let mut out = Vec::new();
    for (i, value) in all.into_iter().enumerate() {
        match act(i as u32) {
            Act::Keep(more) => out.extend([value, more]),
            Act::Change { to, .. } => out.push(to),
            Act::Drop => {}
        }
    }
    out
}

/// The closure gets what a value came back with.
#[cfg_attr(blood, blood::visible)]
pub fn with_back<T>(value: T, got: impl FnOnce(GenericBack<T>)) {
    got(Back::Closed(value))
}

#[cfg_attr(blood, blood::visible)]
pub fn send_value<T>(room: u32, value: T) -> Result<u32, GenericBack<T>> {
    match room {
        0 => Err(Back::Full(value)),
        1 => Err(Back::Closed(value)),
        _ => Ok(room - 1),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn all_acts<T>(values: Vec<T>) -> Vec<GenericAct<T>> {
    let mut acts: Vec<_> = values.into_iter().map(Act::Keep).collect();
    acts.push(Act::Drop);
    acts
}

#[cfg_attr(blood, blood::visible)]
pub fn count_acts<T>(acts: Vec<GenericAct<T>>) -> (u32, Option<GenericAct<T>>) {
    let count = acts.len() as u32;
    (count, acts.into_iter().next())
}

#[cfg_attr(blood, blood::visible)]
pub fn generic_rest<T>(first: T, second: T, all: Vec<T>) -> GenericRest<T> {
    Rest { text: format!("{} more", all.len()), all, both: Some(Both { first, second }) }
}

#[cfg_attr(blood, blood::visible)]
pub fn rest_turned<T>(rest: GenericRest<T>) -> GenericRest<T> {
    let Rest { mut all, both, text } = rest;
    all.reverse();
    Rest { all, both: both.map(both_turned), text: text + "!" }
}

impl<T> Both<T> {
    /// A method of data takes it by value.
    pub fn into_second(self) -> T {
        self.second
    }
}
