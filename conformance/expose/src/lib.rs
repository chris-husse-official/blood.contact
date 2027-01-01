//! Exposes the types of a crate that knows nothing about Blood.

#[cfg_attr(blood, blood::expose)]
pub use plainlib::Counter;

#[cfg_attr(blood, blood::expose)]
pub use plainlib::Span;

/// Under another name, and with the methods picked by hand.
#[cfg_attr(blood, blood::expose(methods = [new, seconds, ticks, advance]))]
pub use plainlib::Stamp as Moment;

/// `Counter::add_all` takes a list of its own. This one borrows.
#[cfg_attr(blood, blood::visible)]
pub fn add_all(counter: &mut Counter, items: &[u64]) {
    counter.add_all(items.iter().copied());
}

#[cfg_attr(blood, blood::visible)]
pub fn later(a: Moment, b: &Moment) -> Option<Moment> {
    (a.seconds() != b.seconds()).then(|| if a.seconds() > b.seconds() { a } else { *b })
}

#[cfg_attr(blood, blood::visible)]
pub fn between(a: &Moment, b: &Moment) -> Span {
    Span { from: a.seconds(), to: b.seconds() }
}
