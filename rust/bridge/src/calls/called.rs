//! Closures that get a closure of Rust's, to call it.

/// The names for these.
#[cfg_attr(blood, blood::expose)]
pub type Inner<'a> = Box<dyn Fn(i64) -> i64 + 'a>;
#[cfg_attr(blood, blood::expose)]
pub type Teller<'a> = Box<dyn FnMut(&str) -> usize + 'a>;

/// The middle of a chain: `next` is what comes behind it.
#[cfg_attr(blood, blood::visible)]
pub fn around(n: i64, layer: impl Fn(&dyn Fn(i64) -> i64, i64) -> i64) -> i64 {
    let more = n * 100;
    layer(&|x| x + more, n)
}

/// What the closure tells is there afterwards.
#[cfg_attr(blood, blood::visible)]
pub fn told(tells: impl FnOnce(&mut dyn FnMut(&str) -> usize)) -> String {
    let mut all = String::new();
    tells(&mut |text| {
        all += text;
        all.len()
    });
    all
}

/// The same for one that Rust keeps, on another thread, which asks for more than the name says.
#[cfg_attr(blood, blood::visible)]
pub fn around_elsewhere(layer: impl Fn(&(dyn Fn(i64) -> i64 + Sync)) -> i64 + Send + 'static) -> i64 {
    std::thread::spawn(move || layer(&|x| x * 2)).join().unwrap()
}
