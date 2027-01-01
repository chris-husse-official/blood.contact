//! `Select`, which in Rust gathers what it borrows: `recv(&mut self, r: &'a Receiver<T>)` of a `Select<'a>`.

use crate::{Clock, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use upstream::{
    ReadyTimeoutError, RecvError, SelectTimeoutError, SendError, TryReadyError, TrySelectError,
};

/// The crate's `Select`, made anew for each question from handles of its own. They keep a channel alive no longer than
/// the borrows of Rust's, which also last as long as the `Select`.
///
/// By hand: linked-lifetimes.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone)]
pub struct Select {
    handles: Vec<Option<Arc<dyn Handle>>>,
    is_biased: bool,
}

/// The crate's `SelectedOperation`.
///
/// By hand: linked-lifetimes.
#[cfg_attr(blood, blood::visible)]
pub struct SelectedOperation<'a> {
    operation: upstream::SelectedOperation<'a>,
    handle: &'a dyn Handle,
}

trait Handle: Send + Sync {
    fn add<'a>(&'a self, to: &mut upstream::Select<'a>);
    /// Where the handle is, and whether it is a sender.
    fn place(&self) -> (*const (), bool);
}

impl<T: Send + 'static> Handle for Sender<T> {
    fn add<'a>(&'a self, to: &mut upstream::Select<'a>) {
        to.send(self);
    }
    fn place(&self) -> (*const (), bool) {
        ((&raw const *self).cast(), true)
    }
}

impl<T: Send + 'static> Handle for Receiver<T> {
    fn add<'a>(&'a self, to: &mut upstream::Select<'a>) {
        to.recv(self);
    }
    fn place(&self) -> (*const (), bool) {
        ((&raw const *self).cast(), false)
    }
}

impl Select {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Select {
        Select { handles: Vec::new(), is_biased: false }
    }
    pub fn new_biased() -> Select {
        Select { handles: Vec::new(), is_biased: true }
    }
    pub fn send<T: Send + 'static>(&mut self, sender: &Sender<T>) -> usize {
        self.add(Arc::new(sender.clone()))
    }
    pub fn recv<T: Send + 'static>(&mut self, receiver: &Receiver<T>) -> usize {
        self.add(Arc::new(receiver.clone()))
    }
    pub fn recv_clock(&mut self, clock: &Clock) -> usize {
        self.add(Arc::new(clock.clone()))
    }
    pub fn remove(&mut self, index: usize) {
        let handle = self.handles.get_mut(index).expect("index out of bounds");
        assert!(handle.take().is_some(), "no operation with this index");
    }
    pub fn select(&mut self) -> SelectedOperation<'_> {
        self.selected(self.ask().select())
    }
    pub fn try_select(&mut self) -> Result<SelectedOperation<'_>, TrySelectError> {
        self.ask().try_select().map(|operation| self.selected(operation))
    }
    pub fn select_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<SelectedOperation<'_>, SelectTimeoutError> {
        self.ask().select_timeout(timeout).map(|operation| self.selected(operation))
    }
    pub fn select_deadline(
        &mut self,
        deadline: Instant,
    ) -> Result<SelectedOperation<'_>, SelectTimeoutError> {
        self.ask().select_deadline(deadline).map(|operation| self.selected(operation))
    }
    pub fn ready(&mut self) -> usize {
        self.ask().ready()
    }
    pub fn try_ready(&mut self) -> Result<usize, TryReadyError> {
        self.ask().try_ready()
    }
    pub fn ready_timeout(&mut self, timeout: Duration) -> Result<usize, ReadyTimeoutError> {
        self.ask().ready_timeout(timeout)
    }
    pub fn ready_deadline(&mut self, deadline: Instant) -> Result<usize, ReadyTimeoutError> {
        self.ask().ready_deadline(deadline)
    }

    fn add(&mut self, handle: Arc<dyn Handle>) -> usize {
        self.handles.push(Some(handle));
        self.handles.len() - 1
    }

    /// The crate's own, with the same indices.
    fn ask(&self) -> upstream::Select<'_> {
        let (_, nobody) = NOBODY.get_or_init(|| upstream::bounded(0));
        let mut select =
            if self.is_biased { upstream::Select::new_biased() } else { upstream::Select::new() };
        for (index, handle) in self.handles.iter().enumerate() {
            match handle {
                Some(handle) => handle.add(&mut select),
                None => {
                    select.recv(nobody);
                    select.remove(index);
                }
            }
        }
        select
    }

    fn selected<'a>(&'a self, operation: upstream::SelectedOperation<'a>) -> SelectedOperation<'a> {
        let handle = self.handles[operation.index()].as_ref().expect("it was selected");
        SelectedOperation { operation, handle: &**handle }
    }
}

static NOBODY: std::sync::OnceLock<(Sender<()>, Receiver<()>)> = std::sync::OnceLock::new();

impl SelectedOperation<'_> {
    pub fn index(&self) -> usize {
        self.operation.index()
    }
    pub fn send<T: Send + 'static>(self, sender: &Sender<T>, message: T) -> Result<(), SendError<T>> {
        let (place, is_sender) = self.handle.place();
        // SAFETY: all types of Blood are one for `Any`, so this asks the channel. Nobody reads a message here, and a handle
        // has the same layout for each type of message: an enum of pointers.
        let is_it = is_sender
            && unsafe { (*place.cast::<Sender<()>>()).same_channel(&*(&raw const *sender).cast()) };
        assert!(is_it, "passed a sender that wasn't selected");
        // SAFETY: it is a sender of the same channel, so of the same type of message.
        self.operation.send(unsafe { &*place.cast::<Sender<T>>() }, message)
    }
    /// `send`, whose error gives the message back.
    ///
    /// By hand: value-in-error.
    pub fn send_back<T: Send + 'static>(self, sender: &Sender<T>, message: T) -> Option<T> {
        self.send(sender, message).err().map(|error| error.0)
    }
    pub fn recv<T: Send + 'static>(self, receiver: &Receiver<T>) -> Result<T, RecvError> {
        let (place, is_sender) = self.handle.place();
        // SAFETY: as in `send`. All channels of `never` are the same one, but nothing ever comes from them.
        let is_it = !is_sender
            && unsafe { (*place.cast::<Receiver<()>>()).same_channel(&*(&raw const *receiver).cast()) };
        assert!(is_it, "passed a receiver that wasn't selected");
        // SAFETY: it is a receiver of the same channel, so of the same type of message.
        self.operation.recv(unsafe { &*place.cast::<Receiver<T>>() })
    }
    pub fn recv_clock(self, clock: &Clock) -> Result<Instant, RecvError> {
        self.recv(clock)
    }
}
