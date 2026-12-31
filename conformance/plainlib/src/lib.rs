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
    pub fn read(&mut self, mut from: impl std::io::Read) -> std::io::Result<usize> {
        let mut text = String::new();
        self.count += from.read_to_string(&mut text)? as u64;
        Ok(text.len())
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

std::thread_local! {
    static AT_END: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` on this thread whenever a [`Ticket`] ends there.
pub fn at_end(f: impl Fn() + 'static) {
    AT_END.with(|at_end| *at_end.borrow_mut() = Some(Box::new(f)));
}

/// A number that says when it ends.
pub struct Ticket {
    id: u64,
}

impl Ticket {
    pub fn new(id: u64) -> Ticket {
        Ticket { id }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        AT_END.with(|at_end| {
            if let Some(f) = &*at_end.borrow() {
                f()
            }
        });
    }
}
