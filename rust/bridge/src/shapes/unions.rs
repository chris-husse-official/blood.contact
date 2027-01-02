//! Unions. Anybody may make one and put a value into it, and only functions of Rust's say what is there.

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
#[repr(C)]
pub union UnionBits {
    pub number: u32,
    pub float: f32,
    pub bytes: [u8; 8],
}

impl UnionBits {
    /// Every value of the three is made of bits that are a number, as [`UnionBits::cleared`] has filled them all.
    pub fn cleared() -> UnionBits {
        UnionBits { bytes: [0; 8] }
    }

    pub fn low(&self) -> u32 {
        // SAFETY: each field starts with four bytes that have a value.
        unsafe { self.number }
    }
}

/// One that borrows and has a field of its own. It is no `Copy`, so it ends with `release`.
#[cfg_attr(blood, blood::visible)]
pub union UnionText<'a> {
    pub text: &'a str,
    pub number: (u64, u64),
    _hidden: u8,
}

#[cfg_attr(blood, blood::visible)]
pub struct UnionTold<'a> {
    what: UnionText<'a>,
    is_text: bool,
}

impl<'a> UnionTold<'a> {
    /// It believes nobody: a union does not know what is in it.
    pub fn of_text(text: &'a str) -> UnionTold<'a> {
        UnionTold { what: UnionText { text }, is_text: true }
    }

    pub fn text(&self) -> Option<&'a str> {
        // SAFETY: only `of_text` says that there is one.
        self.is_text.then(|| unsafe { self.what.text })
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn union_list(all: Vec<UnionBits>, one: Option<UnionBits>, last: &mut UnionBits) -> Vec<UnionBits> {
    last.number = 77;
    all.into_iter().chain(one).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn union_back(x: UnionText<'_>) -> UnionText<'_> {
    x
}
