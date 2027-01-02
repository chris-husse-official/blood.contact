//! Entities that get values of Blood.

use crate::data::{self, Component, Value};
use upstream::ecs::world::EntityWorldMut;
use upstream::prelude::EntityCommands;

/// `insert` and `remove` with types of Blood: at once for an `EntityWorldMut`, and for `EntityCommands` when the system
/// has run.
///
/// By hand: crate-traits.
pub trait EntityIn {
    fn put<T: Value>(&mut self, component: Component<T>, value: T);
    fn take_off<T: Value>(&mut self, component: Component<T>);
}

impl EntityIn for EntityWorldMut<'_> {
    fn put<T: Value>(&mut self, component: Component<T>, value: T) {
        data::insert(self, component, value);
    }
    fn take_off<T: Value>(&mut self, component: Component<T>) {
        let id = component.id_in(self.world().id());
        self.remove_by_id(id);
    }
}

impl EntityIn for EntityCommands<'_> {
    fn put<T: Value>(&mut self, component: Component<T>, value: T) {
        self.queue(move |mut entity: EntityWorldMut| data::insert(&mut entity, component, value));
    }
    fn take_off<T: Value>(&mut self, component: Component<T>) {
        self.queue(move |mut entity: EntityWorldMut| entity.take_off(component));
    }
}
