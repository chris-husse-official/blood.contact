//! The allocator for a crate on wasm.

/// On wasm both sides take blocks from one memory. Rust's own allocator there and Blood's would each believe that
/// all of it past some address is theirs, so Rust uses Blood's.
pub const ALLOCATOR: &str = r#"
    struct Malloc;

    #[global_allocator]
    static MALLOC: Malloc = Malloc;

    unsafe extern "C" {
        fn malloc(size: usize) -> *mut u8;
        fn calloc(count: usize, size: usize) -> *mut u8;
        fn realloc(block: *mut u8, size: usize) -> *mut u8;
        fn posix_memalign(block: *mut *mut u8, align: usize, size: usize) -> i32;
        fn free(block: *mut u8);
    }

    /// What `malloc` gives without being asked.
    const ALIGN: usize = 16;

    unsafe impl rt::alloc::GlobalAlloc for Malloc {
        unsafe fn alloc(&self, layout: rt::alloc::Layout) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { malloc(layout.size()) };
            }
            let mut block = rt::ptr::null_mut();
            let status = unsafe { posix_memalign(&mut block, layout.align(), layout.size()) };
            if status == 0 { block } else { rt::ptr::null_mut() }
        }

        unsafe fn alloc_zeroed(&self, layout: rt::alloc::Layout) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { calloc(1, layout.size()) };
            }
            let block = unsafe { self.alloc(layout) };
            if !block.is_null() {
                unsafe { block.write_bytes(0, layout.size()) };
            }
            block
        }

        unsafe fn realloc(&self, block: *mut u8, layout: rt::alloc::Layout, size: usize) -> *mut u8 {
            if layout.align() <= ALIGN {
                return unsafe { realloc(block, size) };
            }
            let new = unsafe { self.alloc(rt::alloc::Layout::from_size_align_unchecked(size, layout.align())) };
            if !new.is_null() {
                unsafe {
                    rt::ptr::copy_nonoverlapping(block, new, rt::cmp::Ord::min(layout.size(), size));
                    free(block);
                }
            }
            new
        }

        unsafe fn dealloc(&self, block: *mut u8, _: rt::alloc::Layout) {
            unsafe { free(block) }
        }
    }
"#;
