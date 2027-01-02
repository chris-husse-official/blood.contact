//! An address is a number. Safe code can do nothing with it, here or in Blood.

super::everywhere! { *const u8: ptr ptr_maybe ptr_pair ptr_all ptr_lent ptr_asked ptr_kept ptr_awaited PtrHolder ptr_held ptr_changed }

#[cfg_attr(blood, blood::visible)]
pub struct PtrBlock(Vec<u32>);

impl PtrBlock {
    pub fn new(len: usize) -> Self {
        PtrBlock(vec![7; len])
    }

    pub fn as_ptr(&self) -> *const u32 {
        self.0.as_ptr()
    }

    pub fn as_mut_ptr(&mut self) -> *mut u32 {
        self.0.as_mut_ptr()
    }

    pub fn starts_at(&self, at: *const u32, same: *mut u32) -> bool {
        self.0.as_ptr() == at && at == same.cast_const()
    }
}
