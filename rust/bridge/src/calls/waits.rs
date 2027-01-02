//! Closures that give a future, and what a closure gives where the crate takes any type with a trait.

use crate::calls::Item;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

/// A handler as web servers take it: what it gives is a type of its own.
#[cfg_attr(blood, blood::visible)]
pub async fn served<F: Future<Output = Result<String, String>>>(paths: &[&str], handler: impl Fn(&str) -> F) -> Vec<String> {
    let mut all = Vec::new();
    for path in paths {
        all.push(handler(path).await.unwrap_or_else(|error| format!("error: {error}")));
    }
    all
}

/// Both types of the result are Blood's.
#[cfg_attr(blood, blood::visible)]
pub async fn tried<T, E, F: Future<Output = Result<T, E>>>(times: u64, mut act: impl FnMut(u64) -> F) -> Result<T, E> {
    let mut at = 1;
    loop {
        match act(at).await {
            Err(_) if at < times => at += 1,
            last => return last,
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub async fn summed(n: u64, f: impl AsyncFn(u64) -> u64) -> u64 {
    let mut sum = 0;
    for i in 0..n {
        sum += f(i).await;
    }
    sum
}

/// Objects go through the future in both directions.
#[cfg_attr(blood, blood::visible)]
pub async fn passed_on(item: Item, f: impl AsyncFnOnce(Item) -> Option<Item>) -> u64 {
    f(item).await.map_or(0, |item| item.id())
}

type Task<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Keeps a closure that gives boxed futures, as most libraries do that have handlers of several types.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Jobs {
    all: Mutex<Vec<Box<dyn Fn(u64) -> Task<String> + Send + Sync>>>,
}

impl Jobs {
    pub fn new() -> Jobs {
        Jobs::default()
    }
    pub fn add(&self, job: Box<dyn Fn(u64) -> Task<String> + Send + Sync>) {
        self.all.lock().unwrap().push(job);
    }
    pub async fn run(&self, n: u64) -> Vec<String> {
        let tasks: Vec<_> = self.all.lock().unwrap().iter().map(|job| job(n)).collect();
        let mut said = Vec::new();
        for task in tasks {
            said.push(task.await);
        }
        said
    }
}

/// A future that is a parameter: nobody asks for it if there is a value.
#[cfg_attr(blood, blood::visible)]
pub async fn value_or<T, E>(value: Option<T>, other: impl Future<Output = Result<T, E>>) -> Result<T, E> {
    match value {
        Some(value) => Ok(value),
        None => other.await,
    }
}

/// The second one runs first.
#[cfg_attr(blood, blood::visible)]
pub async fn in_reverse(first: impl Future<Output = u64>, second: impl Future<Output = u64>) -> u64 {
    let second = second.await;
    first.await * 10 + second
}

/// One that Rust may keep.
#[cfg_attr(blood, blood::visible)]
pub fn later(f: impl Future<Output = Item> + Send + 'static, is_wanted: bool) -> u64 {
    let task: Pin<Box<dyn Future<Output = Item> + Send>> = Box::pin(f);
    if is_wanted { crate::waits::block_on(task).id() } else { 0 }
}

/// What a handler may give.
pub trait IntoReply {
    fn reply(self) -> (u16, String);
}

impl IntoReply for String {
    fn reply(self) -> (u16, String) {
        (200, self)
    }
}

impl IntoReply for () {
    fn reply(self) -> (u16, String) {
        (204, String::new())
    }
}

impl IntoReply for (u16, String) {
    fn reply(self) -> (u16, String) {
        self
    }
}

pub struct Pages<T>(T);

/// Of the types with the trait, a text is what nobody has to choose.
#[cfg_attr(blood, blood::expose(with = [answer(R = _), answer(R = (u16, String)), answer(R = ())]))]
pub type Site = Pages<String>;

impl Pages<String> {
    pub fn new(base: &str) -> Self {
        Pages(base.into())
    }
    pub fn answer<R: IntoReply>(&self, path: &str, handler: impl Fn(&str) -> R) -> (u16, String) {
        handler(&format!("{}{path}", self.0)).reply()
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn strung_together<R: Into<String>, I: IntoIterator<Item = String>>(n: u64, start: impl FnOnce() -> R, parts: impl Fn(u64) -> I) -> String {
    (0..n).flat_map(parts).fold(start().into(), |all, part| all + "," + &part)
}
