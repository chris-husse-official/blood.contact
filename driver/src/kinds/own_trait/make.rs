//! The `impl`s in the wrappers, and the traits in the view.

use super::{OwnFunction, OwnTrait, take};
use crate::erased;
use crate::kinds::closure::make::{Body, answer};
use crate::kinds::closure::view as closure;
use crate::view::{Own, list, name_of};
use std::fmt::Write;

/// What the block has at least: the status, the address and the length of a text, and the text itself.
const LEAST: usize = 6;

/// The `impl` for each type that can have the trait.
pub fn source(own: &OwnTrait) -> String {
    let ways = [own.is_copy].into_iter().chain(own.of.iter().map(|(_, is_copy)| *is_copy));
    let ways: Vec<_> = ways.map(|is_copy| if is_copy { vec![1] } else { vec![0, 1] }).collect();
    let functions: String = own.functions.iter().map(function).collect();
    let all = erased::choices(&ways).into_iter().map(|stands| {
        let numbers: String = (1..stands.len()).map(|p| format!(", const N{p}: usize, const P{p}: usize")).collect();
        let of: Vec<_> = (1..stands.len()).map(|p| other(p, STANDS[stands[p]])).collect();
        let angled = if of.is_empty() { String::new() } else { format!("<{}>", of.join(", ")) };
        // The functions are written for the first of both.
        let functions = (1..stands.len()).fold(functions.clone(), |text, p| text.replace(&erased::path(p), &other(p, STANDS[stands[p]])));
        format!(
            "
    impl<const N: usize, const P: usize{numbers}> {}{angled} for crate::__blood_any::{}<N, P> {{{functions}
    }}
",
            own.path, STANDS[stands[0]]
        )
    });
    all.collect()
}

const STANDS: [&str; 2] = ["Any", "Bits"];

/// The type that stands for the parameter number `p` of the trait.
fn other(p: usize, stand: &str) -> String {
    format!("crate::__blood_any::{stand}<N{p}, P{p}>")
}

fn function(f: &OwnFunction) -> String {
    let own = |ty: &str| ty.replace(&erased::path(0), "Self");
    let has_self = f.parameters.first().is_some_and(|name| name == "self");
    let declared = f.types.parameters.iter().enumerate().map(|(i, ty)| match has_self && i == 0 {
        true => format!("self: {}", own(ty)),
        false => format!("x{i}: {}", own(ty)),
    });
    let declared: Vec<_> = declared.collect();
    let first = if has_self { "let x0 = self;\n" } else { "" };
    let Body { source, passed, .. } = Body::new(&f.calls);
    let (number, knows, size) = (f.number, f.knows, LEAST.max(2 + passed.len()));
    let glue = match knows {
        Some(i) => format!("x{i}.glue()"),
        None => format!("crate::__blood_any::wanted::<N, P>({number})"),
    };
    let mut body = format!("{first}use crate::__blood_any::Stand as _;\nlet g0 = {glue};\n");
    for (p, from) in &f.others {
        // Each glue knows how to end a value, so that is what it is asked for.
        let _ = match from {
            Some(i) => writeln!(body, "let g{p} = x{i}.glue();"),
            None => writeln!(body, "let g{p} = crate::__blood_any::wanted::<N{p}, P{p}>(0);"),
        };
    }
    body += &source;
    let _ = writeln!(body, "let mut block = [0u64; {size}];");
    for (i, word) in passed.iter().enumerate() {
        let _ = writeln!(body, "block[{}] = {word};", i + 2);
    }
    body += "let at = block.as_mut_ptr() as usize as u64;\n";
    let _ = writeln!(body, "unsafe {{ crate::__blood_any::ask(g0, {number}, at, 0) }};");
    if f.calls.empties() {
        body += "if block[0] == 0 { emptied(); }\n";
    }
    if take::gives_text(&f.calls) {
        body += "if block[0] == 0 { no_answer() }\nlet text = unsafe { crate::__blood_any::text(block[1], block[2]) };\n";
        body += "unsafe { crate::__blood_any::ask(g0, crate::__blood_any::END_TEXT, at, 0) };\ntext";
    } else {
        let _ = write!(body, "let reply = Reply {{ status: block[0], word: block[1] }};\n{}", answer(&f.calls));
    }
    let body = own(&body);
    format!(
        "
        fn {}({}) -> {} {{
{body}
        }}",
        f.name,
        declared.join(", "),
        own(&f.types.result)
    )
}

/// The traits as Blood gets them.
pub fn json(own: &OwnTrait, by: Own<'_>) -> String {
    let function = |f: &OwnFunction| {
        format!(
            r#"{{"name": {}, "number": {}, "params": {}{}, "calls": {}}}"#,
            name_of(&f.name),
            f.number,
            list(f.parameters.iter().map(|name| name_of(name))),
            if f.lenders.is_empty() { String::new() } else { format!(r#", "from": {}"#, list(f.lenders.iter().map(usize::to_string))) },
            closure::json(&f.calls, by)
        )
    };
    let of = list(own.of.iter().map(|(name, _)| name_of(name)));
    format!(r#"{{"name": {}, "of": {of}, "functions": {}}}"#, name_of(&own.name), list(own.functions.iter().map(function)))
}
