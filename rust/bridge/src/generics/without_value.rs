//! Traits with functions that get no value of the type, as the `NAME` of a message or a first state: only the type is known.

/// How much of something there is.
#[cfg_attr(blood, blood::visible)]
pub trait Measure: Sized {
    fn zero() -> Self;
    fn symbol() -> String;
    fn in_base(units: u64) -> u64;
    fn parse(text: &str) -> Option<Self>;
    fn units(&self) -> u64;
    /// By itself it asks the others.
    fn said(&self) -> String {
        format!("{} {}", self.units(), Self::symbol())
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn symbol_of<M: Measure>() -> String {
    M::symbol()
}

#[cfg_attr(blood, blood::visible)]
pub fn total_said<M: Measure>(all: &[M]) -> String {
    let total: u64 = all.iter().map(|one| M::in_base(one.units())).sum();
    format!("{total} of {}{}", M::symbol(), all.first().map(|one| format!(", first {}", one.said())).unwrap_or_default())
}

/// Two types in one call, each with its own answer.
#[cfg_attr(blood, blood::visible)]
pub fn both_symbols<A: Measure, B: Measure>() -> String {
    format!("{}/{}", A::symbol(), B::symbol())
}

#[cfg_attr(blood, blood::visible)]
pub fn parse_all<M: Measure>(text: &str) -> Vec<M> {
    text.split(' ').map(|one| M::parse(one).unwrap_or_else(M::zero)).collect()
}

/// Calls the closure in between, which can ask for another type.
#[cfg_attr(blood, blood::visible)]
pub fn symbol_around<M: Measure>(between: impl FnOnce() -> String) -> String {
    let before = M::symbol();
    let between = between();
    format!("{before} {between} {}", M::symbol())
}

/// It makes one where there is none.
#[cfg_attr(blood, blood::visible)]
pub struct Gauge<M: Measure>(Vec<M>);

impl<M: Measure> Gauge<M> {
    pub fn new() -> Self {
        Gauge(vec![M::zero()])
    }
    pub fn read(&mut self, text: &str) -> bool {
        M::parse(text).map(|one| self.0.push(one)).is_some()
    }
    pub fn last(&mut self) -> M {
        self.0.pop().unwrap_or_else(M::zero)
    }
}
