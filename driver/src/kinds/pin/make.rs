//! What the wrapper writes around what is pinned.

/// What stands before and after an expression.
#[derive(Clone, Default)]
pub struct Around(pub String, pub String);

impl Around {
    pub(super) fn call(function: &str) -> Around {
        Around(format!("rt::{function}("), ")".into())
    }

    /// The same for each value in an `Option` or a `Result`.
    pub(super) fn of_each(self) -> Around {
        Around(String::new(), format!(".map(|of| {})", self.put("of")))
    }

    pub fn put(&self, expression: &str) -> String {
        format!("{}{expression}{}", self.0, self.1)
    }

    /// This around what stands around `inner` already.
    pub fn with(&self, inner: (String, String)) -> (String, String) {
        (format!("{}{}", self.0, inner.0), format!("{}{}", inner.1, self.1))
    }
}
