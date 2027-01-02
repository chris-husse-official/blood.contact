//! Someone else's crate: it has never heard of Blood.

use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker, ready};

/// An object: private fields, and an owned text.
pub struct Counter {
    name: String,
    count: u64,
}

impl Counter {
    pub fn new(name: &str) -> Counter {
        Counter { name: name.to_string(), count: 0 }
    }
    /// Without a wrapper this has no symbol to call.
    #[inline]
    pub fn bump(&mut self) -> u64 {
        self.count += 1;
        self.count
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn add_all<I: IntoIterator<Item = u64>>(&mut self, items: I) {
        self.count += items.into_iter().sum::<u64>();
    }
    pub fn read(&mut self, mut from: impl std::io::Read) -> std::io::Result<usize> {
        let mut text = String::new();
        self.count += from.read_to_string(&mut text)? as u64;
        Ok(text.len())
    }
    /// No trait object has two traits.
    pub fn read_at(&mut self, at: u64, mut from: impl std::io::Read + std::io::Seek) -> std::io::Result<usize> {
        from.seek(std::io::SeekFrom::Start(at))?;
        self.read(from)
    }
    pub fn words(&self) -> Vec<String> {
        self.name.split(' ').map(String::from).collect()
    }
}

/// `Copy` with private fields.
#[derive(Clone, Copy)]
pub struct Stamp {
    seconds: u64,
    ticks: u32,
}

impl Stamp {
    pub fn new(seconds: u64, ticks: u32) -> Stamp {
        Stamp { seconds, ticks }
    }
    pub fn seconds(&self) -> u64 {
        self.seconds
    }
    pub fn ticks(self) -> u32 {
        self.ticks
    }
    pub fn advance(&mut self, seconds: u64) {
        self.seconds += seconds;
    }
    pub fn reset(&mut self) {
        self.seconds = 0;
    }
}

/// Nothing but public plain fields.
pub struct Span {
    pub from: u64,
    pub to: u64,
}

impl Span {
    pub fn len(&self) -> u64 {
        self.to - self.from
    }
}

std::thread_local! {
    static AT_END: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` on this thread whenever a [`Ticket`] ends there.
pub fn at_end(f: impl Fn() + 'static) {
    AT_END.with(|at_end| *at_end.borrow_mut() = Some(Box::new(f)));
}

/// A number that says when it ends.
pub struct Ticket {
    id: u64,
}

impl Ticket {
    pub fn new(id: u64) -> Ticket {
        Ticket { id }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        AT_END.with(|at_end| {
            if let Some(f) = &*at_end.borrow() {
                f()
            }
        });
    }
}

/// Numbered nodes and the edges between them.
pub struct Net<N, E> {
    nodes: Vec<N>,
    edges: Vec<(usize, usize, E)>,
}

impl<N, E> Net<N, E> {
    pub fn new() -> Net<N, E> {
        Net { nodes: Vec::new(), edges: Vec::new() }
    }

    pub fn add(&mut self, node: N) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    pub fn join(&mut self, a: usize, b: usize, edge: E) {
        self.edges.push((a, b, edge));
    }
}

impl<N, E> Default for Net<N, E> {
    fn default() -> Self {
        Net::new()
    }
}

/// What the functions below ask of a net, as the traits of a graph library do.
pub trait Nodes {
    type Id: Copy + PartialEq;
    fn ids(&self) -> Vec<Self::Id>;
}

pub trait Edges: Nodes {
    type Edge;
    fn from(self, a: Self::Id) -> Vec<(Self::Id, Self::Edge)>;
}

impl<N, E> Nodes for Net<N, E> {
    type Id = usize;
    fn ids(&self) -> Vec<usize> {
        (0..self.nodes.len()).collect()
    }
}

impl<G: Nodes> Nodes for &G {
    type Id = G::Id;
    fn ids(&self) -> Vec<G::Id> {
        (**self).ids()
    }
}

impl<'a, N, E> Edges for &'a Net<N, E> {
    type Edge = &'a E;
    fn from(self, a: usize) -> Vec<(usize, &'a E)> {
        self.edges.iter().filter(|edge| edge.0 == a).map(|edge| (edge.1, &edge.2)).collect()
    }
}

pub fn count<G: Nodes>(net: G) -> usize {
    net.ids().len()
}

/// The cost of a way that always takes the cheapest edge, if it gets to the goal.
pub fn way<G, F>(net: G, start: G::Id, goal: G::Id, mut cost: F) -> Option<(u32, Vec<G::Id>)>
where
    G: Edges + Copy,
    F: FnMut(G::Edge) -> u32,
{
    let (mut at, mut sum, mut seen) = (start, 0, vec![start]);
    while at != goal {
        let all = net.from(at).into_iter().map(|(to, edge)| (to, cost(edge)));
        let (to, next) = all.filter(|(to, _)| !seen.contains(to)).min_by_key(|(_, cost)| *cost)?;
        (at, sum) = (to, sum + next);
        seen.push(at);
    }
    Some((sum, seen))
}

/// Nothing but data, and it reaches itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Group { at: Option<u32>, parts: Vec<Part> },
}

/// How many texts are in it.
pub fn texts(part: &Part) -> usize {
    match part {
        Part::Text(_) => 1,
        Part::Group { parts, .. } => parts.iter().map(texts).sum(),
    }
}

pub fn wrapped(part: Part, at: u32) -> Part {
    Part::Group { at: Some(at), parts: vec![part] }
}

pub trait Base {
    fn base(&self) -> u8;
}

pub trait Above: Base {
    fn above(&self) -> u8;
}

/// For every type that is `Clone`.
pub trait Everywhere {
    fn everywhere(&self) -> u8;
}

impl<T: Clone> Everywhere for T {
    fn everywhere(&self) -> u8 {
        3
    }
}

/// An associated type with a lifetime.
pub trait Lend {
    type Item<'a>
    where
        Self: 'a;
    fn lend<'a>(&'a mut self) -> Self::Item<'a>;
}

/// An even number, which leads to its bytes.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub struct Even {
    number: f64,
    bytes: Vec<u8>,
}

impl Base for Even {
    fn base(&self) -> u8 {
        1
    }
}

impl Above for Even {
    fn above(&self) -> u8 {
        2
    }
}

impl Lend for Even {
    type Item<'a> = &'a [u8];
    fn lend<'a>(&'a mut self) -> &'a [u8] {
        self.bytes.push(0);
        &self.bytes
    }
}

impl TryFrom<u32> for Even {
    type Error = String;
    fn try_from(number: u32) -> Result<Even, String> {
        if number % 2 == 1 {
            return Err(format!("{number} is odd"));
        }
        Ok(Even { number: number.into(), bytes: number.to_le_bytes().to_vec() })
    }
}

impl std::ops::Deref for Even {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// A place for one value of any type, as an end of a channel is.
pub struct Slot<T> {
    value: Option<T>,
}

impl<T> Slot<T> {
    pub fn take(&mut self) -> Option<T> {
        self.value.take()
    }
}

/// Nothing says of which type it is but the result.
pub fn no_value<T>() -> Slot<T> {
    Slot { value: None }
}

pub fn with_value<T>(value: T) -> Slot<T> {
    Slot { value: Some(value) }
}

pub fn greater<T: PartialOrd>(a: T, b: T) -> T {
    if b > a { b } else { a }
}

/// Whether a key that `key` equals is there.
pub fn is_in<K: std::hash::Hash + Eq + std::borrow::Borrow<Q>, V, Q: ?Sized + std::hash::Hash + Eq>(
    map: &std::collections::HashMap<K, V>,
    key: &Q,
) -> bool {
    map.contains_key(key)
}

/// A trait that the program has types for. What it does by itself goes by what they say.
pub trait Measured {
    fn size(&self) -> u64;
    fn called(&self) -> String;
    fn is_large(&self) -> bool {
        self.size() > 100
    }
}

pub fn large<M: Measured>(all: &[M]) -> Vec<String> {
    all.iter().filter(|m| m.is_large()).map(Measured::called).collect()
}

/// Not ready the first time that it is asked.
async fn once_more() {
    let mut asked = false;
    poll_fn(|context| {
        if std::mem::replace(&mut asked, true) {
            return Poll::Ready(());
        }
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await
}

/// A trait whose functions wait.
#[allow(async_fn_in_trait)]
pub trait Fetch {
    type Error;
    async fn get(&self, key: &str) -> Option<&str>;
    async fn put(&mut self, key: &str, value: String) -> Result<u64, Self::Error>;
    fn count(&self) -> impl Future<Output = u64> + Send;
    async fn first(&self) -> Option<&str> {
        self.get("first").await
    }
}

#[derive(Default)]
pub struct Shop {
    all: Vec<(String, String)>,
}

impl Shop {
    pub fn new() -> Shop {
        Shop::default()
    }
}

impl Fetch for Shop {
    type Error = String;
    async fn get(&self, key: &str) -> Option<&str> {
        once_more().await;
        self.all.iter().find(|(name, _)| name == key).map(|(_, value)| &value[..])
    }
    async fn put(&mut self, key: &str, value: String) -> Result<u64, String> {
        once_more().await;
        if key.is_empty() {
            return Err("no key".into());
        }
        self.all.push((key.into(), value));
        Ok(self.all.len() as u64)
    }
    async fn count(&self) -> u64 {
        once_more().await;
        self.all.len() as u64
    }
}

/// What a future on another thread gives, or what it said when it panicked. It is a future itself, as in tokio.
pub struct Task<T>(Arc<Mutex<Ended<T>>>);

struct Ended<T> {
    value: Option<Result<T, String>>,
    waiting: Option<Waker>,
}

impl<T> Task<T> {
    pub fn is_finished(&self) -> bool {
        self.0.lock().unwrap().value.is_some()
    }
}

impl<T> Future for Task<T> {
    type Output = Result<T, String>;
    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut ended = self.0.lock().unwrap();
        match ended.value.take() {
            Some(value) => Poll::Ready(value),
            None => {
                ended.waiting = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}

/// As `spawn` of tokio, but for the future that has to be ready the first time that it is asked.
pub fn go<F>(future: F) -> Task<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let ended = Arc::new(Mutex::new(Ended { value: None, waiting: None }));
    let task = Task(ended.clone());
    std::thread::spawn(move || {
        let mut future = Box::pin(future);
        let asked = AssertUnwindSafe(|| future.as_mut().poll(&mut Context::from_waker(Waker::noop())));
        let value = match catch_unwind(asked) {
            Ok(Poll::Ready(value)) => Ok(value),
            Ok(Poll::Pending) => Err("not ready".into()),
            Err(_) => Err("it panicked".into()),
        };
        let waiting = {
            let mut ended = ended.lock().unwrap();
            ended.value = Some(value);
            ended.waiting.take()
        };
        waiting.into_iter().for_each(Waker::wake);
    });
    task
}

/// Both, one after the other.
pub async fn first_then<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    (a.await, b.await)
}

/// `Sink` and `SinkExt`, as the crate `futures` has them.
pub trait Sink<Item> {
    type Error;
    fn poll_ready(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>>;
    fn start_send(self: Pin<&mut Self>, item: Item) -> Result<(), Self::Error>;
    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>>;
}

pub trait SinkExt<Item>: Sink<Item> {
    fn send(&mut self, item: Item) -> Sending<'_, Self, Item>
    where
        Self: Unpin,
    {
        Sending { sink: self, item: Some(item) }
    }
}

impl<Item, S: Sink<Item> + ?Sized> SinkExt<Item> for S {}

/// The future of [`SinkExt::send`].
pub struct Sending<'a, S: ?Sized, Item> {
    sink: &'a mut S,
    item: Option<Item>,
}

impl<S: ?Sized, Item> Unpin for Sending<'_, S, Item> {}

impl<Item, S: Sink<Item> + Unpin + ?Sized> Future for Sending<'_, S, Item> {
    type Output = Result<(), S::Error>;
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let Sending { sink, item } = &mut *self;
        if item.is_some() {
            ready!(Pin::new(&mut **sink).poll_ready(context))?;
            Pin::new(&mut **sink).start_send(item.take().expect("it is there"))?;
        }
        Pin::new(&mut **sink).poll_flush(context)
    }
}

/// Takes at most `room` values, each after a wait.
pub struct Pipe<T> {
    passed: Vec<T>,
    waiting: Option<T>,
    room: u64,
}

impl<T> Unpin for Pipe<T> {}

impl<T> Pipe<T> {
    pub fn new(room: u64) -> Pipe<T> {
        Pipe { passed: Vec::new(), waiting: None, room }
    }
    pub fn passed(&self) -> &[T] {
        &self.passed
    }
}

impl<T> Sink<T> for Pipe<T> {
    type Error = String;
    fn poll_ready(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), String>> {
        Poll::Ready(if self.passed.len() as u64 == self.room { Err("no room".into()) } else { Ok(()) })
    }
    fn start_send(mut self: Pin<&mut Self>, item: T) -> Result<(), String> {
        self.waiting = Some(item);
        Ok(())
    }
    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<(), String>> {
        match self.waiting.take() {
            None => Poll::Ready(Ok(())),
            Some(item) => {
                self.passed.push(item);
                context.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }
}

/// How much other crates have added to it before `main`.
pub static STARTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The names that crates have put into the section `plainlib_names`, which the linker makes one list of.
#[cfg(target_os = "linux")]
pub fn names() -> &'static [&'static str] {
    extern "C" {
        #[link_name = "__start_plainlib_names"]
        static START: &'static str;
        #[link_name = "__stop_plainlib_names"]
        static STOP: &'static str;
    }
    /// Without one there would be no section.
    #[used]
    #[link_section = "plainlib_names"]
    static FIRST: &str = "plainlib";
    let (start, stop) = (&raw const START, &raw const STOP);
    unsafe { std::slice::from_raw_parts(start, stop.offset_from(start) as usize) }
}
