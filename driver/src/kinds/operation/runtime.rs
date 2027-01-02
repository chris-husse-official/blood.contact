//! Rust source that is pasted into a crate with functions that can be started: an operation, its task, and who waits for it.

use super::local;

pub const SOURCE: &str = r#"
    use self::rt::sync::atomic::{AtomicBool, Ordering};
    use self::rt::sync::{Arc, Mutex, MutexGuard};
    use self::rt::task::{Context, Poll, Wake, Waker};

    /// The elements of a slice are plain data without a drop, but they need not be `Clone`.
    fn copied<T>(slice: &[T]) -> rt::vec::Vec<T> {
        let mut copy = rt::vec::Vec::with_capacity(slice.len());
        unsafe {
            rt::ptr::copy_nonoverlapping(slice.as_ptr(), copy.as_mut_ptr(), slice.len());
            copy.set_len(slice.len());
        }
        copy
    }

    /// Nothing panics while it holds a lock, except where that is caught.
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(rt::sync::PoisonError::into_inner)
    }

    /// Whether `call` came to its end.
    fn survives(call: impl rt::ops::FnOnce()) -> bool {
        guard(|| { call(); Reply { status: 0, word: 0 } }).status == 0
    }

    /// The part of an operation that says nothing about the type of its future, which has no name.
    #[repr(C)]
    struct Head {
        calls: &'static Calls,
        /// Set once, after the future is gone.
        finished: AtomicBool,
        waiter: Mutex<rt::option::Option<Waker>>,
    }

    /// Each takes a pointer that [`start`] has made.
    struct Calls {
        /// The result, once, after the operation has finished.
        result: unsafe fn(*const Head, *mut u64, &[*mut u8]) -> Reply,
        /// Drops the future or the result. Says whether that went well.
        clear: unsafe fn(*const Head) -> bool,
        /// Gives up the caller's half of the block.
        free: unsafe fn(*const Head),
    }

    enum Step<F: rt::future::Future> {
        /// Stays at this address until it is dropped here: see [`Progress::set`].
        Running(F),
        Ready(F::Output),
        Panicked,
        Lost,
        Gone,
    }

    struct Progress<F: rt::future::Future> {
        step: Step<F>,
        /// Wakes the task.
        task: rt::option::Option<Waker>,
    }

    impl<F: rt::future::Future> Progress<F> {
        /// Drops what is there, in place. Says whether that went well.
        fn set(&mut self, step: Step<F>) -> bool {
            let place: *mut Step<F> = &mut self.step;
            unsafe {
                let dropped = survives(|| rt::ptr::drop_in_place(place));
                place.write(step);
                dropped
            }
        }
    }

    #[repr(C)]
    struct Operation<F: rt::future::Future, S> {
        head: Head,
        progress: Mutex<Progress<F>>,
        store: S,
    }

    impl<F, S> Operation<F, S>
    where
        F: rt::future::Future,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply,
    {
        const CALLS: Calls = Calls { result: Self::result, clear: Self::clear, free: Self::free };

        fn finish(&self, mut progress: MutexGuard<'_, Progress<F>>, step: Step<F>) {
            if !progress.set(step) {
                progress.set(Step::Panicked);
            }
            progress.task = rt::option::Option::None;
            rt::mem::drop(progress);
            self.head.finished.store(true, Ordering::Release);
            // Either the waiter has seen `finished`, or its waker is here.
            let waiter = lock(&self.head.waiter).take();
            if let rt::option::Option::Some(waiter) = waiter {
                waiter.wake();
            }
        }

        unsafe fn result(head: *const Head, out: *mut u64, slots: &[*mut u8]) -> Reply {
            let operation = unsafe { &*head.cast::<Self>() };
            let mut progress = lock(&operation.progress);
            // It has finished, so this moves no future.
            let step = rt::mem::replace(&mut progress.step, Step::Gone);
            rt::mem::drop(progress);
            match step {
                Step::Ready(value) => (operation.store)(value, out, slots),
                Step::Lost => rt::panic!("the runtime has dropped an operation that Blood waits for"),
                _ => PANICKED,
            }
        }

        unsafe fn clear(head: *const Head) -> bool {
            let operation = unsafe { &*head.cast::<Self>() };
            let mut progress = lock(&operation.progress);
            let dropped = progress.set(Step::Gone);
            let task = progress.task.take();
            rt::mem::drop(progress);
            // The task sees that there is nothing left to do, and ends.
            if let rt::option::Option::Some(task) = task {
                task.wake();
            }
            dropped
        }

        unsafe fn free(head: *const Head) {
            rt::mem::drop(unsafe { Arc::from_raw(head.cast::<Self>()) });
        }
    }

    /// The task in the runtime.
    struct Task<F, S>(Arc<Operation<F, S>>)
    where
        F: rt::future::Future,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply;

    impl<F, S> rt::future::Future for Task<F, S>
    where
        F: rt::future::Future,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply,
    {
        type Output = ();

        fn poll(self: rt::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
            let mut progress = lock(&self.0.progress);
            let Step::Running(future) = &mut progress.step else { return Poll::Ready(()) };
            // It is in the block of the `Arc`, and nothing moves it out.
            let future = unsafe { rt::pin::Pin::new_unchecked(future) };
            let polled = rt::panic::catch_unwind(rt::panic::AssertUnwindSafe(|| future.poll(context)));
            let step = match polled {
                rt::result::Result::Ok(Poll::Ready(value)) => Step::Ready(value),
                rt::result::Result::Ok(Poll::Pending) => {
                    let waker = context.waker();
                    if !progress.task.as_ref().is_some_and(|task| task.will_wake(waker)) {
                        progress.task = rt::option::Option::Some(waker.clone());
                    }
                    return Poll::Pending;
                }
                rt::result::Result::Err(payload) => {
                    panicked(payload);
                    Step::Panicked
                }
            };
            self.0.finish(progress, step);
            Poll::Ready(())
        }
    }

    impl<F, S> rt::ops::Drop for Task<F, S>
    where
        F: rt::future::Future,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply,
    {
        fn drop(&mut self) {
            let progress = lock(&self.0.progress);
            if let Step::Running(_) = progress.step {
                self.0.finish(progress, Step::Lost);
            }
        }
    }

    fn start<F, S>(future: F, store: S) -> Reply
    where
        F: rt::future::Future + rt::marker::Send + 'static,
        F::Output: rt::marker::Send,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply + rt::marker::Send + rt::marker::Sync + 'static,
    {
        let operation = operation(future, store);
        begin(Task(operation.clone()));
        Reply { status: 0, word: Arc::into_raw(operation) as usize as u64 }
    }

    /// One that has not begun.
    fn operation<F, S>(future: F, store: S) -> Arc<Operation<F, S>>
    where
        F: rt::future::Future,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply,
    {
        Arc::new(Operation {
            head: Head {
                calls: &Operation::<F, S>::CALLS,
                finished: AtomicBool::new(false),
                waiter: Mutex::new(rt::option::Option::None),
            },
            progress: Mutex::new(Progress { step: Step::Running(future), task: rt::option::Option::None }),
            store,
        })
    }

    /// The caller's half of an operation that it has ended.
    struct Ended(*const Head);

    impl rt::ops::Drop for Ended {
        fn drop(&mut self) {
            unsafe {
                let calls = (*self.0).calls;
                // Only if waiting for it has panicked. Without its future it uses nothing that it borrows.
                if !(*self.0).finished.load(Ordering::Acquire) {
                    (calls.clear)(self.0);
                }
                (calls.free)(self.0);
            }
        }
    }

    unsafe fn head<'a>(operation: u64) -> &'a Head {
        unsafe { &*(operation as usize as *const Head) }
    }

    unsafe fn wait(operation: u64, out: *mut u64, slots: &[*mut u8]) -> Reply {
        let ended = Ended(operation as usize as *const Head);
        let head = unsafe { head(operation) };
        if !head.finished.load(Ordering::Acquire) {
            // The runtime waits, because one without threads of its own only works while it does.
            block_on(rt::future::poll_fn(|context| {
                go_on(context);
                let mut waiter = lock(&head.waiter);
                if head.finished.load(Ordering::Acquire) {
                    return Poll::Ready(());
                }
                *waiter = rt::option::Option::Some(context.waker().clone());
                Poll::Pending
            }));
        }
        unsafe { (head.calls.result)(ended.0, out, slots) }
    }

    struct Unpark(rt::thread::Thread);

    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    fn wait_for(head: &Head, nanoseconds: u64) -> bool {
        let finished = || head.finished.load(Ordering::Acquire);
        if finished() {
            return true;
        }
        if nanoseconds == 0 {
            go_on_with(Waker::noop());
            return finished();
        }
        if rt::cfg!(target_family = "wasm") {
            return first_within(&[head as *const Head as usize as u64], nanoseconds) != 0;
        }
        let end = rt::time::Instant::now().checked_add(rt::time::Duration::from_nanos(nanoseconds));
        let unpark = Waker::from(Arc::new(Unpark(rt::thread::current())));
        *lock(&head.waiter) = rt::option::Option::Some(unpark.clone());
        loop {
            go_on_with(&unpark);
            if finished() {
                return true;
            }
            match end.map(|end| end.saturating_duration_since(rt::time::Instant::now())) {
                rt::option::Option::Some(left) if left.is_zero() => return false,
                rt::option::Option::Some(left) => rt::thread::park_timeout(left),
                rt::option::Option::None => rt::thread::park(),
            }
        }
    }

    /// The number of the first operation that has finished, from 1, or 0.
    fn first(operations: &[u64]) -> u64 {
        let ended = |operation: &u64| unsafe { head(*operation) }.finished.load(Ordering::Acquire);
        operations.iter().position(ended).map_or(0, |i| i as u64 + 1)
    }

    /// The same, after those of this thread have gone on: they ring `bell`, if it is not 0.
    unsafe fn look(operations: &[u64], bell: u64) -> u64 {
        if bell == 0 {
            go_on_with(Waker::noop());
        } else {
            let bell = bell as usize as *const Bell;
            // The caller has it until it leaves. This is one more.
            unsafe { Arc::increment_strong_count(bell) };
            go_on_with(&Waker::from(unsafe { Arc::from_raw(bell) }));
        }
        first(operations)
    }

    /// Waits until [`first`] finds one, or until `nanoseconds` have gone by if they are not `u64::MAX`, and gives what it finds.
    /// The runtime waits: where nobody has threads, the operations only go on while it does. Nothing wakes it there at the end of
    /// the time, so it looks again and again.
    fn first_within(operations: &[u64], nanoseconds: u64) -> u64 {
        let end = (nanoseconds != u64::MAX).then(|| (rt::time::Instant::now(), rt::time::Duration::from_nanos(nanoseconds)));
        let found = block_on(rt::future::poll_fn(|context| {
            for operation in operations {
                let waiter = rt::option::Option::Some(context.waker().clone());
                *lock(&unsafe { head(*operation) }.waiter) = waiter;
            }
            go_on(context);
            let found = first(operations);
            if let (0, rt::option::Option::Some((start, all))) = (found, &end) {
                if start.elapsed() < *all {
                    context.waker().wake_by_ref();
                    return Poll::Pending;
                }
            } else if found == 0 {
                return Poll::Pending;
            }
            Poll::Ready(found)
        }));
        for operation in operations {
            let waiter = lock(&unsafe { head(*operation) }.waiter).take();
            rt::mem::drop(waiter);
        }
        found
    }

    /// Rings for a thread of the caller's that waits for several operations, in a way of its own.
    #[repr(C)]
    struct Bell {
        /// The caller's: its address says which bell it is.
        word: rt::sync::atomic::AtomicU32,
        ring: extern "C" fn(u64, *mut rt::ffi::c_void),
        context: *mut rt::ffi::c_void,
    }

    /// `ring` may be called on every thread: see [`listen`].
    unsafe impl rt::marker::Send for Bell {}
    unsafe impl rt::marker::Sync for Bell {}

    impl Wake for Bell {
        /// The word stays until this returns, even if the caller has left meanwhile.
        fn wake(self: Arc<Self>) {
            (self.ring)(&self.word as *const _ as usize as u64, self.context);
        }
    }

    /// `ring` is called, on any thread, with the address of a word that is 0 at first, once for each of these that ends
    /// from now on. One that has ended before is seen by [`first`] after this.
    fn listen(
        operations: &[u64],
        ring: extern "C" fn(u64, *mut rt::ffi::c_void),
        context: *mut rt::ffi::c_void,
    ) -> u64 {
        let bell = Arc::new(Bell { word: rt::sync::atomic::AtomicU32::new(0), ring, context });
        for operation in operations {
            let waiter = Waker::from(bell.clone());
            *lock(&unsafe { head(*operation) }.waiter) = rt::option::Option::Some(waiter);
        }
        Arc::into_raw(bell) as usize as u64
    }

    /// The caller waits no more, and has nothing to do with the bell from here on.
    unsafe fn leave(operations: &[u64], bell: u64) {
        for operation in operations {
            let waiter = lock(&unsafe { head(*operation) }.waiter).take();
            rt::mem::drop(waiter);
        }
        rt::mem::drop(unsafe { Arc::from_raw(bell as usize as *const Bell) });
    }

    fn cancel(operation: u64) -> Reply {
        let ended = Ended(operation as usize as *const Head);
        let head = unsafe { head(operation) };
        let clear = || unsafe { (head.calls.clear)(ended.0) };
        // The drop of a future may need the runtime.
        let dropped = if head.finished.load(Ordering::Acquire) { clear() } else { block_on(async { clear() }) };
        if dropped { Reply { status: 0, word: 0 } } else { PANICKED }
    }
"#;

/// How the crate runs futures, by the paths of its marked functions.
pub fn of_crate(block_on: &str, spawn: &str, enter: Option<&str>) -> String {
    let given = format!(
        "
    fn block_on<F: rt::future::Future>(future: F) -> F::Output {{
        {block_on}(future)
    }}

    fn spawn(task: impl rt::future::Future<Output = ()> + rt::marker::Send + 'static) {{
        {spawn}(task)
    }}
"
    );
    given + &begin(enter) + local::SOURCE + &local::begin(enter)
}

/// Hands a new operation to the runtime. If the crate can get the thread ready for that, the future first goes to where it
/// waits: whoever has started an operation can rely on that, as after a call in Rust that returns a future. One that ends
/// there needs no task. The task asks a future again that has not, so no wake is lost.
fn begin(enter: Option<&str>) -> String {
    let Some(enter) = enter else {
        return "
    fn begin(task: impl rt::future::Future<Output = ()> + rt::marker::Send + 'static) {
        spawn(task)
    }
"
        .into();
    };
    format!(
        "
    fn begin(mut task: impl rt::future::Future<Output = ()> + rt::marker::Unpin + rt::marker::Send + 'static) {{
        {enter}();
        let mut context = Context::from_waker(Waker::noop());
        if rt::pin::Pin::new(&mut task).poll(&mut context).is_pending() {{
            spawn(task);
        }}
    }}
"
    )
}
