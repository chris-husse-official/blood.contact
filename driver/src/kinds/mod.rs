//! A module for each kind of value that crosses. What is asked of all kinds is one function with a `match` elsewhere, and each arm of
//! it calls the module of its kind: `take` recognises a kind and says where it may stand, `make` makes its code and its part of
//! the view (`view` if that is long), `runtime` is pasted into the crate.

pub mod apart;
pub mod array;
pub mod closure;
pub mod closure_kept;
pub mod closure_lent;
pub mod data;
pub mod element;
pub mod exact;
pub mod forever;
pub mod known;
pub mod object;
pub mod operation;
pub mod option;
pub mod os_text;
pub mod outcome;
pub mod own_trait;
pub mod parts;
pub mod pin;
pub mod place;
pub mod plain;
pub mod poll;
pub mod range;
pub mod rows;
pub mod scalar;
pub mod serde;
pub mod slice;
pub mod text;
pub mod tuple;
pub mod twice;
