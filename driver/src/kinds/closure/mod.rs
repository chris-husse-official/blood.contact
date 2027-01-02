//! What closures for a call and closures that Rust keeps have in common: the signature, and how a value is handed over. A
//! parameter that takes a closure of Blood's is a C function and what it gets as its last argument:
//!
//! ```text
//! <name>: extern "C" fn(<arguments>, [answer: u64], context) -> Reply, <name>_context: *mut c_void
//! ```
//!
//! The wrapper makes a Rust closure from the two: see [`closure_lent`](super::closure_lent) for one that Rust has for the time
//! of the call, and [`closure_kept`](super::closure_kept) for one that it may keep, which has more parameters.
//!
//! A value of a type parameter needs no helper, which would have to have the parameter as well: Blood writes its words to
//! `room: u64`, an argument behind `answer`. The other part of such a `Result` is at `answer` by itself then, and the
//! status is that of the part. A `&mut T` is the address of the value, which Blood takes out and puts back.
//!
//! What Rust passes to the closure crosses as a result does (see [`crate::encode`]), except that every word is an
//! argument of its own. An opaque value stays where it is, and its address follows the words: Blood moves it out with a
//! helper `0take`. A `&mut` of plain data or of an object that Rust may copy is a copy, and the address of the original follows, for a helper `0put`.
//!
//! What the closure gives comes back in the `Reply`, which has a `status` other than 0 if the closure has ended by itself:
//!
//! | Status | Meaning |
//! |---|---|
//! | 0 | the closure has no answer, because Blood is unwinding |
//! | 1 | done; `word` is the value if that has one word, for a `Result` that of its `Ok` |
//! | 2 | the `Err` of a `Result`; `word` is the value |
//! | 1, 2 | the same with the words of the value at `room`, if it has one of a type parameter in it |
//! | 3 | a helper `0put` has written the value to `answer` |
//! | 1 + n | variant `n` of an `Option` or an enum that has two words, with the second one in `word` |
//!
//! A helper is a wrapper like those for functions, and the view describes it like one:
//!
//! ```text
//! __blood_<crate>__0put<n>(to: u64, <value>) -> Reply
//! __blood_<crate>__0take<n>(slot: *mut T, from: u64, [lender: *const u8, u64]) -> Reply
//! ```

pub mod bounds;
pub mod by_trait;
pub mod changed;
mod called;
pub mod helpers;
pub mod in_type;
pub mod lent;
pub mod make;
mod runtime;
pub mod take;
pub mod view;
pub mod waits;

use self::lent::Lends;
use super::closure_kept::{Copies, Kept};
use self::waits::Waits;
use crate::subset::Shape;

/// How often, and by whom at once, a closure may be called.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Fn,
    FnMut,
    FnOnce,
}

/// A parameter that takes a closure.
#[derive(Clone)]
pub struct Closure {
    pub kind: Kind,
    /// `None`: it is lent for the length of the call.
    pub kept: Option<Kept>,
    /// How Rust can have several of it, by the bounds of the parameter. All call the same closure of Blood's.
    pub copies: Copies,
    /// What stands before and after the closure in the call, such as `&` or `rt::boxed::Box::new(` and `)`.
    pub passed: (&'static str, &'static str),
    pub parameters: Vec<Given>,
    /// Its types, where the parameter of the function does not say them to the compiler: see [`by_trait`] and [`in_type`].
    pub annotated: Option<Annotated>,
    /// The number of the first parameter with the same type parameter, if there are several: one closure makes all of them, so
    /// they have one type.
    pub same: Option<usize>,
    /// Whether it is a future that Rust gets.
    pub waits: Option<Waits>,
    /// Whether Rust takes an `Option` of it, and a word says if there is one.
    pub is_optional: bool,
    /// What it gives, or `T` of a `Result<T, E>`.
    pub result: Answer,
    pub error: Option<Answer>,
}

/// The types of a Rust closure as the wrappers write them.
#[derive(Clone)]
pub struct Annotated {
    pub parameters: Vec<String>,
    pub result: String,
    /// The `dyn` that the box around it is for.
    pub held: Option<String>,
    /// For a function pointer: whether it is one for C.
    pub is_c: bool,
}

/// What Rust passes to a closure.
#[derive(Clone)]
pub struct Given {
    pub shape: Shape,
    /// For a `&mut` of plain data or of a text: the type, and the helper that changes the original.
    pub changed: Option<Helped>,
    /// For each opaque value in it: the helper that moves it to Blood.
    pub taken: Vec<String>,
    /// For what goes into something that has a name first, as a closure of Rust's into a box: what stands before and after it.
    pub put_into: Option<(String, String)>,
}

/// What a closure gives.
#[derive(Clone)]
pub struct Answer {
    pub shape: Shape,
    /// If it does not fit into the `Reply`: the type of the whole answer, and the helper that writes it.
    pub put: Option<Helped>,
    /// Whether its words go to `room`: it has a value of a type parameter in it.
    pub in_room: bool,
    /// What it borrows, if it is a borrow: see [`lent`].
    pub lends: Option<Lends>,
}

#[derive(Clone)]
pub struct Helped {
    /// The type as the wrappers write it.
    pub source: String,
    /// What the helper makes of the variable `value`, which Blood gives.
    pub value: &'static str,
    /// What crosses to the helper, if it isn't what the closure gets or gives.
    pub shape: Option<Shape>,
    /// Empty until [`helpers::helpers`] has named it.
    pub symbol: String,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Fn => "fn",
            Kind::FnMut => "fn_mut",
            Kind::FnOnce => "fn_once",
        }
    }
}

impl Closure {
    pub fn answers(&self) -> impl Iterator<Item = &Answer> {
        [&self.result].into_iter().chain(&self.error)
    }

    /// The symbols of its helpers, once they have been named.
    pub fn helpers(&self) -> impl Iterator<Item = &str> {
        let of_given = self.parameters.iter().flat_map(|p| p.taken.iter().chain(p.changed.as_ref().map(|c| &c.symbol)));
        let of_answers = self.answers().filter_map(|answer| answer.put.as_ref()).map(|put| &put.symbol);
        of_given.chain(of_answers).map(String::as_str)
    }

    /// Whether each part of the `Result` comes by itself.
    pub fn is_parted(&self) -> bool {
        self.error.is_some() && self.answers().any(|answer| answer.in_room)
    }

    /// Whether Blood has a value of Rust's out while the closure runs.
    pub fn empties(&self) -> bool {
        let is_one =
            |given: &Given| matches!(&given.shape, Shape::Ref { mutable: true, to } if to.holds_element());
        self.parameters.iter().any(is_one)
    }

    /// Everything that crosses for a call of it.
    pub fn shapes(&mut self) -> impl Iterator<Item = &mut Shape> {
        let answers = [&mut self.result].into_iter().chain(&mut self.error).map(|answer| &mut answer.shape);
        self.parameters.iter_mut().map(|p| &mut p.shape).chain(answers)
    }
}
