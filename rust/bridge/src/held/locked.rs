//! What is behind a lock of std's. Whoever has the guard has the lock, and is the one thread that may give it back.

use super::objects::HeldItem;
pub use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};

/// What the lock guards. It ends with what is in it.
#[cfg_attr(blood, blood::visible)]
pub struct HeldTill {
    coins: Vec<u64>,
    items: Vec<HeldItem>,
}

impl HeldTill {
    pub fn new(item: HeldItem) -> Self {
        HeldTill { coins: Vec::new(), items: vec![item] }
    }
    pub fn put(&mut self, coin: u64) {
        self.coins.push(coin)
    }
    pub fn total(&self) -> u64 {
        self.coins.iter().sum()
    }
    /// What was in it ends.
    pub fn swap(&mut self, item: HeldItem) {
        self.items = vec![item];
    }
    pub fn items(&self) -> &[HeldItem] {
        &self.items
    }
}

/// Panics while it has the lock, which is poisoned then.
#[cfg_attr(blood, blood::visible)]
pub fn jam_till(lock: &TillLock) {
    let jammed = catch_unwind(AssertUnwindSafe(|| {
        let mut till = lock.lock().unwrap();
        till.put(1000);
        panic!("the till is jammed")
    }));
    assert!(jammed.is_err());
}

#[cfg_attr(blood, blood::expose(methods = [new, lock, try_lock, is_poisoned, clear_poison, into_inner, get_mut]))]
pub type TillLock = Mutex<HeldTill>;
#[cfg_attr(blood, blood::expose(methods = [put, total, swap, items]))]
pub type TillGuard<'a> = MutexGuard<'a, HeldTill>;
#[cfg_attr(blood, blood::expose(methods = [into_inner]))]
pub type TillPoisoned<'a> = PoisonError<MutexGuard<'a, HeldTill>>;
#[cfg_attr(blood, blood::expose(methods = [into_inner]))]
pub type TillLeft = PoisonError<HeldTill>;

#[cfg_attr(blood, blood::expose(methods = [to_string]))]
pub type TillNotNow<'a> = TryLockError<MutexGuard<'a, HeldTill>>;

/// One that several threads have.
#[cfg_attr(blood, blood::expose(methods = [new, lock, strong_count]))]
pub type SharedTill = Arc<Mutex<HeldTill>>;

/// Of a number, which the guard leads to.
#[cfg_attr(blood, blood::expose(methods = [new, lock]))]
pub type CountLock = Mutex<u64>;
#[cfg_attr(blood, blood::expose(traits = [Deref]))]
pub type CountGuard<'a> = MutexGuard<'a, u64>;
#[cfg_attr(blood, blood::expose(methods = [into_inner]))]
pub type CountPoisoned<'a> = PoisonError<MutexGuard<'a, u64>>;

#[cfg_attr(blood, blood::expose(methods = [new, read, write]))]
pub type TillBoard = RwLock<HeldTill>;
#[cfg_attr(blood, blood::expose(methods = [total]))]
pub type TillReader<'a> = RwLockReadGuard<'a, HeldTill>;
#[cfg_attr(blood, blood::expose(methods = [total, put]))]
pub type TillWriter<'a> = RwLockWriteGuard<'a, HeldTill>;
#[cfg_attr(blood, blood::expose(methods = [into_inner]))]
pub type ReaderPoisoned<'a> = PoisonError<RwLockReadGuard<'a, HeldTill>>;
#[cfg_attr(blood, blood::expose(methods = [into_inner]))]
pub type WriterPoisoned<'a> = PoisonError<RwLockWriteGuard<'a, HeldTill>>;
