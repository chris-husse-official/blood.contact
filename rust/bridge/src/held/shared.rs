//! Data in an `Arc` or an `Rc`, which crosses as what it holds.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Remembers every text that it has seen, once, and gives the one that it has.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Interner {
    known: HashMap<String, Arc<String>>,
}

impl Interner {
    pub fn new() -> Self {
        Interner::default()
    }
    pub fn intern(&mut self, text: &str) -> Arc<String> {
        self.known.entry(text.into()).or_insert_with(|| Arc::new(text.into())).clone()
    }
    pub fn all(&self) -> Vec<Arc<String>> {
        let mut all: Vec<_> = self.known.values().cloned().collect();
        all.sort();
        all
    }
}

/// How often what Blood has passed is shared, and the sum.
#[cfg_attr(blood, blood::visible)]
pub fn shared_sum(one: Arc<u8>, more: Vec<Arc<u8>>, flat: Vec<u8>, row: Rc<Vec<u32>>) -> (usize, u64) {
    let sum = more.iter().map(|n| u64::from(**n)).sum::<u64>() + flat.iter().map(|n| u64::from(*n)).sum::<u64>();
    (Arc::strong_count(&one) * Rc::strong_count(&row), sum + u64::from(*one) + row.iter().map(|n| u64::from(*n)).sum::<u64>())
}

#[cfg_attr(blood, blood::visible)]
pub fn shared_numbers(n: u8) -> Result<(Vec<Arc<u8>>, Rc<[u32; 2]>), Arc<u8>> {
    if n == 0 {
        return Err(Arc::new(7));
    }
    Ok((vec![Arc::new(n); 2], Rc::new([1, n.into()])))
}

/// An object, as others share a part of it.
#[cfg_attr(blood, blood::visible)]
pub struct Flyer {
    pub title: Arc<String>,
    pub copies: u32,
}

#[cfg_attr(blood, blood::visible)]
pub fn flyer(title: Arc<String>) -> Flyer {
    Flyer { title, copies: 1 }
}

/// An `Arc` with a name is an object, in data as well.
#[cfg_attr(blood, blood::visible)]
pub fn shared_named(of: Vec<crate::lend::SharedFerry>, more: Arc<Vec<Arc<u8>>>) -> (usize, Vec<Rc<u16>>) {
    (of.iter().map(|ferry| ferry.cabins()).sum(), more.iter().map(|n| Rc::new(u16::from(**n) + 1)).collect())
}
