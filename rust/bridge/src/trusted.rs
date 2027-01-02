//! What is sound only if the caller knows something, and what needs a feature of the processor.

/// # Safety
/// `at` is the address of a number that nobody changes.
#[blood::visible]
pub unsafe fn trusted_read(at: *const u64) -> u64 {
    unsafe { *at }
}

#[blood::visible]
pub struct TrustedRow {
    names: Vec<String>,
    spots: Vec<TrustedSpot>,
}

#[blood::visible]
pub struct TrustedSpot(u64);

impl TrustedSpot {
    pub fn get(&self) -> u64 {
        self.0
    }

    pub fn set(&mut self, to: u64) {
        self.0 = to;
    }
}

impl TrustedRow {
    pub fn new(names: Vec<String>) -> Self {
        let spots = names.iter().map(|name| TrustedSpot(name.len() as u64)).collect();
        TrustedRow { names, spots }
    }

    /// # Safety
    /// There is a name with this number.
    pub unsafe fn name(&self, i: usize) -> &str {
        unsafe { self.names.get_unchecked(i) }
    }

    /// # Safety
    /// As [`Self::name`].
    pub unsafe fn spot(&mut self, i: usize) -> &mut TrustedSpot {
        unsafe { self.spots.get_unchecked_mut(i) }
    }

    /// # Safety
    /// As [`Self::name`], of every number that `which` gives.
    pub unsafe fn longest(&self, which: impl Fn(usize) -> Option<usize>) -> Result<u64, String> {
        let all = (0..).map_while(which).map(|i| unsafe { self.spots.get_unchecked(i) }.0);
        all.max().ok_or("none of them".into())
    }

    /// # Safety
    /// As [`Self::name`].
    pub async unsafe fn later(&self, i: usize) -> u64 {
        unsafe { self.spots.get_unchecked(i) }.0
    }
}

/// # Safety
/// `i` is less than the length of `all`.
#[blood::visible]
pub unsafe fn trusted_part<T: Clone>(all: &[T], i: usize) -> T {
    unsafe { all.get_unchecked(i) }.clone()
}

/// A trait with a method that is `unsafe`.
pub trait Trusting {
    /// # Safety
    /// Nobody has asked before.
    unsafe fn first(&self) -> u64;
}

/// All that it can do, and what only a caller who knows the numbers may.
#[blood::expose(methods = [.., from_size_align_unchecked])]
pub use std::alloc::Layout as TrustedLayout;

/// All, and one of the two that the crate hides.
#[blood::expose(methods = [.., hidden, first], traits = [Trusting])]
pub type TrustedOpen = Opened<u64>;

pub struct Opened<T>(pub T);

impl Opened<u64> {
    pub fn new(n: u64) -> Self {
        Opened(n)
    }

    #[doc(hidden)]
    pub fn hidden(&self) -> u64 {
        self.0 + 1
    }

    #[doc(hidden)]
    pub fn hidden_too(&self) -> u64 {
        self.0 + 2
    }
}

impl Trusting for Opened<u64> {
    unsafe fn first(&self) -> u64 {
        self.0
    }
}

#[blood::visible]
pub static mut TRUSTED_COUNT: u32 = 3;

#[blood::visible]
pub static mut TRUSTED_NAME: String = String::new();

#[blood::visible]
pub static mut TRUSTED_SPOT: TrustedSpot = TrustedSpot(5);

/// Adds all of them with instructions that not every processor has.
#[blood::visible]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse4.2,popcnt"))]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))]
#[cfg_attr(target_family = "wasm", target_feature(enable = "bulk-memory"))]
pub fn trusted_ones(all: &[u64]) -> u32 {
    all.iter().map(|n| n.count_ones()).sum()
}
