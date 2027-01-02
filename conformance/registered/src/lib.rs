//! Someone else's crate that nobody calls. It makes itself known to `plainlib`, as `ctor`, `inventory` and `linkme` do it.

extern "C" fn start() {
    plainlib::STARTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[used]
#[link_section = ".init_array"]
static START: extern "C" fn() = start;

#[cfg(target_os = "linux")]
#[used]
#[link_section = "plainlib_names"]
static NAME: &str = "a crate that nobody calls";
