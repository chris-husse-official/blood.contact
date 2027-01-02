//! Code that asks for the type of a value: each of the first types of Blood is a type of its own.
#![cfg_attr(blood, blood::tells_types(16))]

use serde::de::DeserializeOwned;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

/// One value of each type, as a program built of components has it.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct World(HashMap<TypeId, Box<dyn Any + Send + Sync>>);

impl World {
    pub fn new() -> World {
        World::default()
    }
    pub fn insert<T: Any + Send + Sync>(&mut self, value: T) -> Option<T> {
        let old = self.0.insert(TypeId::of::<T>(), Box::new(value))?;
        Some(*old.downcast().expect("it is kept by its type"))
    }
    pub fn has<T: Any>(&self) -> bool {
        self.0.contains_key(&TypeId::of::<T>())
    }
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.get(&TypeId::of::<T>())?.downcast_ref()
    }
    pub fn change<T: Any>(&mut self) -> Option<&mut T> {
        self.0.get_mut(&TypeId::of::<T>())?.downcast_mut()
    }
    pub fn get_or_default<T: Any + Default + Send + Sync>(&mut self) -> &mut T {
        let value = self.0.entry(TypeId::of::<T>()).or_insert_with(|| Box::new(T::default()));
        value.downcast_mut().expect("it is kept by its type")
    }
    pub fn remove<T: Any>(&mut self) -> Option<T> {
        self.0.remove(&TypeId::of::<T>())?.downcast().ok().map(|value| *value)
    }
    /// Under the type of the list, which is another than that of what is in it.
    pub fn insert_all<T: Any + Send + Sync>(&mut self, values: List<T>) {
        self.0.insert(TypeId::of::<List<T>>(), Box::new(values));
    }
    pub fn remove_all<T: Any>(&mut self) -> Option<List<T>> {
        self.0.remove(&TypeId::of::<List<T>>())?.downcast().ok().map(|values| *values)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn insert_labeled<T: Labeled + Any + Send + Sync>(&mut self, value: T) -> String {
        let label = value.label();
        self.insert(value);
        label
    }
    pub fn label_of<T: Labeled + Any>(&self) -> Option<String> {
        self.get::<T>().map(T::label)
    }
}

/// What types of Blood can implement.
#[cfg_attr(blood, blood::visible)]
pub trait Labeled {
    fn label(&self) -> String;
}

/// What says how the first value of a type is made.
#[cfg_attr(blood, blood::visible)]
pub trait Starts {
    fn start(others: u64) -> Self;
    fn name() -> String;
}

/// It has its values in common with what is kept by type.
#[cfg_attr(blood, blood::expose(methods = [new, push, pop, len, as_slice]))]
pub type List<T> = Vec<T>;

/// Nothing asks for the type of what is in it.
#[cfg_attr(blood, blood::expose(methods = [new, push_back, pop_front, len]))]
pub type Queue<T> = std::collections::VecDeque<T>;

#[cfg_attr(blood, blood::visible)]
pub fn same<T: Any, U: Any>(_: &T, _: &U) -> bool {
    TypeId::of::<T>() == TypeId::of::<U>()
}

/// `T` is never one of Rust's own types.
#[cfg_attr(blood, blood::visible)]
pub fn is_u64<T: Any>(value: T) -> bool {
    (&value as &dyn Any).is::<u64>()
}

/// The value as another type, if that is the same one.
#[cfg_attr(blood, blood::visible)]
pub fn cast<T: Any, U: Any>(value: T) -> Option<U> {
    let mut value = Some(value);
    (&mut value as &mut dyn Any).downcast_mut::<Option<U>>()?.take()
}

/// Asks on a thread of its own, and gives the value back.
#[cfg_attr(blood, blood::visible)]
pub fn on_thread<T: Any + Send>(value: T) -> Option<T> {
    thread::spawn(move || (Box::new(value) as Box<dyn Any + Send>).downcast::<T>().ok().map(|value| *value)).join().unwrap()
}

/// Calls the closure with each value in the list.
#[cfg_attr(blood, blood::visible)]
pub fn each<T: Any>(values: List<T>, mut f: impl FnMut(T) -> bool) -> u64 {
    values.into_iter().map(|value| f(value)).filter(|yes| *yes).count() as u64
}

/// What was read from a message of one type, for whoever listens to that.
type Reader = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// Readers that are kept: each makes values of its own type, long after the call that has brought it.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Bus {
    readers: Vec<Reader>,
    makers: Vec<Box<dyn Fn(&mut World) + Send + Sync>>,
}

impl Bus {
    pub fn new() -> Bus {
        Bus::default()
    }
    /// Counts nothing and keeps nothing of a message: says whether it is the same as `like`.
    pub fn expect<T: DeserializeOwned + PartialEq + Send + Sync + 'static>(&mut self, like: T) {
        self.readers.push(Box::new(move |text| serde_json::from_str::<T>(text).is_ok_and(|message| message == like)));
    }
    /// Gives each message that is a `T` to `f`.
    pub fn on<T: DeserializeOwned + 'static>(&mut self, f: impl Fn(T) + Send + Sync + 'static) {
        self.readers.push(Box::new(move |text| serde_json::from_str::<T>(text).map(&f).is_ok()));
    }
    /// How many of the readers took it.
    pub fn send(&self, text: &str) -> u64 {
        self.readers.iter().filter(|read| read(text)).count() as u64
    }
    pub fn send_on_thread(&self, text: &str) -> u64 {
        thread::scope(|all| all.spawn(|| self.send(text)).join().expect("no reader panics"))
    }
    /// Reads a `T` at once, and has the others read the same in the middle of that.
    pub fn read_and_send<T: DeserializeOwned + 'static>(&self, text: &str) -> Option<(T, u64)> {
        let before = serde_json::from_str::<T>(text).ok()?;
        let count = self.send(text);
        drop(before);
        Some((serde_json::from_str(text).ok()?, count))
    }
    /// Puts a `T::default()` into each world that is filled later.
    pub fn start_with<T: Any + Default + Send + Sync>(&mut self) {
        self.makers.push(Box::new(|world| drop(world.insert(T::default()))));
    }
    /// The same for values that Rust copies by itself.
    pub fn read_copies<T: DeserializeOwned + Copy + PartialEq + Send + Sync + 'static>(&mut self, first: T) {
        self.readers.push(Box::new(move |text| serde_json::from_str::<[T; 2]>(text).is_ok_and(|[a, b]| a == first && b != first)));
    }
    /// Asks the type each time that a world is filled, and there is no value to ask.
    pub fn start_by<T: Starts + Any + Send + Sync>(&mut self) -> String {
        self.makers.push(Box::new(|world| drop(world.insert(T::start(world.len() as u64)))));
        T::name()
    }
    pub fn fill(&self, world: &mut World) {
        self.makers.iter().for_each(|make| make(world));
    }
}

struct Unpark(thread::Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return output;
        }
        thread::park();
    }
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    thread::spawn(|| block_on(future));
}

/// Reads the text on whichever thread the future runs, after it has waited once.
#[cfg_attr(blood, blood::visible)]
pub async fn read_later<T: DeserializeOwned + Default + Send + 'static>(text: String) -> T {
    let mut waited = false;
    std::future::poll_fn(|context| {
        if std::mem::replace(&mut waited, true) {
            return Poll::Ready(());
        }
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
    serde_json::from_str(&text).unwrap_or_default()
}

/// See [`heap::in_use`].
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    heap::in_use()
}
