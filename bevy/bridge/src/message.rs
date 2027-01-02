//! Messages that are values of Blood: each system that reads them sees each once, for two updates.

use crate::data::{Resource, Value, WorldIn};
use crate::system::{self, Resources, System, When};
use upstream::ecs::message::{Message as IsMessage, Messages};
use upstream::prelude::App;

/// A message with a value of Blood. Bevy asks a message for nothing else but that it is one.
pub struct Sent<T>(T);
impl<T: Value> IsMessage for Sent<T> {}

/// Which messages: Bevy keeps them in a resource.
pub struct Message<T: Value>(Resource<Messages<Sent<T>>>);

impl<T: Value> Clone for Message<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Value> Copy for Message<T> {}

/// One that reads them. What it has seen is a number that the system keeps, as a `Local` of Rust's does.
pub struct Reader<T: Value> {
    of: Message<T>,
    system: u64,
    index: usize,
}

impl<T: Value> Clone for Reader<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Value> Copy for Reader<T> {}

/// `App::add_message`. By hand: crate-traits.
pub(crate) fn add<T: Value>(app: &mut App, name: &str) -> Message<T> {
    let messages = app.world_mut().add_resource(name, Messages::<Sent<T>>::default());
    // Bevy has a list of all messages for that, by their `TypeId`s.
    system::add_for_world(app, When::First, &format!("{name}: update"), Box::new(move |world| {
        if let Some(messages) = world.change_resource(messages) {
            messages.update();
        }
    }));
    Message(messages)
}

impl System {
    /// `MessageWriter<T>`
    pub fn sends<T: Value>(&mut self, message: Message<T>) {
        self.changes(message.0);
    }
    /// `MessageReader<T>`: give it to the system with its state.
    pub fn receives<T: Value>(&mut self, message: Message<T>) -> Reader<T> {
        self.reads(message.0);
        self.readers += 1;
        Reader { of: message, system: self.number, index: self.readers - 1 }
    }
}

impl Resources<'_> {
    pub fn send<T: Value>(&mut self, message: Message<T>, value: T) {
        if let Some(messages) = self.get_mut(message.0) {
            messages.write(Sent(value));
        }
    }
    /// Calls the closure for each message that the reader has not seen. By hand: `MessageCursor` has a type parameter, and
    /// the system would have to keep one for each type of Blood.
    pub fn received<T: Value>(&mut self, reader: Reader<T>, mut run: impl FnMut(&T)) {
        assert!(reader.system == self.system, "a reader of another system");
        let Some(messages) = self.get(reader.of.0) else { return };
        let oldest = messages.oldest_message_count();
        let end = oldest + messages.len();
        for id in self.seen[reader.index].max(oldest)..end {
            if let Some((sent, _)) = messages.get_message(id) {
                run(&sent.0);
            }
        }
        self.seen[reader.index] = end;
    }
}
