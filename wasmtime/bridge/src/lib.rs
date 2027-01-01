//! `wasmtime` for Blood: compile a module, give it functions of Blood's, call what it exports.
//!
//! Nearly every function of the crate takes `impl AsContext` or `impl AsContextMut`, which the bridge cannot choose for.
//! Here it is always a [`Context`], which a [`Store`] and a [`Caller`] both give with `as_context_mut`.
// `HostFunc` keeps the closures of Blood as `Box<dyn Any>`, and only asks what they are in a `debug_assert!`.
#![cfg_attr(blood, blood::keeps_any)]

mod externals;
mod failure;
mod host;
mod oracle;
mod typed;

pub use externals::*;
pub use failure::*;
pub use host::*;
pub use oracle::*;
pub use typed::*;

pub use upstream::AsContextMut;

#[cfg_attr(blood, blood::expose)]
pub use upstream::Config;
#[cfg_attr(blood, blood::expose)]
pub use upstream::Engine;
#[cfg_attr(blood, blood::expose)]
pub use upstream::FuncType;
#[cfg_attr(blood, blood::expose)]
pub use upstream::GlobalType;
#[cfg_attr(blood, blood::expose)]
pub use upstream::MemoryType;
#[cfg_attr(blood, blood::expose(with = [new(bytes = &str)]))]
pub use upstream::Module;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::OptLevel;
#[cfg_attr(blood, blood::expose)]
pub use upstream::TableType;

#[cfg_attr(blood, blood::expose(traits = [AsContextMut]))]
pub type Store<T> = upstream::Store<T>;
#[cfg_attr(blood, blood::expose(traits = [AsContextMut]))]
pub type Caller<'a, T> = upstream::Caller<'a, T>;
#[cfg_attr(blood, blood::expose)]
pub type Context<'a, T> = upstream::StoreContextMut<'a, T>;
#[cfg_attr(blood, blood::expose(with = [instantiate(store = &mut Store)]))]
pub type Linker<T> = upstream::Linker<T>;
#[cfg_attr(blood, blood::expose(with = [instantiate(store = &mut Store)]))]
pub type InstancePre<T> = upstream::InstancePre<T>;
