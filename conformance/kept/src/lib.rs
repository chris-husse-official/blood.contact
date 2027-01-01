//! Closures of Blood's that outlive the call they came with: in an object, on another thread, on many at once.
#![cfg_attr(blood, blood::keeps_any)]

use rayon::prelude::*;
use std::sync::Arc;
use std::thread;

/// Calls closures that came earlier, on the thread that it belongs to.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Button {
    handlers: Vec<Box<dyn FnMut(u32) -> u32>>,
}

impl Button {
    pub fn new() -> Button {
        Button::default()
    }
    pub fn on_click(&mut self, handler: impl FnMut(u32) -> u32 + 'static) {
        self.handlers.push(Box::new(handler));
    }
    /// The same with a closure that is in a box already.
    pub fn on_click_boxed(&mut self, handler: Box<dyn FnMut(u32) -> u32>) {
        self.handlers.push(handler);
    }
    pub fn click(&mut self, x: u32) -> Vec<u32> {
        self.handlers.iter_mut().map(|handler| handler(x)).collect()
    }
    pub fn forget_last(&mut self) {
        self.handlers.pop();
    }
}

/// Runs a closure once, or never.
#[cfg_attr(blood, blood::visible)]
pub struct Later(Box<dyn FnOnce(&str) -> Result<String, String> + Send>);

impl Later {
    pub fn new(work: Box<dyn FnOnce(&str) -> Result<String, String> + Send>) -> Later {
        Later(work)
    }
    pub fn run(self, text: &str) -> Result<String, String> {
        (self.0)(text)
    }
}

/// A question that any number of threads can ask.
#[derive(Clone)]
#[cfg_attr(blood, blood::visible)]
pub struct Rule(Arc<dyn Fn(&str) -> bool + Send + Sync>);

impl Rule {
    pub fn new(holds: Arc<dyn Fn(&str) -> bool + Send + Sync>) -> Rule {
        Rule(holds)
    }
    pub fn holds(&self, text: &str) -> bool {
        (self.0)(text)
    }
}

/// `std::thread::spawn`, for a thread that gives a text.
#[cfg_attr(blood, blood::visible)]
pub struct Worker(thread::JoinHandle<String>);

impl Worker {
    pub fn spawn(work: impl FnOnce() -> String + Send + 'static) -> Worker {
        Worker(thread::spawn(work))
    }
    pub fn join(self) -> String {
        self.0.join().expect("the thread has ended by itself")
    }
}

/// The same for a value of any type.
#[cfg_attr(blood, blood::expose(methods = [is_finished]))]
pub type Job<T> = thread::JoinHandle<T>;

#[cfg_attr(blood, blood::visible)]
pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    thread::spawn(work)
}

#[cfg_attr(blood, blood::visible)]
pub fn finish<T>(job: Job<T>) -> Option<T> {
    job.join().ok()
}

/// Starts `count` threads that call the closure at once, `times` times each. The sum of what it gives.
#[cfg_attr(blood, blood::visible)]
pub fn on_threads(count: u64, times: u64, f: impl Fn(u64) -> u64 + Send + Sync + 'static) -> u64 {
    let f = Arc::new(f);
    let threads: Vec<_> = (0..count)
        .map(|i| {
            let f = f.clone();
            thread::spawn(move || (0..times).map(|k| f(i * times + k)).sum::<u64>())
        })
        .collect();
    threads.into_iter().map(|t| t.join().unwrap()).sum()
}

/// The same with copies of the closure.
#[cfg_attr(blood, blood::visible)]
pub fn on_threads_with_copies(count: u64, f: impl Fn(u64) -> u64 + Clone + Send + 'static) -> u64 {
    let threads: Vec<_> = (0..count).map(|i| (i, f.clone())).map(|(i, f)| thread::spawn(move || f(i))).collect();
    threads.into_iter().map(|t| t.join().unwrap()).sum()
}

/// Drops the closure on another thread. It never runs.
#[cfg_attr(blood, blood::visible)]
pub fn drop_elsewhere(f: impl FnOnce() + Send + 'static) {
    thread::spawn(move || drop(f)).join().unwrap();
}

/// Passes the closure from thread to thread, one after the other.
#[cfg_attr(blood, blood::visible)]
pub fn in_turns(count: u64, mut f: Box<dyn FnMut(u64) -> u64 + Send>) -> Vec<u64> {
    let mut all = Vec::new();
    for i in 0..count {
        let (back, given) = thread::spawn(move || {
            let given = f(i);
            (f, given)
        })
        .join()
        .unwrap();
        f = back;
        all.push(given);
    }
    all
}

/// `par_iter().map(f)`
#[cfg_attr(blood, blood::visible)]
pub fn par_map(list: &[u64], f: impl Fn(u64) -> u64 + Send + Sync) -> Vec<u64> {
    list.par_iter().map(|x| f(*x)).collect()
}

#[cfg_attr(blood, blood::expose(methods = [new, push, pop, len]))]
pub type List<T> = Vec<T>;

/// `into_par_iter().filter_map(f).collect()` for values of any type
#[cfg_attr(blood, blood::visible)]
pub fn par_filter_map<T: Send, U: Send>(list: List<T>, f: impl Fn(T) -> Option<U> + Send + Sync) -> List<U> {
    list.into_par_iter().filter_map(f).collect()
}

/// `par_sort_by_key`
#[cfg_attr(blood, blood::visible)]
pub fn par_sort_by_key(list: &mut [u64], key: impl Fn(&u64) -> u64 + Sync) {
    list.par_sort_by_key(key);
}

/// `par_iter().filter(f).count()` over the lines of a text
#[cfg_attr(blood, blood::visible)]
pub fn par_count_lines(text: &str, f: &(dyn Fn(&str) -> bool + Sync)) -> u64 {
    text.par_lines().filter(|line| f(line)).count() as u64
}

/// Panics on a thread of its own after the closure has run there, and gives what it had given.
#[cfg_attr(blood, blood::visible)]
pub fn panics_after(f: impl FnOnce() -> u64 + Send + 'static) -> Option<u64> {
    let mut given = None;
    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    let theirs = slot.clone();
    let ended = thread::spawn(move || {
        *theirs.lock().unwrap() = Some(f());
        panic!("after the closure");
    })
    .join();
    if ended.is_err() {
        given = *slot.lock().unwrap();
    }
    given
}

/// Calls the closure while the closure runs, if it is called from inside.
#[cfg_attr(blood, blood::visible)]
pub struct Nested(std::cell::RefCell<Vec<Box<dyn Fn(u64) -> u64>>>);

impl Nested {
    pub fn new(f: impl Fn(u64) -> u64 + 'static) -> Nested {
        Nested(std::cell::RefCell::new(vec![Box::new(f)]))
    }
    pub fn call(&self, n: u64) -> u64 {
        self.0.borrow()[0](n)
    }
}

/// The bytes that `malloc` has given out and not got back, for a test that nothing is left behind. 0 where that is not
/// known.
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
        }
        let Info(all) = mallinfo2();
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4]) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}

#[cfg_attr(blood, blood::visible)]
pub fn panic_now() {
    panic!("inside a closure");
}

/// Gives each line of a text to the closure, for as long as the call takes.
#[cfg_attr(blood, blood::visible)]
pub struct Lines(Box<dyn FnMut(&str)>);

impl Lines {
    pub fn new(f: impl FnMut(&str) + 'static) -> Lines {
        Lines(Box::new(f))
    }
    pub fn read(&mut self, text: &str) {
        text.lines().for_each(&mut self.0)
    }
}

/// Asks the closure `count` times, on a thread of its own, for what the state could lend.
#[cfg_attr(blood, blood::visible)]
pub fn texts_of(count: usize, mut f: impl FnMut() -> String + Send + 'static) -> Vec<String> {
    thread::spawn(move || (0..count).map(|_| f()).collect()).join().unwrap()
}

/// The same for values of any type.
#[cfg_attr(blood, blood::visible)]
pub fn last_of<T: Send + 'static>(count: usize, mut f: impl FnMut() -> T + Send + 'static) -> Option<T> {
    thread::spawn(move || (0..count).map(|_| f()).last()).join().unwrap()
}

/// The same for a closure that several threads share.
#[cfg_attr(blood, blood::visible)]
pub fn shared_last_of<T: Send + 'static>(count: usize, f: impl Fn() -> T + Send + Sync + 'static) -> Option<T> {
    let f = std::sync::Arc::new(f);
    (0..count).map(|_| f.clone()).map(|f| thread::spawn(move || f()).join().unwrap()).last()
}

/// Keeps values of any type only to drop them, as wasmtime keeps the functions of its host.
#[derive(Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Attic(Vec<Box<dyn std::any::Any + Send>>);

impl Attic {
    pub fn new() -> Attic {
        Attic::default()
    }
    pub fn keep<T: Send + 'static>(&mut self, value: T) {
        self.0.push(Box::new(value));
    }
    pub fn keep_number(&mut self, number: u64) {
        self.0.push(Box::new(number));
    }
    /// Asks what it is, without a type of Blood's in the question.
    pub fn number(&self, index: usize) -> Option<u64> {
        self.0[index].downcast_ref().copied()
    }
}
