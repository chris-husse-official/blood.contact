//! What makes copies of values of which only Blood knows how.

use super::picks::{Counted, Ticks};

#[cfg_attr(blood, blood::visible)]
pub fn two_of<T: Clone>(value: &T) -> (T, T) {
    (value.clone(), value.clone())
}

/// As many as `count`, or an error when all are made.
#[cfg_attr(blood, blood::visible)]
pub fn many_of<T: Clone>(value: T, count: usize, fail: bool) -> Result<Vec<T>, String> {
    let all = vec![value; count];
    if fail { Err(format!("{} too many", all.len())) } else { Ok(all) }
}

#[derive(Clone)]
pub struct Rack<K, V>(Vec<(K, Option<V>)>);

/// Takes any value. Only who copies it needs values with copies.
#[cfg_attr(blood, blood::expose)]
pub type RackOf<K, V> = Rack<K, V>;

impl<K, V> Rack<K, V> {
    pub fn new() -> Self {
        Rack(Vec::new())
    }

    pub fn put(&mut self, key: K, value: Option<V>) {
        self.0.push((key, value));
    }

    pub fn pop(&mut self) -> Option<(K, Option<V>)> {
        self.0.pop()
    }

    pub fn first(&self) -> Option<&K> {
        self.0.first().map(|(key, _)| key)
    }
}

/// `Clone`, and it counts.
#[derive(Clone)]
#[cfg_attr(blood, blood::visible)]
pub struct Coupon(u64, Counted);

impl Coupon {
    pub fn new(ticks: &Ticks, number: u64) -> Coupon {
        Coupon(number, Counted::new(ticks))
    }

    pub fn number(&self) -> u64 {
        self.0
    }
}
