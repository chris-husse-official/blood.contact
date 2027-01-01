// refused: `blood::visible` belongs on a struct, an enum or a free function
#[blood::visible] pub static LIMIT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
