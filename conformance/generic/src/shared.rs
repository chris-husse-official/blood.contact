//! A map that several threads change at once, and one that gives out its keys.

use dashmap::mapref;
use std::hash::Hash;

#[cfg_attr(blood, blood::expose)]
pub type Shared<K: Hash + Eq, V> = dashmap::DashMap<K, V>;

/// A value that nobody changes while someone has this.
#[cfg_attr(blood, blood::expose)]
pub type Held<'a, K: Hash + Eq, V> = mapref::one::Ref<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub type HeldMut<'a, K: Hash + Eq, V> = mapref::one::RefMut<'a, K, V>;

#[cfg_attr(blood, blood::expose)]
pub use slotmap::DefaultKey as Slot;

#[cfg_attr(blood, blood::expose)]
pub type Slots<V> = slotmap::SlotMap<Slot, V>;

#[cfg_attr(blood, blood::expose)]
pub type EachSlot<'a, V> = slotmap::basic::Iter<'a, Slot, V>;
