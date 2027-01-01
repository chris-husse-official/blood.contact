//! What tasks tell each other, and the values that they share.

use tokio::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard, mpsc, watch};
use tokio::task::JoinSet;
use tokio_stream::wrappers::ReceiverStream;

pub use std::ops::{Deref, DerefMut};
pub use tokio_stream::StreamExt;

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::Notify;
#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::OwnedSemaphorePermit;
#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::Semaphore;
#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::SemaphorePermit;
#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::TryAcquireError;
#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::mpsc::error::TryRecvError;
#[cfg_attr(blood, blood::expose)]
pub use tokio::task::AbortHandle;
#[cfg_attr(blood, blood::expose)]
pub use tokio_util::sync::CancellationToken;
#[cfg_attr(blood, blood::expose)]
pub use tokio_util::sync::DropGuard;

#[cfg_attr(blood, blood::expose)]
pub type Shared<T> = RwLock<T>;
#[cfg_attr(blood, blood::expose(traits = [Deref]))]
pub type SharedRead<'a, T> = RwLockReadGuard<'a, T>;
#[cfg_attr(blood, blood::expose(traits = [Deref, DerefMut]))]
pub type SharedWrite<'a, T> = RwLockWriteGuard<'a, T>;

#[cfg_attr(blood, blood::expose)]
pub type Jobs<T> = JoinSet<T>;

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::mpsc::channel;
#[cfg_attr(blood, blood::expose)]
pub type Sender<T> = mpsc::Sender<T>;
#[cfg_attr(blood, blood::expose)]
pub type Receiver<T> = mpsc::Receiver<T>;
#[cfg_attr(blood, blood::expose(methods = [new, close, next], traits = [StreamExt]))]
pub type Received<T> = ReceiverStream<T>;

#[cfg_attr(blood, blood::expose)]
pub use tokio::sync::watch::channel as watch;
#[cfg_attr(blood, blood::expose)]
pub type WatchSender<T> = watch::Sender<T>;
#[cfg_attr(blood, blood::expose)]
pub type WatchReceiver<T> = watch::Receiver<T>;
#[cfg_attr(blood, blood::expose(traits = [Deref]))]
pub type Watched<'a, T> = watch::Ref<'a, T>;
