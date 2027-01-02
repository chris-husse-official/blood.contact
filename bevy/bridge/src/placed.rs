//! Queries with a component of Bevy's in the first place, each under a name of its own. Blood gets a copy of it, which goes
//! back after the closure if that may change it.
//!
//! By hand: copy-changed. What needs no copy is picked in the mark of [`System`](crate::System).

use crate::data::Value;
use crate::query::{Change1, Change2, Change3, ChangeBoth, Queries, Query1, Query2, Query3};
use crate::transform::Transform;
use upstream::prelude::{Entity, GlobalTransform, Transform as Theirs};

impl Queries<'_> {
    pub fn query1_transform(&mut self, query: Query1<Theirs>, mut run: impl FnMut(Entity, &Transform)) {
        self.query1(query, |id, at| run(id, &Transform::from(at)));
    }
    pub fn query1_transform_at(&mut self, query: Query1<Theirs>, entity: Entity, run: impl FnOnce(&Transform)) -> bool {
        self.query1_at(query, entity, |at| run(&Transform::from(at)))
    }
}

impl Queries<'_> {
    pub fn query2_transform<B: Value>(&mut self, query: Query2<Theirs, B>, mut run: impl FnMut(Entity, &Transform, &B)) {
        self.query2(query, |id, at, b| run(id, &Transform::from(at), b));
    }
    pub fn query2_transform_at<B: Value>(&mut self, query: Query2<Theirs, B>, entity: Entity, run: impl FnOnce(&Transform, &B)) -> bool {
        self.query2_at(query, entity, |at, b| run(&Transform::from(at), b))
    }
}

impl Queries<'_> {
    pub fn query3_transform<B: Value, C: Value>(&mut self, query: Query3<Theirs, B, C>, mut run: impl FnMut(Entity, &Transform, &B, &C)) {
        self.query3(query, |id, at, b, c| run(id, &Transform::from(at), b, c));
    }
    pub fn query3_transform_at<B: Value, C: Value>(&mut self, query: Query3<Theirs, B, C>, entity: Entity, run: impl FnOnce(&Transform, &B, &C)) -> bool {
        self.query3_at(query, entity, |at, b, c| run(&Transform::from(at), b, c))
    }
}

impl Queries<'_> {
    pub fn change1_transform(&mut self, query: Change1<Theirs>, mut run: impl FnMut(Entity, &mut Transform)) {
        self.change1(query, |id, at| { let mut own = Transform::from(&*at); run(id, &mut own); *at = own.into(); });
    }
    pub fn change1_transform_at(&mut self, query: Change1<Theirs>, entity: Entity, run: impl FnOnce(&mut Transform)) -> bool {
        self.change1_at(query, entity, |at| { let mut own = Transform::from(&*at); run(&mut own); *at = own.into(); })
    }
    pub fn look1_transform(&self, query: Change1<Theirs>, mut run: impl FnMut(Entity, &Transform)) {
        self.look1(query, |id, at| run(id, &Transform::from(at)));
    }
}

impl Queries<'_> {
    pub fn change2_transform<B: Value>(&mut self, query: Change2<Theirs, B>, mut run: impl FnMut(Entity, &mut Transform, &B)) {
        self.change2(query, |id, at, b| { let mut own = Transform::from(&*at); run(id, &mut own, b); *at = own.into(); });
    }
    pub fn change2_transform_at<B: Value>(&mut self, query: Change2<Theirs, B>, entity: Entity, run: impl FnOnce(&mut Transform, &B)) -> bool {
        self.change2_at(query, entity, |at, b| { let mut own = Transform::from(&*at); run(&mut own, b); *at = own.into(); })
    }
    pub fn look2_transform<B: Value>(&self, query: Change2<Theirs, B>, mut run: impl FnMut(Entity, &Transform, &B)) {
        self.look2(query, |id, at, b| run(id, &Transform::from(at), b));
    }
}

impl Queries<'_> {
    pub fn change3_transform<B: Value, C: Value>(&mut self, query: Change3<Theirs, B, C>, mut run: impl FnMut(Entity, &mut Transform, &B, &C)) {
        self.change3(query, |id, at, b, c| { let mut own = Transform::from(&*at); run(id, &mut own, b, c); *at = own.into(); });
    }
    pub fn change3_transform_at<B: Value, C: Value>(&mut self, query: Change3<Theirs, B, C>, entity: Entity, run: impl FnOnce(&mut Transform, &B, &C)) -> bool {
        self.change3_at(query, entity, |at, b, c| { let mut own = Transform::from(&*at); run(&mut own, b, c); *at = own.into(); })
    }
    pub fn look3_transform<B: Value, C: Value>(&self, query: Change3<Theirs, B, C>, mut run: impl FnMut(Entity, &Transform, &B, &C)) {
        self.look3(query, |id, at, b, c| run(id, &Transform::from(at), b, c));
    }
}

impl Queries<'_> {
    pub fn change_both_transform<B: Value>(&mut self, query: ChangeBoth<Theirs, B>, mut run: impl FnMut(Entity, &mut Transform, &mut B)) {
        self.change_both(query, |id, at, b| { let mut own = Transform::from(&*at); run(id, &mut own, b); *at = own.into(); });
    }
    pub fn change_both_transform_at<B: Value>(&mut self, query: ChangeBoth<Theirs, B>, entity: Entity, run: impl FnOnce(&mut Transform, &mut B)) -> bool {
        self.change_both_at(query, entity, |at, b| { let mut own = Transform::from(&*at); run(&mut own, b); *at = own.into(); })
    }
    pub fn look_both_transform<B: Value>(&self, query: ChangeBoth<Theirs, B>, mut run: impl FnMut(Entity, &Transform, &B)) {
        self.look_both(query, |id, at, b| run(id, &Transform::from(at), b));
    }
}

impl Queries<'_> {
    pub fn query1_global_transform(&mut self, query: Query1<GlobalTransform>, mut run: impl FnMut(Entity, &Transform)) {
        self.query1(query, |id, at| run(id, &Transform::from(&at.compute_transform())));
    }
    pub fn query1_global_transform_at(&mut self, query: Query1<GlobalTransform>, entity: Entity, run: impl FnOnce(&Transform)) -> bool {
        self.query1_at(query, entity, |at| run(&Transform::from(&at.compute_transform())))
    }
}

impl Queries<'_> {
    pub fn query2_global_transform<B: Value>(&mut self, query: Query2<GlobalTransform, B>, mut run: impl FnMut(Entity, &Transform, &B)) {
        self.query2(query, |id, at, b| run(id, &Transform::from(&at.compute_transform()), b));
    }
    pub fn query2_global_transform_at<B: Value>(&mut self, query: Query2<GlobalTransform, B>, entity: Entity, run: impl FnOnce(&Transform, &B)) -> bool {
        self.query2_at(query, entity, |at, b| run(&Transform::from(&at.compute_transform()), b))
    }
}
