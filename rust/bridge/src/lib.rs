//! Our own Rust for the bridge: for everything that it can do, the smallest item that needs it. The gates test the bridge with
//! this crate alone. When a crate of somebody else shows something new, the smallest case of it comes here, with its test in
//! `rust/src/`. All names are in one namespace of Blood, whatever module they are in.

pub mod calls;
pub mod copies;
pub mod crates;
pub mod dynamic;
pub mod fixed;
pub mod for_std;
pub mod forms;
pub mod generics;
pub mod geom;
pub mod held;
pub mod inside;
pub mod items;
pub mod letters;
pub mod lend;
pub mod loose;
pub mod marks;
pub mod named;
pub mod nested;
pub mod shapes;
pub mod threads;
pub mod traits;
pub mod trusted;
pub mod unnamed;
pub mod values;
pub mod waits;
