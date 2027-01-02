//! The code of a wrapper that hands values to a closure of Blood's, and takes what it gives.

use super::waits::Waits;
use super::{Closure, Given, runtime};
use crate::encode::{REFUSED, decode, encode, is_tagged, words};
use crate::kinds::{closure_kept, closure_lent};
use crate::parcel;
use crate::subset::Shape;
use crate::wrappers::Argument;
use std::fmt::Write;
use std::sync::LazyLock;

/// What the wrappers of a crate with closures need.
pub const PRELUDE: &LazyLock<String> = &runtime::SOURCE;

/// The parameters of the wrapper for the closure `a`, and the closure that the wrapper passes on.
pub fn argument(a: &str, closure: &Closure) -> Argument {
    let argument = match closure.kept {
        None => closure_lent::make::argument(a, closure),
        Some(kept) => closure_kept::make::argument(a, closure, kept),
    };
    if !closure.is_optional {
        return argument;
    }
    // There is always one, so that the compiler knows its type.
    let Argument { declared, passed, .. } = argument;
    Argument { declared: format!("{declared}, {a}_is: u64"), passed: format!("given({a}_is, {passed})"), ..argument }
}

/// The body of the Rust closure, as far as it is written.
pub struct Body {
    pub source: String,
    /// The type of Blood's function.
    pub callback: String,
    /// The arguments for Blood's function.
    pub passed: Vec<String>,
}

impl Body {
    /// Turns what the closure gets into words, and makes room for what it gives.
    pub fn new(closure: &Closure) -> Self {
        let mut body = String::new();
        if closure.parameters.iter().any(|given| given.shape.has_stream()) {
            let _ = writeln!(body, "{}", parcel::KEPT);
        }
        let mut passed = Vec::new();
        let mut slots = 0;
        for (i, Given { shape, changed, put_into, .. }) in closure.parameters.iter().enumerate() {
            if let Some((before, after)) = put_into {
                let _ = writeln!(body, "let x{i} = {before}x{i}{after};");
            }
            let (count, first) = (words(shape), slots);
            // Behind a `&mut`, it is read like behind a `&`.
            let (read, value) = match changed {
                // A stream is written from a borrow.
                Some(_) if matches!(shape, Shape::Nested(_)) => (shape, format!("(&*x{i})")),
                Some(_) => (&Shape::Copied(Box::new(shape.clone())), format!("(&*x{i})")),
                None => (shape, format!("x{i}")),
            };
            let encoded = encode(read, &value, 0, &mut slots);
            for slot in first..slots {
                let _ = writeln!(body, "let mut slot{slot} = rt::mem::MaybeUninit::uninit();");
            }
            if count > 0 || first < slots {
                let _ = writeln!(
                    body,
                    "let w{i} = {{ let mut word = 0u64; let mut all = [0u64; {}]; let out = all.as_mut_ptr(); \
                     unsafe {{ {encoded}}} all[0] = word; all }};",
                    count.max(1)
                );
            }
            passed.extend((0..count).map(|k| format!("w{i}[{k}]")));
            passed.extend((first..slots).map(|slot| format!("address(&mut slot{slot})")));
            if changed.is_some() {
                passed.push(format!("rt::ptr::from_mut(x{i}) as usize as u64"));
            }
        }
        if closure.answers().any(|answer| answer.put.is_some()) {
            body += "let mut answer = rt::mem::MaybeUninit::uninit();\n";
            passed.push("address(&mut answer)".into());
        }
        if let Some(count) = closure.answers().filter(|answer| answer.in_room).map(|a| words(&a.shape)).max()
        {
            let _ = writeln!(body, "let mut room = [0u64; {count}];");
            passed.push("room.as_mut_ptr() as usize as u64".into());
        }
        Body { source: body, callback: String::new(), passed }
    }

    /// Calls Blood's function, `a`, with `context` as the last argument. Gives the C parameters for the two.
    pub fn call(&mut self, a: &str, closure: &Closure, context: String) -> String {
        let mut declared: Vec<_> = self.passed.iter().map(|_| "u64").collect();
        declared.push("*mut rt::ffi::c_void");
        self.passed.push(context);
        let _ = writeln!(self.source, "let reply = {a}({});", self.passed.join(", "));
        if closure.empties() {
            self.source += "if reply.status == 0 { emptied(); }\n";
        }
        self.callback = format!("extern \"C\" fn({}) -> Reply", declared.join(", "));
        format!("{a}: {}, {a}_context: *mut rt::ffi::c_void", self.callback)
    }

    /// The whole Rust closure for the parameter `a`, which begins with `start`, and what has to stand in front of the call for it.
    /// It has the callback `a`, and `captured` next to that, each with its type if the compiler needs to know it.
    pub fn closure(self, a: &str, closure: &Closure, start: &str, captured: &[(String, Option<String>)]) -> (String, String) {
        let Some(first) = closure.same else { return (String::new(), self.written(closure, start)) };
        // Two closures have one type if they are the same piece of source. So the first makes the others as well.
        let first = format!("a{first}_same");
        let names: Vec<_> = captured.iter().map(|(name, _)| name.as_str()).collect();
        let is_future = closure.waits == Some(Waits::Itself);
        let (before, after) = if is_future { ("", "") } else { closure.passed };
        let passed = format!("{before}{first}({a}, {}){after}", names.join(", "));
        if first != format!("{a}_same") {
            return (String::new(), passed);
        }
        let typed = |(name, ty): &(String, Option<String>)| match ty {
            Some(ty) => format!("{name}: {ty}"),
            None => name.clone(),
        };
        let typed: Vec<_> = captured.iter().map(typed).collect();
        let callback = self.callback.clone();
        let made = self.written(&Closure { passed: ("", ""), ..closure.clone() }, start);
        (format!("let {first} = |{a}: {callback}, {}| {made};", typed.join(", ")), passed)
    }

    fn written(&self, closure: &Closure, start: &str) -> String {
        let (before, after) = match closure.waits {
            Some(Waits::Itself) => ("async move { (", ")() }"),
            _ => closure.passed,
        };
        let name = |i: usize| match &closure.annotated {
            Some(annotated) => format!("x{i}: {}", annotated.parameters[i]),
            None => format!("x{i}"),
        };
        let names: Vec<_> = (0..closure.parameters.len()).map(name).collect();
        let gives = closure.annotated.as_ref().map(|of| format!("-> {} ", of.result)).unwrap_or_default();
        let held = closure.annotated.as_ref().and_then(|of| of.held.as_ref());
        let held = held.map(|held| format!(" as rt::boxed::Box<{held}>")).unwrap_or_default();
        format!("{before}move |{}| {gives}{}{after}{held}", names.join(", "), self.whole(closure, start))
    }

    /// What it does.
    pub fn whole(&self, closure: &Closure, start: &str) -> String {
        let (before, after) = closure.waits.map_or(("", ""), Waits::around);
        format!("{{\n{start}\n{}{before}{}{after}\n}}", self.source, answer(closure))
    }
}

/// Whether the value fits into the word of the `Reply`, or into that and the status.
pub fn fits(shape: &Shape, is_part: bool) -> bool {
    let is_plain = matches!(shape, Shape::Scalar(_) | Shape::Plain(_)) && !shape.owns_buffer();
    let most = if is_tagged(shape) && !is_part { 2 } else { 1 };
    is_plain && shape.opaque().is_none() && words(shape) <= most
}

/// The value that `reply` stands for.
pub fn answer(closure: &Closure) -> String {
    const PUT: &str = "3 => unsafe { answer.assume_init() }, ";
    let word = |shape: &Shape, words: &str| {
        // Blood has made the value, so this cannot happen. The closure has no `Reply` to return for it.
        decode(shape, words, 0).replace(REFUSED, "unfit()")
    };
    let mut arms = String::new();
    let results = [(&closure.result, "1", "Ok")].into_iter();
    for (answer, status, variant) in results.chain(closure.error.as_ref().map(|e| (e, "2", "Err"))) {
        if answer.in_room || answer.put.is_some() && closure.is_parted() {
            let value = match answer.in_room {
                true => word(&answer.shape, "room"),
                false => "answer.assume_init()".into(),
            };
            let value = match &closure.error {
                Some(_) => format!("rt::result::Result::{variant}({value})"),
                None => value,
            };
            let _ = write!(arms, "{status} => unsafe {{ {value} }}, ");
        } else if answer.put.is_some() {
            if !arms.contains(PUT) {
                arms += PUT;
            }
        } else if closure.error.is_some() {
            let value = word(&answer.shape, "[reply.word]");
            let _ = write!(arms, "{status} => rt::result::Result::{variant}({value}), ");
        } else if is_tagged(&answer.shape) {
            let value = word(&answer.shape, "words");
            let _ = write!(arms, "status => {{ let words = [status - 1, reply.word]; {value} }}, ");
        } else {
            let _ = write!(arms, "{status} => {}, ", word(&answer.shape, "[reply.word]"));
        }
    }
    let rest = if arms.contains("status => ") { "" } else { "_ => unfit()" };
    format!("match reply.status {{ 0 => no_answer(), {arms}{rest} }}")
}
