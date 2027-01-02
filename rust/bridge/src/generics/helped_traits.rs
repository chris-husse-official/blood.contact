//! Traits that types of Blood implement, with what crosses by more than its words: lists, objects, data, errors.

use super::{Tick, Ticks};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Sticker {
    pub text: String,
    pub parts: Vec<(String, u32)>,
}

/// What lists and data a value has.
#[cfg_attr(blood, blood::visible)]
pub trait Tagged {
    fn tags(&self) -> Vec<String>;
    fn label(&self, before: Vec<String>) -> Sticker;
    fn relabel(&mut self, label: Sticker, by: &str) -> Result<u32, String>;
    fn find(&self, name: Option<String>) -> Option<Vec<u32>>;
    fn write(&self, to: &mut String);
}

/// `tags` and `label` of all, each from a thread of its own, and what `relabel` says.
#[cfg_attr(blood, blood::visible)]
pub fn stickers<T: Tagged + Sync>(all: &[T]) -> Vec<Sticker> {
    let of = |value: &T| {
        let mut label = value.label(value.tags());
        label.parts.extend(value.find(Some("x".into())).into_iter().flatten().map(|n| ("x".into(), n)));
        label.parts.extend(value.find(None).into_iter().flatten().map(|n| ("none".into(), n)));
        value.write(&mut label.text);
        label
    };
    std::thread::scope(|scope| all.iter().map(|value| scope.spawn(move || of(value))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect())
}

#[cfg_attr(blood, blood::visible)]
pub fn restick<T: Tagged>(mut value: T, label: Sticker) -> (T, u32, Option<String>) {
    let said = value.relabel(label, "one");
    (value, said.clone().unwrap_or(0), said.err())
}

/// What gets objects and gives them back. Only Rust calls them: a function of a trait in Blood cannot.
#[cfg_attr(blood, blood::visible)]
pub trait Keeper {
    fn put(&mut self, tick: Tick, pair: (Tick, u8));
    fn take(&mut self) -> Option<Tick>;
    fn see(&mut self, tick: &Tick);
    fn last(self) -> Result<Tick, String>;
}

/// What comes back, and how many ticks there are at each step.
#[cfg_attr(blood, blood::visible)]
pub fn keeps<K: Keeper + Send>(mut keeper: K, ticks: &Ticks) -> Vec<u64> {
    let mut seen = Vec::new();
    keeper.put(ticks.tick(5), (ticks.tick(6), 2));
    seen.push(ticks.alive());
    while let Some(tick) = keeper.take() {
        keeper.see(&tick);
        seen.push(tick.at());
    }
    seen.push(ticks.alive());
    keeper.put(ticks.tick(7), (ticks.tick(8), 2));
    std::thread::scope(|scope| scope.spawn(|| seen.push(keeper.last().map_or(0, |tick| tick.at()))).join().unwrap());
    seen.push(ticks.alive());
    seen
}

/// Drops a keeper that still has something.
#[cfg_attr(blood, blood::visible)]
pub fn leaves<K: Keeper>(mut keeper: K, ticks: &Ticks) -> u64 {
    keeper.put(ticks.tick(5), (ticks.tick(6), 2));
    ticks.alive()
}

/// What a value lends of itself.
#[cfg_attr(blood, blood::visible)]
pub trait Lender {
    fn name(&self, or: &str) -> &str;
    fn numbers(&self) -> &[u32];
    fn part(&self, at: usize) -> Option<&str>;
    fn tick<'a>(&'a self, or: &'a Tick) -> Option<&'a Tick>;
    fn longer<'a>(&'a self, text: &'a str) -> &'a str;
}

/// Looks at all of it at once, in place.
#[cfg_attr(blood, blood::visible)]
pub fn lent_by<L: Lender>(all: Vec<L>, text: &str, tick: &Tick) -> Vec<String> {
    let names: Vec<(&str, &[u32])> = all.iter().map(|one| (one.name("nobody"), one.numbers())).collect();
    let parts: Vec<&str> = all.iter().flat_map(|one| (0..).map_while(|at| one.part(at))).collect();
    let ticks: u64 = all.iter().filter_map(|one| one.tick(tick)).map(Tick::at).sum();
    let longest: Vec<&str> = all.iter().map(|one| one.longer(text)).collect();
    let mut said: Vec<String> = names.iter().map(|(name, numbers)| format!("{name}{numbers:?}")).collect();
    said.extend([parts.join("|"), ticks.to_string(), longest.join("|")]);
    said
}
