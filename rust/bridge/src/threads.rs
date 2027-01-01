//! One type for each thing that Rust says about threads: `Send` and `Sync`, `Send` alone, neither.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::ThreadId;

/// `Send` and `Sync`: changed through `&self` by any number of threads.
#[cfg_attr(blood, blood::visible)]
pub struct Meter {
    name: String,
    hits: AtomicU64,
    seen: Mutex<Vec<ThreadId>>,
}

impl Meter {
    pub fn new(name: &str) -> Meter {
        Meter { name: name.into(), hits: AtomicU64::new(0), seen: Mutex::new(Vec::new()) }
    }

    pub fn hit(&self, by: u64) {
        self.hits.fetch_add(by, Ordering::Relaxed);
        let mut seen = self.seen.lock().unwrap();
        let me = std::thread::current().id();
        if !seen.contains(&me) {
            seen.push(me);
        }
    }

    pub fn hits(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    /// How many threads have called [`Meter::hit`].
    pub fn threads(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    // site: name
    pub fn name(&self) -> &str { // site-part: result "&str"
        &self.name
    }
    // site: end

    pub fn rename(&mut self, name: &str) {
        self.name = name.into();
    }

    pub fn label(&self) -> Label<'_> {
        Label(&self.name)
    }
}

/// `Copy`, and as free to cross as what it borrows from.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Label<'a>(&'a str);

impl<'a> Label<'a> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn text(self) -> &'a str {
        self.0
    }
}

/// `Send` alone: `&self` changes it without a lock, so one thread at a time.
#[cfg_attr(blood, blood::visible)]
pub struct Tally {
    n: Cell<u64>,
    log: RefCell<Vec<u64>>,
}

impl Tally {
    pub fn new() -> Tally {
        Tally { n: Cell::new(0), log: RefCell::new(Vec::new()) }
    }

    pub fn add(&self, by: u64) -> u64 {
        self.n.set(self.n.get() + by);
        self.log.borrow_mut().push(by);
        self.n.get()
    }

    pub fn log(&self) -> Vec<u64> {
        self.log.borrow().clone()
    }

    pub fn latest(&self) -> Latest<'_> {
        Latest(&self.n)
    }
}

/// `Copy` and neither `Send` nor `Sync`, because of what it borrows.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Latest<'a>(&'a Cell<u64>);

impl Latest<'_> {
    pub fn get(&self) -> u64 {
        self.0.get()
    }
}

/// Lends a `Meter`, which any thread may read, and a `Tally`, which none but this one may.
#[cfg_attr(blood, blood::visible)]
pub struct Desk {
    meter: Meter,
    tally: Tally,
}

impl Desk {
    pub fn new() -> Desk {
        Desk { meter: Meter::new("desk"), tally: Tally::new() }
    }

    pub fn meter(&self) -> &Meter {
        &self.meter
    }

    pub fn meter_mut(&mut self) -> &mut Meter {
        &mut self.meter
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    pub fn tally_mut(&mut self) -> &mut Tally {
        &mut self.tally
    }
}

/// `Send` and `Sync`, and lends its parts as `&mut`.
#[cfg_attr(blood, blood::visible)]
pub struct Rack {
    meters: Vec<Meter>,
}

impl Rack {
    pub fn new(meters: usize) -> Rack {
        Rack { meters: (0..meters).map(|i| Meter::new(&format!("m{i}"))).collect() }
    }

    pub fn first_mut(&mut self) -> Option<&mut Meter> {
        self.meters.first_mut()
    }

    /// Takes the last meters away, one by one. The rack has none while this goes on.
    pub fn taken(&mut self) -> Taken<'_> {
        Taken(self.meters.drain(..))
    }

    pub fn hits(&self) -> u64 {
        self.meters.iter().map(Meter::hits).sum()
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Taken<'a>(std::vec::Drain<'a, Meter>);

impl Iterator for Taken<'_> {
    type Item = Meter;

    fn next(&mut self) -> Option<Meter> {
        self.0.next_back()
    }
}

/// Neither: the count of the `Rc` is changed without a lock, by two objects that do not know of each other.
#[cfg_attr(blood, blood::visible)]
pub struct Handle(Rc<String>);

impl Handle {
    pub fn new(text: &str) -> Handle {
        Handle(Rc::new(text.into()))
    }

    pub fn again(&self) -> Handle {
        Handle(self.0.clone())
    }

    pub fn owners(&self) -> usize {
        Rc::strong_count(&self.0)
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

/// Starts from a text and is used up, so the object crosses in both directions.
#[cfg_attr(blood, blood::visible)]
pub fn threads_total(tally: Tally) -> u64 {
    tally.n.get()
}

#[cfg_attr(blood, blood::visible)]
pub fn mix(x: u64, rounds: u32) -> u64 {
    (0..rounds).fold(x, |x, _| (x ^ (x >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9))
}
