//! Lists of any type of Blood, and more containers of Rust's libraries.

pub mod copies;
pub mod graphs;
pub mod lists;
pub mod more;
pub mod native;
pub mod shared;
pub mod texts;
pub mod tokens;

/// The bytes that `malloc` has given out and not got back, for a test that nothing is left behind. 0 where that is not
/// known.
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
        }
        let Info(all) = mallinfo2();
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4]) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}
