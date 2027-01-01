//! The wrappers that start a function and wait for it, one pair for each.

use super::{runtime, shared};
use crate::subset::{Crate, Function, Shape, Start};
use crate::wrappers::{
    Argument, argument, buffers, call, declared_arguments, extern_function, future, in_registers, needs_out,
    prepared, sized_function, slots, stored, types,
};
use std::fmt::Write;

/// The wrappers for all functions that can be started, and what they need. Nothing if there is none.
pub fn operations(krate: &Crate) -> String {
    let mut source = String::new();
    for f in &krate.functions {
        let Some((awaited, start)) = f.awaited.as_ref().and_then(|a| Some((a, a.start.as_ref()?))) else {
            continue;
        };
        if source.is_empty() {
            source += runtime::SOURCE;
            source += &runtime::of_crate(&awaited.block_on, &start.spawn, krate.enter.as_deref());
            source += &shared::wrappers(krate);
        }
        source += &start_wrapper(f, start, krate);
        source += &wait_wrapper(f, start);
    }
    source
}

fn start_wrapper(function: &Function, start: &Start, krate: &Crate) -> String {
    let arguments: Vec<_> =
        function.parameters.iter().enumerate().map(|(i, (_, shape))| held(i, shape, start)).collect();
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

/// An argument that stays as long as the operation: what is borrowed for the call only is copied.
fn held(i: usize, shape: &Shape, start: &Start) -> Argument {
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
