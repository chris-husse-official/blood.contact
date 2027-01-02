//! A closure whose parameters are only in a marker of its trait, with an `impl` for each number of them, as the systems of a game
//! engine have it: the mark says what the closure gets.

/// Something a system gets, which may borrow from the plant.
pub trait Need {
    type Item<'w>;
    fn of(plant: &Plant) -> Self::Item<'_>;
}

/// A reading of its own.
#[cfg_attr(blood, blood::visible)]
pub struct PlantNote(String);

impl PlantNote {
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl Need for PlantNote {
    type Item<'w> = PlantNote;
    fn of(plant: &Plant) -> PlantNote {
        PlantNote(format!("{} at {}", plant.name, plant.heat))
    }
}

/// What lends from the plant for one run.
#[cfg_attr(blood, blood::visible)]
pub struct PlantGauge<'w>(&'w Plant);

impl<'w> PlantGauge<'w> {
    pub fn heat(&self) -> u64 {
        self.0.heat
    }
    pub fn name(&self) -> &'w str {
        &self.0.name
    }
}

impl Need for PlantGauge<'_> {
    type Item<'w> = PlantGauge<'w>;
    fn of(plant: &Plant) -> PlantGauge<'_> {
        PlantGauge(plant)
    }
}

/// Says by which `impl` something is a system.
pub struct IsCalled;

/// What the plant runs. `M` is how it is called.
pub trait IntoSystem<M> {
    fn into_system(self) -> Box<dyn FnMut(&Plant) -> u64 + Send>;
}

/// How a closure with such parameters is called.
pub trait Called<M>: Send + 'static {
    type Out;
    fn call(&mut self, plant: &Plant) -> Self::Out;
}

impl<F: Called<M, Out: Into<u64>>, M> IntoSystem<(IsCalled, M)> for F {
    fn into_system(mut self) -> Box<dyn FnMut(&Plant) -> u64 + Send> {
        Box::new(move |plant| self.call(plant).into())
    }
}

impl<F, O> Called<fn() -> O> for F
where
    F: FnMut() -> O + Send + 'static,
{
    type Out = O;
    fn call(&mut self, _: &Plant) -> O {
        self()
    }
}

impl<F, A: Need, O> Called<fn(A) -> O> for F
where
    F: Send + 'static,
    for<'a> &'a mut F: FnMut(A) -> O + FnMut(A::Item<'_>) -> O,
{
    type Out = O;
    fn call(&mut self, plant: &Plant) -> O {
        fn inner<A, O>(mut f: impl FnMut(A) -> O, a: A) -> O {
            f(a)
        }
        inner(self, A::of(plant))
    }
}

impl<F, A: Need, B: Need, O> Called<fn(A, B) -> O> for F
where
    F: Send + 'static,
    for<'a> &'a mut F: FnMut(A, B) -> O + FnMut(A::Item<'_>, B::Item<'_>) -> O,
{
    type Out = O;
    fn call(&mut self, plant: &Plant) -> O {
        fn inner<A, B, O>(mut f: impl FnMut(A, B) -> O, a: A, b: B) -> O {
            f(a, b)
        }
        inner(self, A::of(plant), B::of(plant))
    }
}

#[cfg_attr(blood, blood::visible(with = [
    add(M = (IsCalled, fn() -> u32)),
    add(M = (IsCalled, fn(PlantGauge) -> u64)),
    add(M = (IsCalled, fn(PlantGauge, PlantNote) -> u64)),
]))]
pub struct Plant {
    name: String,
    heat: u64,
    systems: Vec<Box<dyn FnMut(&Plant) -> u64 + Send>>,
}

impl Plant {
    pub fn new(name: &str) -> Plant {
        Plant { name: name.into(), heat: 0, systems: Vec::new() }
    }
    pub fn add<M>(&mut self, system: impl IntoSystem<M>) {
        self.systems.push(system.into_system());
    }
    /// Runs them all. Each heats the plant by what it gives.
    pub fn run(&mut self) -> u64 {
        let mut systems = std::mem::take(&mut self.systems);
        for system in &mut systems {
            self.heat += system(self);
        }
        self.systems = systems;
        self.heat
    }
}

/// The same without a layer between, and a borrow that the marker names.
pub trait Judge<M> {
    fn judge(self, text: &str) -> u32;
}

impl<F: FnMut(u32)> Judge<fn(u32)> for F {
    fn judge(mut self, text: &str) -> u32 {
        (0..text.len() as u32).for_each(&mut self);
        0
    }
}

impl<F: Fn(u32, &str) -> bool> Judge<fn(u32, &str) -> bool> for F {
    fn judge(self, text: &str) -> u32 {
        (0..).zip(text.split(' ')).filter(|(n, word)| self(*n, word)).count() as u32
    }
}

#[cfg_attr(blood, blood::visible(with = [judged(M = fn(u32)), judged(M = fn(u32, &str) -> bool)]))]
pub fn judged<M, J: Judge<M>>(text: &str, by: J) -> u32 {
    by.judge(text)
}
