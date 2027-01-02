//! A trait of the crate that types of Blood implement: `#[blood::visible] pub trait Key { fn rank(&self) -> u32; }` is a trait
//! in Blood as well, `impl rust.Key for Card { .. }`, and a function with `K: Key` takes each type that has it.
//!
//! The type that stands for Blood's gets an `impl` of it in the wrappers. Each of its functions asks the glue of the value, as
//! `==` does: a number for each function, and the address of a block of words.
//!
//! ```text
//! block: [status, word, arguments ..]
//! ```
//!
//! It is the same for a value of a parameter of the trait that a function gives and has not taken: `fn run(&self) -> O`.
//!
//! A trait with type parameters, `Weighter<K, V>`, is asked for with other type parameters of the same function or type. The glue is for
//! the value and for those, as Blood knows all of them where it passes the glue.
//!
//! A function without a value, `fn first() -> Self`, asks the glue that the running call has brought for the type: see
//! `kinds/element/any/making.rs`. Whoever needs such a trait is thus one that can make values by itself.
//!
//! The arguments, the status and the word are those of a closure, and its helpers move what needs one: see
//! [`crate::kinds::closure`]. A function of a trait in Blood has no `needs`, so what calls it provides the library. A `String` by
//! itself stays Blood's until Rust has copied it: the block has its address and length and then the text itself, and another question ends it.

pub mod make;
pub mod need;
pub mod take;

use super::closure::{Annotated, Closure};
use crate::subset::Shape;

/// The number of the first function in the glue. Those before are in `kinds/element/any`.
pub const FIRST: usize = 64;

/// What a parameter with the bound needs, in the view: this and the name of the trait.
pub const NEED: &str = "trait ";

pub struct OwnTrait {
    pub name: String,
    pub path: String,
    /// Whether only values that are `Copy` can have it.
    pub is_copy: bool,
    /// Its type parameters, as in `trait Weighter<K, V>`: the name of each, and whether only values that are `Copy` can be it.
    pub of: Vec<(String, bool)>,
    pub functions: Vec<OwnFunction>,
}

impl OwnTrait {
    /// What Rust passes to its functions.
    pub fn handed(&self) -> impl Iterator<Item = &Shape> {
        self.functions.iter().flat_map(|f| &f.calls.parameters).map(|given| &given.shape)
    }
}

pub struct OwnFunction {
    pub name: String,
    pub number: usize,
    /// The names of the parameters. The first is `self` if it is a method.
    pub parameters: Vec<String>,
    pub types: Annotated,
    /// The number of a parameter that is a value of the type, or a borrow of one: it knows the glue. Without one the running call
    /// has to say it, as for a default.
    pub knows: Option<usize>,
    /// The same for the parameters of the trait, as far as the function gives a value of one: the number of it, and of the
    /// function's parameter.
    pub others: Vec<(usize, Option<usize>)>,
    pub calls: Closure,
    /// The numbers of the parameters that the answer may be a part of, if it is a borrow.
    pub lenders: Vec<usize>,
}
