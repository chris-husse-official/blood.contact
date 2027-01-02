//! Its code in the wrapper.

use super::take::{Again, Polled};
use std::fmt::Write;

/// The argument for it.
pub const CONTEXT: &str = "context";

/// The future that asks until it is ready. `arguments` are those without the `Context`, and `call` writes the call with all of them.
pub fn future(polled: &Polled, arguments: &[String], call: impl Fn(Vec<String>) -> String) -> String {
    let (mut kept, mut all) = (String::new(), Vec::new());
    for (i, (argument, again)) in arguments.iter().zip(&polled.again).enumerate() {
        let (mutable, passed) = match again {
            Again::Copied => ("", format!("p{i}")),
            Again::Lent => ("mut ", format!("&mut *p{i}")),
            Again::MaybeLent => ("mut ", format!("p{i}.as_deref_mut()")),
        };
        let _ = write!(kept, "let {mutable}p{i} = {argument}; ");
        all.push(passed);
    }
    format!("{{ {kept}rt::future::poll_fn(move |{CONTEXT}| {}) }}", call(all))
}
