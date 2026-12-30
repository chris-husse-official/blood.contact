//! Someone else's crate: it has never heard of Blood.

/// An object: private fields, and an owned text.
pub struct Counter {
    name: String,
    count: u64,
}

impl Counter {
    pub fn new(name: &str) -> Counter {
        Counter { name: name.to_string(), count: 0 }
    }
    /// Without a wrapper this has no symbol to call.
    #[inline]
    pub fn bump(&mut self) -> u64 {
        self.count += 1;
        self.count
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn add_all<I: IntoIterator<Item = u64>>(&mut self, items: I) {
        self.count += items.into_iter().sum::<u64>();
    }
    pub fn words(&self) -> Vec<String> {
        self.name.split(' ').map(String::from).collect()
    }
}

/// `Copy` with private fields.
#[derive(Clone, Copy)]
pub struct Stamp {
    seconds: u64,
    ticks: u32,
}

impl Stamp {
    pub fn new(seconds: u64, ticks: u32) -> Stamp {
        Stamp { seconds, ticks }
    }
    pub fn seconds(&self) -> u64 {
        self.seconds
    }
    pub fn ticks(self) -> u32 {
        self.ticks
    }
    pub fn advance(&mut self, seconds: u64) {
        self.seconds += seconds;
    }
    pub fn reset(&mut self) {
        self.seconds = 0;
    }
}

/// Nothing but public plain fields.
pub struct Span {
    pub from: u64,
    pub to: u64,
}

impl Span {
    pub fn len(&self) -> u64 {
        self.to - self.from
    }
}
