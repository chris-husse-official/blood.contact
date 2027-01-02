//! Queries about types of Blood.

use crate::data::{self, Component, Resource, Value};
use crate::system::System;
use std::marker::PhantomData;
use upstream::ecs::component::ComponentId;
use upstream::ecs::query::QueryBuilder;
use upstream::ecs::world::{FilteredEntityMut, WorldId};
use upstream::prelude::{Entity, Query};

/// What one query asks for.
pub struct Terms {
    world: WorldId,
    read: Vec<ComponentId>,
    change: Vec<ComponentId>,
    with: Vec<ComponentId>,
    without: Vec<ComponentId>,
}

impl Terms {
    pub(crate) fn one(resource: Resource<()>, changes: bool) -> Terms {
        let (read, change) = if changes { (Vec::new(), vec![resource.id]) } else { (vec![resource.id], Vec::new()) };
        Terms { world: resource.world, read, change, with: Vec::new(), without: Vec::new() }
    }
    pub(crate) fn build(&self, builder: &mut QueryBuilder<'_, FilteredEntityMut<'static, 'static>>) {
        assert!(builder.world().id() == self.world, "a query about components of another world");
        self.read.iter().for_each(|id| { builder.ref_id(*id); });
        self.change.iter().for_each(|id| { builder.mut_id(*id); });
        self.with.iter().for_each(|id| { builder.with_id(*id); });
        self.without.iter().for_each(|id| { builder.without_id(*id); });
    }
}

/// The queries of a system while it runs.
#[cfg_attr(blood, blood::visible)]
pub struct Queries<'s> {
    system: u64,
    all: Vec<Query<'s, 's, FilteredEntityMut<'static, 'static>>>,
}

impl<'s> Queries<'s> {
    pub(crate) fn new(system: u64, all: Vec<Query<'s, 's, FilteredEntityMut<'static, 'static>>>) -> Self {
        Queries { system, all }
    }
    fn of(&mut self, place: Place) -> &mut Query<'s, 's, FilteredEntityMut<'static, 'static>> {
        assert!(place.system == self.system, "a query of another system");
        &mut self.all[place.index]
    }
}

/// Where a query is: the components behind it are those that its system was told of, in the world of the system.
#[derive(Clone, Copy)]
struct Place {
    system: u64,
    index: usize,
}

fn add(system: &mut System, terms: Terms) -> Place {
    // Two terms of one query do not stand in each other's way for Bevy, and would lend the same value twice.
    let Terms { read, change, .. } = &terms;
    let twice = change.iter().enumerate().any(|(i, id)| read.contains(id) || change[i + 1..].contains(id));
    assert!(!twice, "a query that changes a component and asks for it once more");
    system.queries.push(terms);
    Place { system: system.number, index: system.queries.len() - 1 }
}

// SAFETY of all below: a query has the ids of its handles, in the world of these, and `add` has seen that none that is
// changed is there twice. So each pointer is one to the type of its handle, and no two are about one value.
macro_rules! lent {
    (read, $row:ident, $id:expr, $T:ident) => { unsafe { data::read::<$T>($row.get_by_id($id).expect("a part of the query")) } };
    (change, $row:ident, $id:expr, $T:ident) => { unsafe { data::change::<$T>($row.get_mut_by_id_unchecked($id).expect("a part of the query")) } };
}
macro_rules! borrow {
    (read, $T:ident) => { &$T };
    (change, $T:ident) => { &mut $T };
}

macro_rules! query {
    ($name:ident, $make:ident, $at:ident, $($part:ident: $T:ident $how:ident),+) => {
        pub struct $name<$($T),+> {
            place: Place,
            $($part: ComponentId,)+
            of: PhantomData<fn() -> ($($T,)+)>,
        }

        impl<$($T),+> Clone for $name<$($T),+> {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<$($T),+> Copy for $name<$($T),+> {}

        impl System {
            pub fn $make<$($T: Value),+>(&mut self, $($part: Component<$T>),+) -> $name<$($T),+> {
                let worlds = [$($part.world),+];
                let mut terms = Terms { world: worlds[0], read: Vec::new(), change: Vec::new(), with: Vec::new(), without: Vec::new() };
                $(terms.$how.push($part.id_in(worlds[0]));)+
                let place = add(self, terms);
                $name { place, $($part: $part.id,)+ of: PhantomData }
            }
        }

        impl<$($T: Value),+> $name<$($T),+> {
            /// `With<T>`
            pub fn with<W: Value>(self, system: &mut System, component: Component<W>) {
                let terms = self.terms(system, component);
                terms.with.push(component.id);
            }
            /// `Without<T>`
            pub fn without<W: Value>(self, system: &mut System, component: Component<W>) {
                let terms = self.terms(system, component);
                terms.without.push(component.id);
            }
            fn terms<W>(self, system: &mut System, component: Component<W>) -> &mut Terms {
                assert!(self.place.system == system.number, "a query of another system");
                let terms = &mut system.queries[self.place.index];
                component.id_in(terms.world);
                terms
            }
        }

        impl Queries<'_> {
            /// Calls the closure for each entity that the query finds.
            pub fn $make<$($T: Value),+>(&mut self, query: $name<$($T),+>, mut run: impl FnMut(Entity, $(borrow!($how, $T)),+)) {
                for row in self.of(query.place).iter_mut() {
                    run(row.id(), $(lent!($how, row, query.$part, $T)),+);
                }
            }
            /// The same for one entity. Whether the query finds it.
            pub fn $at<$($T: Value),+>(&mut self, query: $name<$($T),+>, entity: Entity, run: impl FnOnce($(borrow!($how, $T)),+)) -> bool {
                match self.of(query.place).get_mut(entity) {
                    Ok(row) => { run($(lent!($how, row, query.$part, $T)),+); true }
                    Err(_) => false,
                }
            }
        }
    };
}

/// `query.iter()` of a query that changes its first component.
macro_rules! look {
    ($name:ident, $look:ident, $($part:ident: $T:ident),+) => {
        impl Queries<'_> {
            /// Only looks at what the query finds, so nothing counts as changed.
            pub fn $look<$($T: Value),+>(&self, query: $name<$($T),+>, mut run: impl FnMut(Entity, $(&$T),+)) {
                assert!(query.place.system == self.system, "a query of another system");
                for row in self.all[query.place.index].iter() {
                    run(row.id(), $(lent!(read, row, query.$part, $T)),+);
                }
            }
        }
    };
}

query!(Query1, query1, query1_at, a: A read);
query!(Query2, query2, query2_at, a: A read, b: B read);
query!(Query3, query3, query3_at, a: A read, b: B read, c: C read);
query!(Change1, change1, change1_at, a: A change);
query!(Change2, change2, change2_at, a: A change, b: B read);
query!(Change3, change3, change3_at, a: A change, b: B read, c: C read);
query!(ChangeBoth, change_both, change_both_at, a: A change, b: B change);

look!(Change1, look1, a: A);
look!(Change2, look2, a: A, b: B);
look!(Change3, look3, a: A, b: B, c: C);
look!(ChangeBoth, look_both, a: A, b: B);
