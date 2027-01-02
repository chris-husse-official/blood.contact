//! Types that the mark picks for functions of this crate itself: `blood::visible(with = [..])`.

use std::fmt::Display;

/// What can be done to a text.
pub trait Stage {
    fn apply(&self, text: &str) -> String;
}

/// Leaves out a letter.
#[cfg_attr(blood, blood::visible)]
pub struct Sieve(String);

impl Sieve {
    pub fn new(letter: &str) -> Sieve {
        Sieve(letter.into())
    }
}

#[cfg_attr(blood, blood::visible(data))]
pub struct Repeat {
    pub times: u32,
}

impl Stage for Sieve {
    fn apply(&self, text: &str) -> String {
        text.replace(&self.0, "")
    }
}

impl Stage for Repeat {
    fn apply(&self, text: &str) -> String {
        text.repeat(self.times as usize)
    }
}

impl<S: Stage> Stage for &S {
    fn apply(&self, text: &str) -> String {
        (*self).apply(text)
    }
}

#[derive(Default)]
#[cfg_attr(
    blood,
    blood::visible(with = [stage(S = Sieve), stage(S = Repeat), tag(S = Repeat), first(N = 2), lent(S = &Sieve), made(S = Sieve)])
)]
pub struct Pipe(Vec<Box<dyn Stage>>);

impl Pipe {
    pub fn new() -> Pipe {
        Pipe::default()
    }
    pub fn stage<S: Stage + 'static>(&mut self, stage: S) {
        self.0.push(Box::new(stage));
    }
    pub fn run(&self, text: &str) -> String {
        self.0.iter().fold(text.into(), |text, stage| stage.apply(&text))
    }
    /// The mark says nothing of `T`, so that is any type of Blood.
    pub fn tag<S: Stage, T>(&self, stage: S, text: &str, tag: T) -> (String, T) {
        (stage.apply(&self.run(text)), tag)
    }
    pub fn first<const N: usize>(&self, text: &str) -> String {
        self.0.iter().take(N).fold(text.into(), |text, stage| stage.apply(&text))
    }
    pub fn lent<S: Stage>(&self, stage: S, text: &str) -> String {
        stage.apply(&self.run(text))
    }
    /// It calls `seen` with the stage and gives that back.
    pub fn made<S: Stage>(&self, stage: S, mut seen: impl FnMut(&S) -> u32) -> Option<S> {
        (seen(&stage) > 0).then_some(stage)
    }
}

/// An enum, whose values Blood has as they are.
#[cfg_attr(blood, blood::visible(data, with = [shown(T = u8), shown(T = &str)]))]
pub enum Frame {
    Plain,
    Within { left: String, right: String },
}

impl Frame {
    pub fn shown<T: Display>(&self, value: T) -> String {
        match self {
            Frame::Plain => value.to_string(),
            Frame::Within { left, right } => format!("{left}{value}{right}"),
        }
    }
}

#[cfg_attr(blood, blood::visible(with = [apply_to(S = Repeat), apply_to(S = &Sieve)]))]
pub fn apply_to<S: Stage>(stage: S, text: &str) -> String {
    stage.apply(text)
}

/// With one pick it keeps its name.
#[cfg_attr(blood, blood::visible(with = [apply_twice(S = Repeat)]))]
pub fn apply_twice<S: Stage>(stage: S, text: &str) -> String {
    stage.apply(&stage.apply(text))
}
