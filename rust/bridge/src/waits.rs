//! `async` functions, on a runtime of std alone. Nothing here takes time: what waits, waits for a gate that the test opens.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

struct Unpark(Thread);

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
        poll_fn(|context| {
            let mut doors = self.0.lock().unwrap();
            if !doors.is_open {
                doors.waiting.push(context.waker().clone());
                return Poll::Pending;
            }
            doors.passed += 1;
            Poll::Ready(doors.passed - 1)
        })
        .await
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
