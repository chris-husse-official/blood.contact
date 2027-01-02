//! `async` functions, on a runtime of std alone. Nothing here takes time: what waits, waits for a gate that the test opens.

pub mod borrows;
pub mod lent;
pub mod listed;
pub mod local;
pub mod makes;
pub mod pinned;
pub mod spawned;

use std::future::{Future, poll_fn};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
#[cfg(not(target_family = "wasm"))]
use std::{
    pin::pin,
    task::Wake,
    thread::{self, Thread},
};

#[cfg(not(target_family = "wasm"))]
struct Unpark(Thread);

#[cfg(not(target_family = "wasm"))]
impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    #[cfg(target_family = "wasm")]
    return alone::block_on(future);
    #[cfg(not(target_family = "wasm"))]
    {
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
                return output;
            }
            thread::park();
        }
    }
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    #[cfg(target_family = "wasm")]
    alone::spawn(future);
    #[cfg(not(target_family = "wasm"))]
    thread::spawn(|| block_on(future));
}

/// Where there are no threads: whoever waits runs all the others.
#[cfg(target_family = "wasm")]
mod alone {
    use std::cell::RefCell;
    use std::future::Future;
    use std::pin::{Pin, pin};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::task::{Context, Poll, Wake, Waker};

    type Task = Pin<Box<dyn Future<Output = ()>>>;

    thread_local!(static TASKS: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) });

    #[derive(Default)]
    struct Woken(AtomicBool);

    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.store(true, SeqCst);
        }
    }

    pub fn spawn(future: impl Future<Output = ()> + 'static) {
        TASKS.with_borrow_mut(|tasks| tasks.push(Box::pin(future)));
    }

    pub fn block_on<F: Future>(future: F) -> F::Output {
        let woken = Arc::new(Woken::default());
        let waker = Waker::from(woken.clone());
        let mut context = Context::from_waker(&waker);
        let mut future = pin!(future);
        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
            // One that waits for others itself finds no tasks here.
            let mut tasks = TASKS.take();
            tasks.retain_mut(|task| task.as_mut().poll(&mut context).is_pending());
            TASKS.with_borrow_mut(|new| {
                tasks.append(new);
                *new = tasks;
            });
            assert!(woken.0.swap(false, SeqCst), "nobody is left who could wake it");
        }
    }
}

#[derive(Default)]
struct Doors {
    is_open: bool,
    passed: u64,
    waiting: Vec<Waker>,
}

/// Closed until somebody opens it.
#[derive(Clone, Default)]
#[cfg_attr(blood, blood::visible)]
pub struct Gate(Arc<Mutex<Doors>>);

impl Gate {
    pub fn new() -> Gate {
        Gate::default()
    }
    pub fn open(&self) {
        let waiting = {
            let mut doors = self.0.lock().unwrap();
            doors.is_open = true;
            std::mem::take(&mut doors.waiting)
        };
        waiting.into_iter().for_each(Waker::wake);
    }
    /// Gives how many have passed before.
    pub async fn pass(&self) -> u64 {
        poll_fn(|context| self.poll_pass(context)).await
    }
    pub fn poll_pass(&self, context: &mut Context<'_>) -> Poll<u64> {
        let mut doors = self.0.lock().unwrap();
        if !doors.is_open {
            doors.waiting.push(context.waker().clone());
            return Poll::Pending;
        }
        doors.passed += 1;
        Poll::Ready(doors.passed - 1)
    }
    pub fn passed(&self) -> u64 {
        self.0.lock().unwrap().passed
    }
}

#[derive(Debug)]
#[cfg_attr(blood, blood::visible)]
pub enum Late {
    Empty,
    Long { by: u64 },
}

/// A text and a list go in, an error that is data comes out.
#[cfg_attr(blood, blood::visible)]
pub async fn told_later(gate: &Gate, text: String, limit: u64) -> Result<String, Late> {
    gate.pass().await;
    match text.len() as u64 {
        0 => Err(Late::Empty),
        len if len > limit => Err(Late::Long { by: len - limit }),
        _ => Ok(text.to_uppercase()),
    }
}

/// A value of any type, kept while it waits.
#[cfg_attr(blood, blood::visible)]
pub async fn kept_later<T: Send + 'static>(gate: &Gate, value: T) -> T {
    gate.pass().await;
    value
}

#[cfg_attr(blood, blood::visible)]
pub async fn panics_later(gate: &Gate) -> u64 {
    gate.pass().await;
    panic!("behind the gate")
}

/// A list next to a borrow.
#[cfg_attr(blood, blood::visible)]
pub async fn beside_later(text: &str) -> (&str, Vec<String>) {
    crate::shapes::beside::beside_text(text)
}

#[cfg_attr(blood, blood::visible)]
pub async fn beside_taken_later(one: (u32, crate::shapes::fields::FieldPart)) -> u32 {
    one.0 + one.1.number()
}

/// Rust changes a copy, and the caller has it back after the wait.
#[cfg_attr(blood, blood::visible)]
pub async fn changed_data_later(note: &mut crate::shapes::changed::ChangedNote, count: &mut u64) -> usize {
    std::future::ready(()).await;
    note.lines.push(count.to_string());
    *count += 1;
    note.lines.len()
}

/// What the list borrows stays for as long as the operation, and what comes out of that is a copy.
#[cfg_attr(blood, blood::visible)]
pub async fn picked_later<'a>(gate: &Gate, all: &'a [(&'a str, u32)], names: Vec<&str>) -> Vec<&'a str> {
    gate.pass().await;
    all.iter().filter(|(text, n)| *n > 1 && names.contains(text)).map(|(text, _)| *text).collect()
}

/// Runs on, with a borrow in a tuple.
#[cfg_attr(blood, blood::visible)]
pub async fn beside_waits((text, n): (&str, u32)) -> String {
    text.repeat(n as usize)
}
