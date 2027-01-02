//! Functions of Blood as systems.

use crate::data::{self, Resource, Value};
use crate::query::{Queries, Terms};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use upstream::app::{First, FixedUpdate, Last, PostStartup, PostUpdate, PreStartup, PreUpdate, Startup, Update};
use upstream::ecs::component::ComponentId;
use upstream::ecs::query::QueryBuilder;
use upstream::ecs::schedule::ScheduleConfigs;
use upstream::ecs::system::{ParamBuilder, QueryParamBuilder, ScheduleSystem, SystemParamBuilder, SystemState};
use upstream::ecs::world::{FilteredEntityMut, WorldId};
/// For the mark of [`System`].
pub(crate) use upstream::prelude::{GlobalTransform, Transform};
use upstream::prelude::{App, Commands, IntoScheduleConfigs, IntoSystem, Query, Res, SystemSet, Time, World};

/// The schedules that an `App` has.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum When {
    PreStartup,
    Startup,
    PostStartup,
    First,
    PreUpdate,
    FixedUpdate,
    Update,
    PostUpdate,
    Last,
}

/// Every system is in the set with its name, so others can be ordered by that.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Named(String);

/// What a system reads and changes, as its parameters say it in Rust, and when it runs.
///
/// By hand: crate-traits. In Rust, `IntoSystem` reads it from the types of a function, as `App::add_systems` does here for types of
/// Rust. A `Query` of a type of Blood needs a `Component` that is one.
#[cfg_attr(blood, blood::visible(with = [
    query1(A = _), query1(A = Transform), query1(A = GlobalTransform),
    query2(A = _), query2(A = Transform), query2(A = GlobalTransform),
    query3(A = _), query3(A = Transform),
    change1(A = _), change1(A = Transform),
    change2(A = _), change2(A = Transform),
    change3(A = _), change3(A = Transform),
    change_both(A = _), change_both(A = Transform),
]))]
pub struct System {
    /// Its queries hold for this system alone.
    pub(crate) number: u64,
    name: String,
    pub(crate) queries: Vec<Terms>,
    resources: Vec<(data::Resource<()>, bool)>,
    pub(crate) readers: usize,
    before: Vec<String>,
    after: Vec<String>,
    sets: Vec<String>,
}

impl System {
    pub fn new(name: &str) -> System {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        System {
            number: NUMBER.fetch_add(1, Relaxed),
            name: name.to_owned(),
            queries: Vec::new(),
            resources: Vec::new(),
            readers: 0,
            before: Vec::new(),
            after: Vec::new(),
            sets: Vec::new(),
        }
    }
    /// `Res<T>`
    pub fn reads<T: Value>(&mut self, resource: Resource<T>) {
        self.resources.push((resource.without_type(), false));
    }
    /// `ResMut<T>`
    pub fn changes<T: Value>(&mut self, resource: Resource<T>) {
        self.resources.push((resource.without_type(), true));
    }
    /// A system or a set with this name.
    pub fn before(&mut self, name: &str) {
        self.before.push(name.to_owned());
    }
    pub fn after(&mut self, name: &str) {
        self.after.push(name.to_owned());
    }
    pub fn in_set(&mut self, name: &str) {
        self.sets.push(name.to_owned());
    }
}

/// The resources that a system has named, and the time.
#[cfg_attr(blood, blood::visible)]
pub struct Resources<'s> {
    pub(crate) system: u64,
    /// The number of the next message for each reader.
    pub(crate) seen: &'s mut [usize],
    world: WorldId,
    /// A resource is a component that one entity has.
    all: Vec<(ComponentId, Query<'s, 's, Row>)>,
    time: Option<Res<'s, Time>>,
}

impl Resources<'_> {
    /// Nothing if it was removed. Panics if the system does not say that it reads it.
    pub fn get<T: Value>(&self, resource: Resource<T>) -> Option<&T> {
        let id = resource.id_in(self.world);
        let (_, query) = self.all.iter().find(|(of, _)| *of == id).expect("a resource that `system.reads(..)` names");
        // SAFETY: the id is of this world, and stands for `T`.
        Some(unsafe { data::read(query.iter().next()?.get_by_id(id)?) })
    }
    /// Panics if the system does not say that it changes it.
    pub fn get_mut<T: Value>(&mut self, resource: Resource<T>) -> Option<&mut T> {
        let id = resource.id_in(self.world);
        let (_, query) = self.all.iter_mut().find(|(of, _)| *of == id).expect("a resource that `system.changes(..)` names");
        let row = query.iter_mut().next()?;
        assert!(row.access().has_write(id), "a resource that `system.reads(..)` names, and not `system.changes(..)`");
        // SAFETY: as above.
        Some(unsafe { data::change(row.into_mut_by_id(id)?) })
    }
    /// `Res<Time>`, if the app has it.
    pub fn time(&self) -> Option<&Time> {
        self.time.as_deref()
    }
}

type Row = FilteredEntityMut<'static, 'static>;
pub(crate) type Run = Box<dyn FnMut(&mut Queries<'_>, &mut Resources<'_>, &mut Commands<'_, '_>) + Send + Sync>;

pub(crate) fn add(app: &mut App, when: When, system: System, mut run: Run) {
    let System { number, name, queries, resources, readers, before, after, sets } = system;
    let mut seen = vec![0; readers];
    let world = app.world_mut();
    let id = world.id();
    let ids: Vec<_> = resources.iter().map(|(resource, _)| resource.id_in(id)).collect();
    let about = |terms: Terms| QueryParamBuilder::new(move |builder: &mut QueryBuilder<Row>| terms.build(builder));
    let queries: Vec<_> = queries.into_iter().map(about).collect();
    let resources: Vec<_> = resources.into_iter().map(|(resource, changes)| about(Terms::one(resource, changes))).collect();
    let state: SystemState<(Vec<Query<Row>>, Vec<Query<Row>>, Option<Res<Time>>, Commands)> =
        (queries, resources, ParamBuilder, ParamBuilder).build_state(world);
    let built = state
        .build_system(move |queries: Vec<Query<Row>>, resources: Vec<Query<Row>>, time: Option<Res<Time>>, mut commands: Commands| {
            let mut resources = Resources { system: number, seen: &mut seen, world: id, all: ids.iter().copied().zip(resources).collect(), time };
            run(&mut Queries::new(number, queries), &mut resources, &mut commands);
        })
        .with_name(name.clone());
    let mut all = built.in_set(Named(name));
    for other in before {
        all = all.before(Named(other));
    }
    for other in after {
        all = all.after(Named(other));
    }
    for set in sets {
        all = all.in_set(Named(set));
    }
    schedule(app, when, all);
}

pub(crate) fn add_for_world(app: &mut App, when: When, name: &str, mut run: Box<dyn FnMut(&mut World) + Send + Sync>) {
    let system = IntoSystem::into_system(move |world: &mut World| run(world));
    schedule(app, when, system.in_set(Named(name.to_owned())));
}

fn schedule(app: &mut App, when: When, systems: ScheduleConfigs<ScheduleSystem>) {
    match when {
        When::PreStartup => app.add_systems(PreStartup, systems),
        When::Startup => app.add_systems(Startup, systems),
        When::PostStartup => app.add_systems(PostStartup, systems),
        When::First => app.add_systems(First, systems),
        When::PreUpdate => app.add_systems(PreUpdate, systems),
        When::FixedUpdate => app.add_systems(FixedUpdate, systems),
        When::Update => app.add_systems(Update, systems),
        When::PostUpdate => app.add_systems(PostUpdate, systems),
        When::Last => app.add_systems(Last, systems),
    };
}
