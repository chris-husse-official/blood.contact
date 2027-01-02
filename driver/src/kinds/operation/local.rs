//! Operations whose future is not `Send`.
//!
//! No runtime gets one: it stays on the thread that has started it, where Blood keeps the operation too. It goes on whenever
//! that thread waits for something of the crate, asks for the state of an operation, or waits for several. Each of these
//! first polls all that the thread has, with a waker of its own, so nothing is lost when the next one has another waker. The
//! runtime is at hand meanwhile, as `block_on` has it.

/// Rust source, next to that of [`super::runtime`].
pub const SOURCE: &str = r#"
    rt::thread_local! {
        static LOCAL: rt::cell::RefCell<rt::vec::Vec<rt::pin::Pin<rt::boxed::Box<dyn rt::future::Future<Output = ()>>>>> =
            const { rt::cell::RefCell::new(rt::vec::Vec::new()) };
    }

    fn start_local<F, S>(future: F, store: S) -> Reply
    where
        F: rt::future::Future + 'static,
        S: rt::ops::Fn(F::Output, *mut u64, &[*mut u8]) -> Reply + 'static,
    {
        let operation = operation(future, store);
        begin_local(Task(operation.clone()));
        Reply { status: 0, word: Arc::into_raw(operation) as usize as u64 }
    }

    fn keep_local(task: impl rt::future::Future<Output = ()> + 'static) {
        LOCAL.with_borrow_mut(|tasks| tasks.push(rt::boxed::Box::pin(task)));
    }

    /// Polls what this thread has. Nothing is borrowed meanwhile: a future can call Blood, which can start more, or wait.
    fn go_on(context: &mut Context<'_>) {
        let mut all = rt::vec::Vec::new();
        loop {
            let mut tasks = LOCAL.take();
            if tasks.is_empty() {
                break;
            }
            tasks.retain_mut(|task| task.as_mut().poll(context).is_pending());
            all.append(&mut tasks);
        }
        if !all.is_empty() {
            LOCAL.set(all);
        }
    }

    /// The same for a thread that does not wait in the runtime.
    fn go_on_with(waker: &Waker) {
        if LOCAL.with_borrow(|tasks| tasks.is_empty()) {
            return;
        }
        block_on(rt::future::poll_fn(|_| {
            go_on(&mut Context::from_waker(waker));
            Poll::Ready(())
        }));
    }

    /// Waits for a call that is no operation, which may need one of this thread to go on.
    fn wait_with_local<F: rt::future::Future>(future: F) -> F::Output {
        let mut future = rt::pin::pin!(future);
        block_on(rt::future::poll_fn(|context| {
            go_on(context);
            future.as_mut().poll(context)
        }))
    }
"#;

/// Begins one, as [`super::runtime`] does it with others.
pub fn begin(enter: Option<&str>) -> String {
    let Some(enter) = enter else {
        return "
    fn begin_local(task: impl rt::future::Future<Output = ()> + 'static) {
        keep_local(task)
    }
"
        .into();
    };
    format!(
        "
    fn begin_local(mut task: impl rt::future::Future<Output = ()> + rt::marker::Unpin + 'static) {{
        {enter}();
        let mut context = Context::from_waker(Waker::noop());
        if rt::pin::Pin::new(&mut task).poll(&mut context).is_pending() {{
            keep_local(task);
        }}
    }}
"
    )
}
