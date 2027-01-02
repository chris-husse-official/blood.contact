//! A `&mut` of a value of Blood as an argument, and a `&` or a `&mut` of one that may be absent.

use crate::generics::Stretch;
use serde::{Serialize, de::DeserializeOwned};

#[cfg_attr(blood, blood::visible)]
pub fn change_to_larger<T: Ord + Clone>(value: &mut T, other: &T) -> bool {
    let is_larger = *other > *value;
    if is_larger {
        *value = other.clone();
    }
    is_larger
}

#[cfg_attr(blood, blood::visible)]
pub fn change_places<T>(a: &mut T, b: &mut T) {
    std::mem::swap(a, b);
}

/// Gives the value from before.
#[cfg_attr(blood, blood::visible)]
pub fn change_to_default<T: Default>(value: &mut T) -> T {
    std::mem::take(value)
}

#[cfg_attr(blood, blood::visible)]
pub fn change_copied<T: Copy>(value: &mut T, by: T) {
    *value = by;
}

/// Also if the call fails.
#[cfg_attr(blood, blood::visible)]
pub fn change_or_fail<T>(value: &mut T, by: T, fails: bool) -> Result<(), String> {
    *value = by;
    if fails { Err("changed all the same".into()) } else { Ok(()) }
}

/// Which of them are there, and what the one to change was.
#[cfg_attr(blood, blood::visible)]
pub fn change_if<T: Clone + PartialEq>(value: Option<&mut T>, by: Option<&T>) -> (u8, bool) {
    let found = u8::from(value.is_some()) + 2 * u8::from(by.is_some());
    match (value, by) {
        (Some(value), Some(by)) => {
            let is_same = value == by;
            *value = by.clone();
            (found, is_same)
        }
        _ => (found, false),
    }
}

/// The value goes into the list, and the one that was there comes out.
#[cfg_attr(blood, blood::visible)]
pub fn change_with_first<T>(all: &mut Stretch<T>, value: &mut T) -> bool {
    all.first_mut().map(|first| std::mem::swap(first, value)).is_some()
}

/// Changes one of the two, and then panics.
#[cfg_attr(blood, blood::visible)]
pub fn change_or_panic<T>(a: &mut T, b: &mut T) {
    std::mem::swap(a, b);
    panic!("changed both");
}

/// Gives what was there as JSON. The value stays if the text is none.
#[cfg_attr(blood, blood::visible)]
pub fn change_to_read<T: Serialize + DeserializeOwned>(value: &mut T, text: &str) -> Result<String, String> {
    let old = serde_json::to_string(value).map_err(|e| e.to_string())?;
    *value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    Ok(old)
}

#[cfg_attr(blood, blood::visible)]
pub fn written_if<T: Serialize>(value: Option<&T>) -> String {
    serde_json::to_string(&value).unwrap_or_default()
}
