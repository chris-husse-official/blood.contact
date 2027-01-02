//! A trait of a crate with a type and a constant in it, which types of Blood have by way of a trait with a parameter for the type.

use std::marker::PhantomData;

/// What a crate has: each type says what it makes of a text, and how much of it there can be.
pub trait Stage {
    type Out;
    const MOST: usize;
    fn run(&mut self, text: &str) -> Self::Out;
    fn merge(&self, a: Self::Out, b: Self::Out) -> Self::Out;
}

/// The crate's function for it.
fn run_all<S: Stage>(mut stage: S, texts: &[&str]) -> Option<S::Out> {
    let mut outs = Vec::new();
    for text in texts.iter().take(S::MOST) {
        outs.push(stage.run(text));
    }
    outs.into_iter().reduce(|a, b| stage.merge(a, b))
}

/// Holds a stage and what it has made.
pub struct Belt<S: Stage> {
    stage: S,
    last: Option<S::Out>,
}

/// By hand: the same trait for Blood. What is a type in the crate's is a parameter here.
#[cfg_attr(blood, blood::visible)]
pub trait StageWith<O> {
    fn run(&mut self, text: &str) -> Option<O>;
    fn merge(&self, a: O, b: O) -> O;
    fn empty(&self) -> O;
}

/// By hand: a stage of Blood's with the type that its trait has as a parameter.
pub struct ByParameter<S, O>(S, PhantomData<fn() -> O>);

impl<S: StageWith<O>, O> Stage for ByParameter<S, O> {
    type Out = O;
    const MOST: usize = 3;
    fn run(&mut self, text: &str) -> O {
        self.0.run(text).unwrap_or_else(|| self.0.empty())
    }
    fn merge(&self, a: O, b: O) -> O {
        self.0.merge(a, b)
    }
}

/// By hand: see [`ByParameter`].
#[cfg_attr(blood, blood::visible)]
pub fn run_stage<S: StageWith<O>, O>(stage: S, texts: &[&str]) -> Option<O> {
    run_all(ByParameter(stage, PhantomData), texts)
}

/// A type of the crate's with such a stage in it has both parameters in Blood.
#[cfg_attr(blood, blood::expose)]
pub type Conveyor<S: StageWith<O>, O> = Belt<ByParameter<S, O>>;

impl<S: StageWith<O>, O> Belt<ByParameter<S, O>> {
    pub fn with(stage: S) -> Self {
        Belt { stage: ByParameter(stage, PhantomData), last: None }
    }
}

impl<S: Stage> Belt<S> {
    /// What came before, if there was something.
    pub fn feed(&mut self, text: &str) -> Option<S::Out> {
        let new = self.stage.run(text);
        self.last.replace(new)
    }
    pub fn last(&self) -> Option<&S::Out> {
        self.last.as_ref()
    }
}
