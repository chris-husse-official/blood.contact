//! Where an entity is: `Transform`, which Bevy itself has, in one query with types of Blood.

use crate::data::Component;
use upstream::ecs::hierarchy::ChildOf;
use upstream::ecs::world::EntityWorldMut;
use upstream::math::{Quat as Rotation, Vec3};
use upstream::prelude::{App, Entity, EntityCommands, GlobalTransform, Transform as Theirs, TransformPlugin, World};

/// `Quat`, as plain numbers.
///
/// By hand: copy-changed. What Rust lends can be changed in Blood if Blood sees all of it, and a `Quat` is one word
/// of the processor.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub fn identity() -> Quat {
        Rotation::IDENTITY.into()
    }
    pub fn from_rotation_x(angle: f32) -> Quat {
        Rotation::from_rotation_x(angle).into()
    }
    pub fn from_rotation_y(angle: f32) -> Quat {
        Rotation::from_rotation_y(angle).into()
    }
    pub fn from_rotation_z(angle: f32) -> Quat {
        Rotation::from_rotation_z(angle).into()
    }
    /// `self * other`
    pub fn mul_quat(self, other: Quat) -> Quat {
        Rotation::from(self).mul_quat(other.into()).into()
    }
    /// `self * v`
    pub fn mul_vec3(self, v: Vec3) -> Vec3 {
        Rotation::from(self).mul_vec3(v)
    }
}

impl From<Rotation> for Quat {
    fn from(of: Rotation) -> Quat {
        let [x, y, z, w] = of.to_array();
        Quat { x, y, z, w }
    }
}

impl From<Quat> for Rotation {
    fn from(of: Quat) -> Rotation {
        Rotation::from_xyzw(of.x, of.y, of.z, of.w)
    }
}

/// `Transform` with its fields, as in Rust: `t.translation.x += 1.0`.
///
/// By hand: copy-changed.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Transform {
    pub fn identity() -> Transform {
        (&Theirs::IDENTITY).into()
    }
    pub fn from_xyz(x: f32, y: f32, z: f32) -> Transform {
        (&Theirs::from_xyz(x, y, z)).into()
    }
}

impl From<&Theirs> for Transform {
    fn from(of: &Theirs) -> Transform {
        Transform { translation: of.translation, rotation: of.rotation.into(), scale: of.scale }
    }
}

impl From<Transform> for Theirs {
    fn from(of: Transform) -> Theirs {
        Theirs { translation: of.translation, rotation: of.rotation.into(), scale: of.scale }
    }
}

/// By hand: crate-traits.
pub trait Places {
    /// The handle for `Transform`, which needs no name of its own.
    fn transform(&mut self) -> Component<Theirs>;
    /// The one for `GlobalTransform`, which Bevy makes of the `Transform`s of an entity and of those it belongs to.
    fn global_transform(&mut self) -> Component<GlobalTransform>;
    fn add_transform_plugin(&mut self);
}

impl Places for App {
    fn transform(&mut self) -> Component<Theirs> {
        Component::of_bevy(self.world_mut())
    }
    fn global_transform(&mut self) -> Component<GlobalTransform> {
        Component::of_bevy(self.world_mut())
    }
    fn add_transform_plugin(&mut self) {
        self.add_plugins(TransformPlugin);
    }
}

/// What an entity has from Bevy. By hand: crate-traits.
pub trait Place {
    fn put_transform(&mut self, transform: Transform);
    /// `ChildOf`
    fn belong_to(&mut self, parent: Entity);
}

impl Place for EntityWorldMut<'_> {
    fn put_transform(&mut self, transform: Transform) {
        self.insert(Theirs::from(transform));
    }
    fn belong_to(&mut self, parent: Entity) {
        self.insert(ChildOf(parent));
    }
}

impl Place for EntityCommands<'_> {
    fn put_transform(&mut self, transform: Transform) {
        self.insert(Theirs::from(transform));
    }
    fn belong_to(&mut self, parent: Entity) {
        self.insert(ChildOf(parent));
    }
}

/// `world.get::<Transform>(entity)` and its like. By hand: copy-changed (it gives `Transform` of this crate).
pub trait Placed {
    fn read_transform(&self, entity: Entity) -> Option<Transform>;
    fn read_global_transform(&self, entity: Entity) -> Option<Transform>;
    /// Whether the entity had one.
    fn set_transform(&mut self, entity: Entity, to: Transform) -> bool;
}

impl Placed for World {
    fn read_transform(&self, entity: Entity) -> Option<Transform> {
        self.get::<Theirs>(entity).map(Into::into)
    }
    fn read_global_transform(&self, entity: Entity) -> Option<Transform> {
        self.get::<GlobalTransform>(entity).map(|global| (&global.compute_transform()).into())
    }
    fn set_transform(&mut self, entity: Entity, to: Transform) -> bool {
        self.get_mut::<Theirs>(entity).map(|mut transform| *transform = to.into()).is_some()
    }
}
