//! The code in the wrappers for a `RangeInclusive`, whose fields are private: it is taken apart into a pair, and made of one.

/// An expression for the two ends of `value`, which is such a range or a `&` of one. The ends are then `&`, too.
pub fn ends(value: &str) -> String {
    format!("ranges::Inclusive::ends({value})")
}

/// An expression for the range with the pair `ends`.
pub fn of_ends(ends: &str) -> String {
    format!("ranges::of_ends({ends})")
}
