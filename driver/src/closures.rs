//! For callers in files of others: see [`crate::kinds::closure`].

pub(crate) use crate::kinds::closure::helpers::helpers;
pub(crate) use crate::kinds::closure::make::{PRELUDE, argument, fits};
pub(crate) use crate::kinds::closure::take::is_one;
pub(crate) use crate::kinds::closure::{Answer, Closure, Given, Helped, Kind};
pub(crate) use crate::kinds::closure_kept::Kept;
