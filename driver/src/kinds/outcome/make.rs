//! Its code in the wrappers, and its part of the view.

use crate::encode::hand_over;
use crate::view::string;

/// An error of which only the text crosses, as a `String`.
pub const WORDS: usize = 3;

pub fn encode(has_display: bool, value: &str, at: usize) -> String {
    let format = if has_display { "{e}" } else { "{e:?}" };
    hand_over(at, &format!("text_of({value}, |e| rt::format!(\"{format}\")).into_bytes()"))
}

/// The statement that makes a `Result<Option<T>, E>` of the `Option<Result<T, E>>` that the call gives.
pub const TURNED: &str = "            let value = rt::option::Option::transpose(value);\n";

/// The statement for a `Result`, from the expressions that hand its value and its error to Blood.
pub fn stored(result: &str, error: &str) -> String {
    format!(
        "            match value {{\n                rt::result::Result::Ok(value) => {result}\n                \
         rt::result::Result::Err(value) => {error}\n            }}\n"
    )
}

/// An error that is a text, in the view.
pub fn definition(name: &str) -> String {
    format!(r#"{{"name": {}, "kind": "message"}}"#, string(name))
}

/// A `Result` inside of data, in the view.
pub fn json(ok: String, error: String) -> String {
    format!(r#"{{"kind": "result", "ok": {ok}, "error": {error}}}"#)
}
