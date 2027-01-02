//! Blood's own types as type arguments of Rust's.
//!
//! Rust compiles a generic type once per argument, and it cannot compile one for a type of Blood. So a
//! `#[blood::expose] pub type Queue<T> = VecDeque<T>` is compiled for a type that stands for any value of Blood:
//! `Any<N, P>` holds the value's own `N` words, whatever they mean, and the address of a function of Blood that
//! knows. Nothing is allocated for it. A larger value is behind a pointer, on Blood's side.
//!
//! For a parameter with the bound `T: Copy` it is a `Bits<N, P>`, which has the same and nothing to drop.
//!
//! `P` is the number of the type parameter. Two parameters are thus two types to Rust, and what it says about a
//! signature with them in it says which parameter stands where.
//!
//! There is one Rust type for all types of Blood, and three things follow from that:
//!
//! - Every value brings the function for its type. It has what the parameter's bounds ask for, so each method only
//!   gets to Blood if the values in the container are known to have what it needs: [`needs_of`].
//! - Whatever tells types apart at run time would take a value of one type for one of another. [`crate::told_apart`]
//!   sees to it that nothing in the library does, unless the crate asks for types that are told apart: [`crate::kinds::apart`].
//! - Blood checks the types that Rust cannot see: `Queue<str>` and `Queue<u64>` are two types there.

mod bounds;
mod implemented;
mod matched;
mod names;
mod needs;
mod stand;

pub use self::bounds::{BROUGHT, GIVEN, MOST_MADE, OWN_IMPL, has_texts, implied, is_made_by, is_of_bare_serde, is_of_serde, known, spelled};
pub use self::implemented::implements;
pub use self::matched::{differs_in_copy, matched};
pub use self::names::{named, named_in_call, new_in, new_parameters, readable, simple, taken};
pub use self::needs::{Needs, holds, holds_for_closure, needs, needs_of, shows_values, written};
pub use self::stand::{forget_module, is_module, module, 
    arguments, asked, choices, is_added, is_asked, is_bits, is_copy, is_value, parameter, path, path_of_any_size, path_of_asked, path_of_number, path_of_size, is_told_apart, stand_in, unknown_type,
};
pub use crate::kinds::element::{declared::declared, runtime::SOURCE};

use std::collections::BTreeSet;

/// How many words a value can have in place. Each parameter of a type has a size of its own.
pub const SIZES: [usize; 3] = [1, 3, 8];

/// The words that a value takes where it crosses: Blood makes room for the largest size.
pub const WORDS: usize = 8;

/// A type parameter that Blood gives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Parameter {
    pub name: String,
    /// What Blood's type has to have: names from the table in [`bounds`].
    pub needs: BTreeSet<&'static str>,
    /// Whether the numbers that the crate asks for stand for themselves here: see [`crate::kinds::exact::settle`].
    pub is_exact: bool,
    /// Whether the types that it can be are told apart: see [`crate::kinds::apart`].
    pub is_apart: bool,
    /// Whether they cannot: see [`bounds::OWN_IMPL`].
    pub is_never_exact: bool,
    /// Whether Blood gives values of it that nothing comes with: see [`bounds::GIVEN`].
    pub is_given: bool,
}

impl Parameter {
    /// Whether Rust may make a value for it by itself, or ask something of its type.
    pub fn is_made(&self) -> bool {
        self.is_given || self.needs.iter().any(|need| is_made_by(need))
    }

    pub fn uses_serde(&self) -> bool {
        self.needs.contains("read") || self.needs.contains("write")
    }
}
