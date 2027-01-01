//! Data whose end runs code of Blood's, which calls this crate again.

use std::fmt::Display;

/// Runs `f` whenever a `Ticket` ends.
#[cfg_attr(blood, blood::visible)]
pub fn at_end(f: impl Fn() + 'static) {
    plainlib::at_end(f);
}

/// What Blood sees of a `Ticket`.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Number {
    pub id: u64,
}

#[cfg_attr(blood, blood::expose(as = Number))]
pub use plainlib::Ticket;

impl From<&Ticket> for Number {
    fn from(ticket: &Ticket) -> Number {
        Number { id: ticket.id() }
    }
}

impl From<Number> for Ticket {
    fn from(number: Number) -> Ticket {
        Ticket::new(number.id)
    }
}

/// The result ends here, after it has been written for Blood.
#[cfg_attr(blood, blood::visible)]
pub fn tickets(first: u64, count: u64) -> Vec<Ticket> {
    (first..first + count).map(Ticket::new).collect()
}

/// The arguments end here, after the result has been written.
#[cfg_attr(blood, blood::visible)]
pub fn labels(of: &[Ticket]) -> Vec<String> {
    of.iter().map(|ticket| label(&ticket.id())).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn names(count: u64) -> Vec<String> {
    (0..count).map(|i| format!("name {i}")).collect()
}

fn label(of: &impl Display) -> String {
    format!("ticket {of}")
}

/// What a closure gets ends after it has been written, too.
#[cfg_attr(blood, blood::visible)]
pub fn with_tickets(first: u64, count: u64, f: impl FnOnce(Vec<Ticket>) -> u64) -> u64 {
    f(tickets(first, count))
}
