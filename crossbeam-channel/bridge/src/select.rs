//! `Select`, which gathers what it borrows: `recv(&mut self, r: &'a Receiver<T>)` of a `Select<'a>`.

// For the mark `with`.
#[allow(unused_imports)]
use std::time::Instant;

#[cfg_attr(blood, blood::expose(with = [recv(T = _), recv(T = Instant)]))]
pub type Select<'a> = upstream::Select<'a>;

#[cfg_attr(blood, blood::expose(with = [recv(T = _), recv(T = Instant)]))]
pub type SelectedOperation<'a> = upstream::SelectedOperation<'a>;
