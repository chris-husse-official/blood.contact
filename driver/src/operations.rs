//! The other way to call a function that returns a future: start it, and wait for it later.
//!
//! ```text
//! __blood_<crate>__0start_<Owner>__<name>(<arguments>) -> Reply            // `word` is the operation
//! __blood_<crate>__0wait_<Owner>__<name>(out, <slots>, operation) -> Reply // ends the operation; as the call itself
//! __blood_<crate>__0wait_for(operation, nanoseconds) -> Reply              // `word`: whether it has finished
//! __blood_<crate>__0cancel(operation) -> Reply                             // ends the operation
//! ```
//!
//! An operation belongs to one caller, who ends it once, and uses it from one thread at a time. The objects it was
//! started with as `&T` have to stay until it has ended, and nobody may even read an object or a slice that it was started
//! with as `&mut`. Nothing else is borrowed: a text or a `&` slice is copied.
//!
//! The operation and its future live in one block. A small task that the runtime runs, and that owns a half of the
//! block, polls the future there. So the caller can drop the future itself, at any time, and be sure that nothing
//! uses what it borrows any more. That the task goes on a little longer in the runtime does no harm.
//!
//! How an operation ends, whatever the crate's runtime does:
//!
//! - The future is ready: its value waits for `wait`.
//! - It panics, or its drop does: `wait` gives status 2, and the runtime does not notice.
//! - The runtime drops the task, as it does when it shuts down: `wait` panics, which is status 2.
//! - `cancel`: the future is dropped at its last `.await`, in the caller's thread, with the runtime at hand. If it is
//!   being polled, `cancel` waits until it gets to the next `.await`.

use crate::subset::{Crate, Function, Shape, Start};
use crate::wrappers::{
    Argument, argument, buffers, call, declared_arguments, extern_function, future, in_registers, needs_out,
    prepared, sized_function, slots, stored, types,
};
use std::fmt::Write;

const PRELUDE: &str = r#"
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
        let operation = Arc::new(Operation {
            head: Head {
                calls: &Operation::<F, S>::CALLS,
                finished: AtomicBool::new(false),
                waiter: Mutex::new(rt::option::Option::None),
            },
            progress: Mutex::new(Progress { step: Step::Running(future), task: rt::option::Option::None }),
            store,
        });
        begin(Task(operation.clone()));
        Reply { status: 0, word: Arc::into_raw(operation) as usize as u64 }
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
        if finished() || nanoseconds == 0 {
            return finished();
        }
        let end = rt::time::Instant::now().checked_add(rt::time::Duration::from_nanos(nanoseconds));
        let unpark = Waker::from(Arc::new(Unpark(rt::thread::current())));
        *lock(&head.waiter) = rt::option::Option::Some(unpark);
        while !finished() {
            match end.map(|end| end.saturating_duration_since(rt::time::Instant::now())) {
                rt::option::Option::Some(left) if left.is_zero() => return false,
                rt::option::Option::Some(left) => rt::thread::park_timeout(left),
                rt::option::Option::None => rt::thread::park(),
            }
        }
        true
    }

    /// The number of the first operation that has finished, from 1, or 0.
    fn first(operations: &[u64]) -> u64 {
        let ended = |operation: &u64| unsafe { head(*operation) }.finished.load(Ordering::Acquire);
        operations.iter().position(ended).map_or(0, |i| i as u64 + 1)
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

/// What works for every operation, or for several: also the keys in the view.
pub const SHARED: [&str; 5] = ["wait_for", "cancel", "first", "listen", "leave"];

/// The wrappers for all functions that can be started, and what they need. Nothing if there is none.
pub fn operations(krate: &Crate) -> String {
    let mut source = String::new();
    for f in &krate.functions {
        let Some((awaited, start)) = f.awaited.as_ref().and_then(|a| Some((a, a.start.as_ref()?))) else {
            continue;
        };
        if source.is_empty() {
            source += PRELUDE;
            let _ = write!(
                source,
                "
    fn block_on<F: rt::future::Future>(future: F) -> F::Output {{
        {}(future)
    }}

    fn spawn(task: impl rt::future::Future<Output = ()> + rt::marker::Send + 'static) {{
        {}(task)
    }}
",
                awaited.block_on, start.spawn
            );
            source += &begin(krate);
            let [wait_for, cancel, first, listen, leave] = shared_symbols(krate);
            let word = "Reply { status: 0, word: wait_for(unsafe { head(operation) }, nanoseconds) as u64 }";
            let declared = ["operation: u64", "nanoseconds: u64"].map(String::from);
            source += &extern_function(&wait_for, &declared, &format!("            {word}\n"));
            source += &extern_function(&cancel, &declared[..1], "            cancel(operation)\n");
            let all = "unsafe { slice(operations, count as usize) }";
            let given = ["operations: *const u64", "count: u64"].map(String::from);
            let word = format!("            Reply {{ status: 0, word: first({all}) }}\n");
            source += &extern_function(&first, &given, &word);
            let bell = ["ring: extern \"C\" fn(u64, *mut rt::ffi::c_void)", "context: *mut rt::ffi::c_void"];
            let declared = [&given[..], &bell.map(String::from)].concat();
            let word = format!("            Reply {{ status: 0, word: listen({all}, ring, context) }}\n");
            source += &extern_function(&listen, &declared, &word);
            let declared = [&given[..], &["bell: u64".into()]].concat();
            let body =
                format!("            unsafe {{ leave({all}, bell) }}; Reply {{ status: 0, word: 0 }}\n");
            source += &extern_function(&leave, &declared, &body);
        }
        source += &start_wrapper(f, start, krate);
        source += &wait_wrapper(f, start);
    }
    source
}

/// Of the functions that work for every operation.
pub fn shared_symbols(krate: &Crate) -> [String; 5] {
    SHARED.map(|name| format!("__blood_{}__0{name}", krate.name))
}

/// Hands a new operation to the runtime. If the crate can get the thread ready for that, the future first goes to where it
/// waits: whoever has started an operation can rely on that, as after a call in Rust that returns a future. One that ends
/// there needs no task. The task asks a future again that has not, so no wake is lost.
fn begin(krate: &Crate) -> String {
    let Some(enter) = &krate.enter else {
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

fn start_wrapper(function: &Function, start: &Start, krate: &Crate) -> String {
    let kept = |(i, (_, shape)): (usize, &(String, Shape))| {
        let argument = argument(i, shape);
        // Blood uses neither the object nor the elements until the operation has ended.
        if start.taken.contains(&i) {
            return argument;
        }
        // A copy of what is behind a `&`, or of what may be there.
        let optional = shape.optional();
        let copied = |plain: String, optionally: &str, passed: &str| match optional {
            Some(_) => (format!(" let a{i} = a{i}.map({optionally});"), format!("a{i}.{passed}()")),
            // The exact type: a parameter `impl Trait` takes a `&str` and may not take a `&String`.
            None if passed == "as_deref" => (format!(" let a{i} = {plain};"), format!("&a{i}[..]")),
            None => (format!(" let a{i} = {plain};"), format!("&a{i}")),
        };
        let (more, passed) = match optional.unwrap_or(shape) {
            Shape::Str => {
                copied(format!("rt::string::String::from(a{i})"), "rt::string::String::from", "as_deref")
            }
            Shape::Slice { .. } => copied(format!("copied(a{i})"), "copied", "as_deref"),
            // The wrapper has made a copy already.
            Shape::Ref { to, .. } if in_registers(to).is_some() => return argument,
            Shape::Ref { to, .. } if matches!(**to, Shape::Object(_)) && !start.lent.contains(&i) => {
                copied(format!("*a{i}"), "|a| *a", "as_ref")
            }
            // The operation has a copy of any value.
            &Shape::Value { of, list, .. } => {
                return self::argument(i, &Shape::Value { of, owned: true, list });
            }
            Shape::Ref { to, .. } if matches!(**to, Shape::Value { .. }) => {
                let Shape::Value { of, list, .. } = **to else { unreachable!("it is one") };
                let to = Box::new(Shape::Value { of, owned: true, list });
                return self::argument(i, &Shape::Ref { mutable: false, to });
            }
            Shape::Scalar(_) | Shape::Plain(_) | Shape::Object(_) | Shape::Ref { .. } => return argument,
            // The wrapper has made these, and the operation takes them with it.
            Shape::String
            | Shape::Vec(_)
            | Shape::Nested(_)
            | Shape::Closure(_)
            | Shape::Element { .. }
            | Shape::Values { .. }
            | Shape::Rows(_) => return argument,
            Shape::Message { .. } | Shape::Copied(_) | Shape::Cow(_) | Shape::Definition(_) => {
                unreachable!("refused as a parameter")
            }
        };
        Argument { prepared: argument.prepared + &more, passed, ..argument }
    };
    let arguments: Vec<_> = function.parameters.iter().enumerate().map(kept).collect();
    let declared = declared_arguments(function, &arguments);
    let mut slots_of = String::new();
    for (i, object) in slots(function).enumerate() {
        let _ = writeln!(slots_of, "            let slot{i} = slots[{i}].cast::<{}>();", object.path);
    }
    let body = format!(
        "{}{}            start({}, move |value, out, slots| {{\n{}{slots_of}{}            }})\n",
        types(function),
        prepared(function, &arguments),
        future(function, &call(function, &arguments)),
        buffers(function),
        stored(function)
    );
    if function.elements.is_empty() {
        extern_function(&start.symbol, &declared, &body)
    } else {
        sized_function(&start.symbol, function, krate, &declared, &body)
    }
}

/// The operation knows the types of its result, and those of the slots may have parameters: they are any pointers here.
fn wait_wrapper(function: &Function, start: &Start) -> String {
    let mut declared: Vec<_> = needs_out(function).then(|| "out: *mut u64".into()).into_iter().collect();
    declared.extend(slots(function).enumerate().map(|(i, _)| format!("slot{i}: *mut u8")));
    declared.push("operation: u64".into());
    let out = if needs_out(function) { "out" } else { "rt::ptr::null_mut()" };
    let slots: Vec<_> = slots(function).enumerate().map(|(i, _)| format!("slot{i}")).collect();
    let body = format!("            unsafe {{ wait(operation, {out}, &[{}]) }}\n", slots.join(", "));
    extern_function(&start.wait, &declared, &body)
}
