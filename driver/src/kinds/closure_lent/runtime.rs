//! Rust source that is pasted into the crate for closures that are lent.

pub const SOURCE: &str = r#"
    /// Sets the mark of a closure for the time in which it runs. Blood's closures may change what they capture, so
    /// one that Rust may share or copy must not start again before it has ended.
    struct Running<'a>(&'a rt::cell::Cell<bool>);

    impl<'a> Running<'a> {
        #[inline(always)]
        fn new(mark: &'a rt::cell::Cell<bool>) -> Self {
            if mark.replace(true) {
                rt::panic!("a closure from Blood is called while it runs");
            }
            Running(mark)
        }
    }

    impl rt::ops::Drop for Running<'_> {
        #[inline(always)]
        fn drop(&mut self) {
            self.0.set(false);
        }
    }

    /// Makes a closure borrow the mark, too, if it has no other use for it.
    #[inline(always)]
    fn borrowed(_: &rt::cell::Cell<bool>) {}
"#;
