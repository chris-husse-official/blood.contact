//! Types of Blood as components and resources.

use crate::system::{self, Resources, System, When};
use crate::message::{self, Message};
use crate::query::Queries;
use std::alloc::Layout;
use std::marker::PhantomData;
use std::time::Duration;
use upstream::MinimalPlugins;
use upstream::ecs::change_detection::{MaybeLocation, MutUntyped};
use upstream::ecs::component::{Component as IsComponent, ComponentCloneBehavior, ComponentDescriptor, ComponentId, StorageType};
use upstream::ecs::query::QueryBuilder;
use upstream::ecs::resource::IsResource;
use upstream::ecs::world::{EntityWorldMut, FilteredEntityRef, WorldId};
use upstream::prelude::{App, AppExit, Commands, Entity, World};
use upstream::ptr::{OwningPtr, Ptr};
use upstream::time::TimeUpdateStrategy;

/// What Rust asks of every component.
pub trait Value: Send + Sync + 'static {}
impl<T: Send + Sync + 'static> Value for T {}

macro_rules! handle {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub struct $name<T> {
            pub(crate) id: ComponentId,
            pub(crate) world: WorldId,
            of: PhantomData<fn() -> T>,
        }

        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<T> Copy for $name<T> {}

        impl<T> $name<T> {
            /// The id for that world alone: in another one it belongs to some other type.
            #[track_caller]
            pub(crate) fn id_in(&self, world: WorldId) -> ComponentId {
                assert!(self.world == world, concat!("a `", stringify!($name), "` of another world"));
                self.id
            }
        }
    };
}

handle! {
    /// Says which type a component has. One of Blood comes from [`describe`] alone, one of Bevy from [`Component::of_bevy`], so what is behind its `id` is always a `T`.
    Component
}
impl<T: IsComponent> Component<T> {
    /// The handle for a component that Rust has: always the same, as Bevy finds it by its type.
    pub(crate) fn of_bevy(world: &mut World) -> Self {
        Component { id: world.register_component::<T>(), world: world.id(), of: PhantomData }
    }
}

handle! {
    /// The same for a resource.
    Resource
}

impl<T> Resource<T> {
    pub(crate) fn without_type(self) -> Resource<()> {
        Resource { id: self.id, world: self.world, of: PhantomData }
    }
}

/// A new component for each call, also for the same `T`.
///
/// By hand: crate-traits.
fn describe<T: Value>(world: &mut World, name: &str) -> ComponentId {
    unsafe fn end<T>(value: OwningPtr<'_>) {
        // SAFETY: Bevy calls it once for each value, and every value of this component is a `T`.
        unsafe { value.drop_as::<T>() }
    }
    // SAFETY: `end` fits the layout, `T` is `Send` and `Sync`, and there is no relationship.
    let descriptor = unsafe {
        ComponentDescriptor::new_with_layout(
            name.to_owned(),
            StorageType::Table,
            Layout::new::<T>(),
            std::mem::needs_drop::<T>().then_some(end::<T> as _),
            true,
            false,
            ComponentCloneBehavior::Ignore,
            None,
        )
    };
    world.register_component_with_descriptor(descriptor)
}

/// # Safety
/// The pointer is one to a component or resource with this handle's id, in this handle's world.
pub(crate) unsafe fn read<'w, T>(value: Ptr<'w>) -> &'w T {
    // SAFETY: what is behind the id is a `T`.
    unsafe { value.deref::<T>() }
}

/// Counts as a change, as Rust cannot see what Blood does with it.
///
/// # Safety
/// As for [`read`].
pub(crate) unsafe fn change<'w, T>(value: MutUntyped<'w>) -> &'w mut T {
    // SAFETY: as above.
    unsafe { value.with_type::<T>() }.into_inner()
}

pub(crate) fn insert<T: Value>(entity: &mut EntityWorldMut<'_>, component: Component<T>, value: T) {
    let id = component.id_in(entity.world().id());
    // SAFETY: the id is of this world, and stands for `T`.
    OwningPtr::make(value, |value| unsafe { entity.insert_by_id(id, value); });
}

/// `World` with types of Blood.
///
/// By hand: crate-traits.
pub trait WorldIn {
    fn component_of<T: Value>(&mut self, name: &str) -> Component<T>;
    /// A resource of its own for each call.
    fn add_resource<T: Value>(&mut self, name: &str, value: T) -> Resource<T>;
    fn read<T: Value>(&self, component: Component<T>, entity: Entity) -> Option<&T>;
    fn change<T: Value>(&mut self, component: Component<T>, entity: Entity) -> Option<&mut T>;
    fn read_resource<T: Value>(&self, resource: Resource<T>) -> Option<&T>;
    fn change_resource<T: Value>(&mut self, resource: Resource<T>) -> Option<&mut T>;
    /// Whether there was one.
    fn end_resource<T: Value>(&mut self, resource: Resource<T>) -> bool;
    /// The entity, to work on it.
    fn entity_of(&mut self, entity: Entity) -> Option<EntityWorldMut<'_>>;
    /// How many entities have it.
    fn count<T: Value>(&mut self, component: Component<T>) -> usize;
}

impl WorldIn for World {
    fn component_of<T: Value>(&mut self, name: &str) -> Component<T> {
        Component { id: describe::<T>(self, name), world: self.id(), of: PhantomData }
    }
    fn add_resource<T: Value>(&mut self, name: &str, value: T) -> Resource<T> {
        let id = describe::<T>(self, name);
        // What makes the entity one that Bevy finds the resource by.
        self.spawn(IsResource::new(id));
        // SAFETY: the id is new, of this world, and stands for `T`.
        OwningPtr::make(value, |value| unsafe { self.insert_resource_by_id(id, value, MaybeLocation::caller()) });
        Resource { id, world: self.id(), of: PhantomData }
    }
    fn read<T: Value>(&self, component: Component<T>, entity: Entity) -> Option<&T> {
        let value = self.get_by_id(entity, component.id_in(self.id()))?;
        // SAFETY: the id is the one of the handle, in its world.
        Some(unsafe { self::read(value) })
    }
    fn change<T: Value>(&mut self, component: Component<T>, entity: Entity) -> Option<&mut T> {
        let id = component.id_in(self.id());
        // SAFETY: as above.
        Some(unsafe { self::change(self.get_mut_by_id(entity, id)?) })
    }
    fn read_resource<T: Value>(&self, resource: Resource<T>) -> Option<&T> {
        // SAFETY: as above.
        Some(unsafe { self::read(self.get_resource_by_id(resource.id_in(self.id()))?) })
    }
    fn change_resource<T: Value>(&mut self, resource: Resource<T>) -> Option<&mut T> {
        let id = resource.id_in(self.id());
        // SAFETY: as above.
        Some(unsafe { self::change(self.get_resource_mut_by_id(id)?) })
    }
    fn end_resource<T: Value>(&mut self, resource: Resource<T>) -> bool {
        self.remove_resource_by_id(resource.id_in(self.id()))
    }
    fn entity_of(&mut self, entity: Entity) -> Option<EntityWorldMut<'_>> {
        self.get_entity_mut(entity).ok()
    }
    fn count<T: Value>(&mut self, component: Component<T>) -> usize {
        let id = component.id_in(self.id());
        let mut query = QueryBuilder::<FilteredEntityRef>::new(self).with_id(id).build();
        query.iter(self).count()
    }
}

/// `App` with types and functions of Blood.
///
/// By hand: crate-traits.
pub trait AppIn {
    fn component<T: Value>(&mut self, name: &str) -> Component<T>;
    /// `insert_resource`
    fn resource<T: Value>(&mut self, name: &str, value: T) -> Resource<T>;
    fn message<T: Value>(&mut self, name: &str) -> Message<T>;
    /// `add_plugins(MinimalPlugins)`: the time, the number of the frame, and what `run` does.
    fn add_minimal_plugins(&mut self);
    /// Each update takes that long for `Time`, whatever the clock says.
    fn step_by(&mut self, step: Duration);
    /// `add_systems`, for one.
    fn add_system(
        &mut self,
        when: When,
        system: System,
        run: impl FnMut(&mut Queries<'_>, &mut Resources<'_>, &mut Commands<'_, '_>) + Send + Sync + 'static,
    );
    /// A system with the whole world, `fn(&mut World)`. No other runs beside it.
    fn add_world_system(&mut self, when: When, name: &str, run: impl FnMut(&mut World) + Send + Sync + 'static);
    /// Ends `run` after so many updates.
    fn exit_after(&mut self, updates: u64);
}

impl AppIn for App {
    fn component<T: Value>(&mut self, name: &str) -> Component<T> {
        self.world_mut().component_of(name)
    }
    fn resource<T: Value>(&mut self, name: &str, value: T) -> Resource<T> {
        self.world_mut().add_resource(name, value)
    }
    fn message<T: Value>(&mut self, name: &str) -> Message<T> {
        message::add(self, name)
    }
    fn add_minimal_plugins(&mut self) {
        self.add_plugins(MinimalPlugins);
    }
    fn step_by(&mut self, step: Duration) {
        self.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    }
    fn add_system(
        &mut self,
        when: When,
        system: System,
        run: impl FnMut(&mut Queries<'_>, &mut Resources<'_>, &mut Commands<'_, '_>) + Send + Sync + 'static,
    ) {
        system::add(self, when, system, Box::new(run));
    }
    fn add_world_system(&mut self, when: When, name: &str, run: impl FnMut(&mut World) + Send + Sync + 'static) {
        system::add_for_world(self, when, name, Box::new(run));
    }
    fn exit_after(&mut self, updates: u64) {
        let mut left = updates;
        system::add_for_world(self, When::Last, "exit_after", Box::new(move |world| {
            left = left.saturating_sub(1);
            if left == 0 {
                world.write_message(AppExit::Success);
            }
        }));
    }
}
