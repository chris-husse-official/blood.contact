//! Lists of objects that Rust may copy: Blood has their bytes.

use std::collections::HashMap;

/// 12 bytes in Rust, which are two words in Blood.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldKey {
    index: u32,
    version: u32,
    is_last: bool,
}

impl HeldKey {
    pub fn new(index: u32) -> Self {
        HeldKey { index, version: index * 10, is_last: false }
    }
    pub fn index(&self) -> u32 {
        self.index
    }
    pub fn version(&self) -> u32 {
        self.version
    }
}

/// More bytes than a call has registers for, and aligned to more than a word.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
#[repr(align(16))]
pub struct HeldWide([u64; 5]);

impl HeldWide {
    pub fn new(from: u64) -> Self {
        HeldWide(std::array::from_fn(|i| from + i as u64))
    }
    pub fn sum(&self) -> u64 {
        self.0.iter().sum()
    }
}

/// Without any bytes.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct HeldNothing(());

impl HeldNothing {
    pub fn is_here(&self) -> bool {
        true
    }
}

/// No other thread may have it.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct HeldHere(u8, std::marker::PhantomData<*const u8>);

impl HeldHere {
    pub fn number(&self) -> u8 {
        self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn keys_to(n: u32) -> Vec<HeldKey> {
    (0..n).map(HeldKey::new).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn sum_of_keys(keys: &[HeldKey]) -> u32 {
    keys.iter().map(|key| key.index + key.version).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn turned_keys(mut keys: Vec<HeldKey>) -> Vec<HeldKey> {
    keys.reverse();
    keys
}

#[cfg_attr(blood, blood::visible)]
pub fn wides_to(n: u64) -> Vec<HeldWide> {
    (0..n).map(HeldWide::new).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn sum_of_wides(wides: &[HeldWide]) -> u64 {
    wides.iter().map(HeldWide::sum).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn nothings(all: Vec<HeldNothing>, more: usize) -> Vec<HeldNothing> {
    vec![HeldNothing(()); all.len() + more]
}

#[cfg_attr(blood, blood::visible)]
pub fn heres(n: u8) -> Vec<HeldHere> {
    (0..n).map(|i| HeldHere(i, std::marker::PhantomData)).collect()
}

/// Beside everything else that data can have in it.
#[cfg_attr(blood, blood::visible)]
pub fn keys_by_name(keys: HashMap<String, Vec<HeldKey>>) -> Vec<(String, Option<HeldKey>, Box<HeldWide>)> {
    let mut all: Vec<_> =
        keys.into_iter().map(|(name, keys)| (name, keys.last().copied(), Box::new(HeldWide::new(keys.len() as u64)))).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

#[cfg_attr(blood, blood::visible)]
pub fn kept_keys(keys: &[HeldKey], f: impl Fn(&[HeldKey]) -> Vec<HeldKey>) -> Option<Vec<HeldKey>> {
    let kept = f(keys);
    (!kept.is_empty()).then_some(kept)
}

#[cfg_attr(blood, blood::visible)]
pub fn given_keys(n: u32, f: impl Fn(Vec<HeldKey>) -> Vec<HeldKey>) -> Result<Vec<HeldKey>, String> {
    let kept = f(keys_to(n));
    if kept.is_empty() { Err("none".into()) } else { Ok(kept) }
}

#[cfg_attr(blood, blood::visible)]
pub async fn keys_later(keys: Vec<HeldKey>) -> Vec<HeldKey> {
    std::future::ready(turned_keys(keys)).await
}

/// Lends its keys, of which Blood gets copies.
#[cfg_attr(blood, blood::visible)]
pub struct HeldRing {
    keys: Vec<HeldKey>,
}

impl HeldRing {
    pub fn new(n: u32) -> Self {
        HeldRing { keys: keys_to(n) }
    }
    pub fn keys(&self) -> &[HeldKey] {
        &self.keys
    }
    pub fn clear(&mut self) {
        self.keys.clear();
    }
}

/// One next to other values, in a parameter.
#[cfg_attr(blood, blood::visible)]
pub fn named_key((key, name): (HeldKey, String), others: &(HeldKey, Option<HeldKey>)) -> String {
    format!("{name} {} {} {:?}", key.index, others.0.index, others.1.map(|key| key.index))
}

/// Lends each of its keys to be changed, and says what they are then.
#[cfg_attr(blood, blood::visible)]
pub fn changed_keys(n: u32, mut f: impl FnMut(u32, &mut HeldKey)) -> Vec<HeldKey> {
    let mut keys = keys_to(n);
    keys.iter_mut().enumerate().for_each(|(i, key)| f(i as u32, key));
    keys
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_wide(mut f: impl FnMut(&mut HeldWide) -> bool) -> (bool, u64) {
    let mut wide = HeldWide::new(0);
    (f(&mut wide), wide.sum())
}

/// The same with a closure that Rust keeps, and one that can fail.
#[cfg_attr(blood, blood::visible)]
pub fn changed_later(f: impl Fn(&mut HeldKey) -> Result<(), String> + Send + 'static) -> Result<HeldKey, String> {
    std::thread::scope(|scope| {
        let changing = scope.spawn(move || {
            let mut key = HeldKey::new(1);
            f(&mut key).map(|()| key)
        });
        changing.join().unwrap()
    })
}

impl HeldKey {
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }
}

/// An index into a list of some type, which has no value of it.
pub struct HeldId<T>(u32, std::marker::PhantomData<fn() -> T>);

#[cfg_attr(blood, blood::expose)]
pub type HeldIdOf<T> = HeldId<T>;

impl<T> Clone for HeldId<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for HeldId<T> {}

impl<T> HeldId<T> {
    pub fn new(number: u32) -> Self {
        HeldId(number, std::marker::PhantomData)
    }
    pub fn number(&self) -> u32 {
        self.0
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn changed_id<T>(mut id: HeldId<T>, mut f: impl FnMut(&mut HeldId<T>)) -> HeldId<T> {
    f(&mut id);
    id
}
