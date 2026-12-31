//! tokio's channels and locks for values of any type. The crate only gives them names, and tasks that pass values on.

use tokio::sync::{Notify, broadcast, mpsc, oneshot, watch};

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::mpsc::channel;

#[cfg_attr(blood, blood::expose)]
pub type Sender<T> = mpsc::Sender<T>;

#[cfg_attr(blood, blood::expose)]
pub type Receiver<T> = mpsc::Receiver<T>;

/// Why `try_recv` gives nothing.
#[cfg_attr(blood, blood::expose)]
pub use mpsc::error::TryRecvError as NotYet;

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::oneshot::channel as once;

#[cfg_attr(blood, blood::expose)]
pub type OnceSender<T> = oneshot::Sender<T>;

#[cfg_attr(blood, blood::expose)]
pub type OnceReceiver<T> = oneshot::Receiver<T>;

/// `send` drops a value that nobody waits for. This one gives it back.
#[cfg_attr(blood, blood::visible)]
pub fn offer<T>(to: &Sender<T>, value: T) -> Option<T> {
    to.try_send(value).err().map(|error| error.into_inner())
}

/// Waits for the one value.
#[cfg_attr(blood, blood::visible)]
pub async fn answer<T>(from: OnceReceiver<T>) -> Option<T> {
    from.await.ok()
}

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::watch::channel as watched;

#[cfg_attr(blood, blood::expose)]
pub type WatchSender<T> = watch::Sender<T>;

#[cfg_attr(blood, blood::expose)]
pub type WatchReceiver<T> = watch::Receiver<T>;

/// A copy of the value that is there now.
#[cfg_attr(blood, blood::visible)]
pub fn latest<T: Clone>(from: &mut WatchReceiver<T>) -> T {
    from.borrow_and_update().clone()
}

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::broadcast::channel as broadcast;

#[cfg_attr(blood, blood::expose)]
pub type BroadcastSender<T> = broadcast::Sender<T>;

#[cfg_attr(blood, blood::expose)]
pub type BroadcastReceiver<T> = broadcast::Receiver<T>;

/// Why `recv` gives nothing: it is over, or it has missed some.
#[cfg_attr(blood, blood::expose)]
pub use broadcast::error::RecvError as Missed;

/// A value that one task at a time has.
#[cfg_attr(blood, blood::expose)]
pub type Shared<T> = tokio::sync::Mutex<T>;

#[cfg_attr(blood, blood::expose)]
pub type SharedGuard<'a, T> = tokio::sync::MutexGuard<'a, T>;

#[cfg_attr(blood, blood::visible)]
pub fn seen<'g, T>(guard: &'g SharedGuard<'_, T>) -> &'g T {
    guard
}

/// Puts another value there and gives back the one before.
#[cfg_attr(blood, blood::visible)]
pub fn put<T>(guard: &mut SharedGuard<'_, T>, value: T) -> T {
    std::mem::replace(&mut **guard, value)
}

/// A task of Rust that passes everything on.
#[cfg_attr(blood, blood::visible)]
pub fn relay<T: Send + 'static>(mut from: Receiver<T>, to: Sender<T>) {
    crate::spawn(async move {
        while let Some(value) = from.recv().await {
            if to.send(value).await.is_err() {
                break;
            }
        }
    });
}

/// The same, but it drops every other value, on the thread of the runtime that has it.
#[cfg_attr(blood, blood::visible)]
pub fn relay_half<T: Send + 'static>(mut from: Receiver<T>, to: Sender<T>) {
    crate::spawn(async move {
        let mut is_kept = true;
        while let Some(value) = from.recv().await {
            if is_kept && to.send(value).await.is_err() {
                break;
            }
            is_kept = !is_kept;
        }
    });
}

/// The bytes that `malloc` has given out and not got back. 0 where that is not known.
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

/// The same values the other way round, once `gate` lets the caller in. An operation has them until then.
#[cfg_attr(blood, blood::visible)]
pub async fn turned<T: Send + 'static>(mut values: Vec<T>, gate: &Notify) -> Vec<T> {
    gate.notified().await;
    values.reverse();
    values
}
