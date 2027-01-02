//! Bevy for Blood: its ECS and its `App`, without a window.
//!
//! A type of Blood has no `TypeId` of its own in Rust, and Bevy finds components and resources by that. So a program
//! names each of its types once, `app.component<Position>("Position")`, and says with the [`Component`] that it gets
//! which one it means. Bevy has all it needs for that: components by layout and queries that are built at run time.

pub mod commands;
pub mod data;
pub mod message;
mod placed;
pub mod query;
pub mod system;
pub mod transform;

pub use commands::EntityIn;
pub use data::{AppIn, WorldIn};
pub use transform::{Place, Placed, Places, Quat, Transform};

use upstream::prelude as bevy;

#[cfg_attr(blood, blood::expose(traits = [AppIn, Places], methods = [
    new, empty, update, run, finish, cleanup, should_exit, world, world_mut,
    component, resource, message, add_minimal_plugins, step_by, add_system, add_world_system, exit_after,
    transform, global_transform, add_transform_plugin,
], with = [
    add_systems(schedule = Update, M = (IsFunctionSystem, fn(Time))),
    add_systems(schedule = Update, M = (IsFunctionSystem, fn(Commands))),
    add_systems(schedule = Update, M = (IsFunctionSystem, fn(Time, Commands))),
]))]
pub use bevy::App;
#[cfg_attr(blood, blood::expose)]
pub use bevy::AppExit;
#[cfg_attr(blood, blood::expose(traits = [WorldIn, Placed], methods = [
    new, spawn_empty, despawn, flush, clear_entities, clear_trackers,
    component_of, add_resource, read, change, read_resource, change_resource, end_resource, entity_of, count,
    read_transform, read_global_transform, set_transform,
]))]
pub use bevy::World;
#[cfg_attr(blood, blood::expose)]
pub use bevy::Entity;
#[cfg_attr(blood, blood::expose(traits = [EntityIn, Place]))]
pub use upstream::ecs::world::EntityWorldMut;
#[cfg_attr(blood, blood::expose)]
pub use bevy::Commands;
#[cfg_attr(blood, blood::expose(traits = [EntityIn, Place]))]
pub use bevy::EntityCommands;

/// `Time`, which each system can read: `resources.time()`.
#[cfg_attr(blood, blood::expose)]
pub type Clock = bevy::Time;

/// `Res<Time>`, as a system of Bevy's own form gets it.
#[cfg_attr(blood, blood::expose(traits = [Deref]))]
pub type Time<'w> = bevy::Res<'w, bevy::Time>;
#[cfg_attr(blood, blood::expose)]
pub use upstream::app::Update;
pub use upstream::ecs::system::IsFunctionSystem;
use std::ops::Deref;

/// A type of Blood that entities have.
#[cfg_attr(blood, blood::expose)]
pub type Component<T> = data::Component<T>;
/// A type of Blood that a world has one value of.
#[cfg_attr(blood, blood::expose)]
pub type Resource<T> = data::Resource<T>;

/// A type of Blood that systems send to each other.
#[cfg_attr(blood, blood::expose)]
pub type Message<T> = message::Message<T>;
#[cfg_attr(blood, blood::expose)]
pub type Reader<T> = message::Reader<T>;

pub use system::System;
pub use system::When;
pub use query::Queries;
pub use system::Resources;

/// `Query<&A>`
#[cfg_attr(blood, blood::expose)]
pub type Query1<A> = query::Query1<A>;
/// `Query<(&A, &B)>`
#[cfg_attr(blood, blood::expose)]
pub type Query2<A, B> = query::Query2<A, B>;
/// `Query<(&A, &B, &C)>`
#[cfg_attr(blood, blood::expose)]
pub type Query3<A, B, C> = query::Query3<A, B, C>;
/// `Query<&mut A>`
#[cfg_attr(blood, blood::expose)]
pub type Change1<A> = query::Change1<A>;
/// `Query<(&mut A, &B)>`
#[cfg_attr(blood, blood::expose)]
pub type Change2<A, B> = query::Change2<A, B>;
/// `Query<(&mut A, &B, &C)>`
#[cfg_attr(blood, blood::expose)]
pub type Change3<A, B, C> = query::Change3<A, B, C>;
/// `Query<(&mut A, &mut B)>`
#[cfg_attr(blood, blood::expose)]
pub type ChangeBoth<A, B> = query::ChangeBoth<A, B>;

/// Three numbers. Crosses by value.
#[cfg_attr(blood, blood::expose(data, methods = [length, distance, normalize_or_zero, dot, cross, lerp]))]
pub use bevy::Vec3;

/// What stands for `Transform`, and queries with it in the first place: in Rust only the type of a parameter.
#[cfg_attr(blood, blood::expose)]
pub type TransformComponent = data::Component<bevy::Transform>;
#[cfg_attr(blood, blood::expose)]
pub type GlobalTransformComponent = data::Component<bevy::GlobalTransform>;
#[cfg_attr(blood, blood::expose)]
pub type TransformQuery1 = query::Query1<bevy::Transform>;
#[cfg_attr(blood, blood::expose)]
pub type TransformQuery2<B> = query::Query2<bevy::Transform, B>;
#[cfg_attr(blood, blood::expose)]
pub type TransformQuery3<B, C> = query::Query3<bevy::Transform, B, C>;
#[cfg_attr(blood, blood::expose)]
pub type TransformChange1 = query::Change1<bevy::Transform>;
#[cfg_attr(blood, blood::expose)]
pub type TransformChange2<B> = query::Change2<bevy::Transform, B>;
#[cfg_attr(blood, blood::expose)]
pub type TransformChange3<B, C> = query::Change3<bevy::Transform, B, C>;
#[cfg_attr(blood, blood::expose)]
pub type TransformChangeBoth<B> = query::ChangeBoth<bevy::Transform, B>;
#[cfg_attr(blood, blood::expose)]
pub type GlobalTransformQuery1 = query::Query1<bevy::GlobalTransform>;
#[cfg_attr(blood, blood::expose)]
pub type GlobalTransformQuery2<B> = query::Query2<bevy::GlobalTransform, B>;
