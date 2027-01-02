//! Its code in the wrappers, and its part of the view.

use crate::encode::put;
use crate::kinds::element::make as element;
use crate::subset::{Crate, Object};
use crate::erased;
use crate::view::{Own, list, name_of, string};
use crate::wrappers::{Argument, REGISTER_WORDS, entered, for_each_size};
use std::fmt::Write;

/// It goes into a slot of its own.
pub const WORDS: usize = 0;

pub fn encode(value: &str, slots: &mut usize) -> String {
    *slots += 1;
    format!("slot{}.write({value}); ", *slots - 1)
}

/// A `&` in a result: where the object is.
pub fn encode_lent(value: &str, at: usize) -> String {
    put(at, &format!("rt::ptr::from_ref({value}) as usize as u64"))
}

/// How many words a `Copy` object crosses as, if it is small enough.
pub fn in_registers(object: &Object) -> Option<usize> {
    let Object { drop_symbol: None, size, .. } = object else { return None };
    let count = (*size as usize).div_ceil(8).max(1);
    (count <= REGISTER_WORDS).then_some(count)
}

pub fn argument(a: &str, object: &Object) -> Argument {
    let Some(count) = in_registers(object) else {
        let declared = format!("{a}: *mut {}", object.path);
        return Argument { moves: true, ..Argument::new(a, declared, format!("{a}.read()")) };
    };
    // Padding has no value, and a `u64` may not say that of itself.
    let names: Vec<_> = (0..count).map(|k| format!("{a}_{k}")).collect();
    let declared = names.iter().map(|name| format!("{name}: rt::mem::MaybeUninit<u64>")).collect::<Vec<_>>();
    let words = names.join(", ");
    let read = format!("let words = [{words}]; words.as_ptr().cast::<{}>().read_unaligned()", object.path);
    Argument::new(a, declared.join(", "), read)
}

pub fn argument_mut(a: &str, object: &Object) -> Argument {
    Argument::new(a, format!("{a}: *mut {}", object.path), format!("&mut *{a}"))
}

/// The same for one that Blood passes as a number, which has 64 bits on every target.
pub fn argument_at(a: &str, object: &Object) -> Argument {
    Argument::new(a, format!("{a}: u64"), format!("&mut *({a} as usize as *mut {})", object.path))
}

pub fn argument_lent(a: &str, object: &Object) -> Argument {
    match in_registers(object) {
        None => Argument::new(a, format!("{a}: *const {}", object.path), format!("&*{a}")),
        Some(_) => Argument { passed: format!("&{a}"), ..argument(a, object) },
    }
}

/// The wrapper that drops it, unless it is `Copy`.
pub fn drop_wrapper(object: &Object, krate: &Crate) -> Option<String> {
    let Object { path, drop_symbol, elements, size, align, .. } = object;
    let drop_symbol = drop_symbol.as_ref()?;
    let enter = entered(krate);
    if !elements.is_empty() {
        // The size is from the first run, which has another `Any`: see `erased.rs`.
        let mut body = format!(
            "            const {{ rt::assert!(rt::mem::size_of::<{path}>() <= {size} && rt::mem::align_of::<{path}>() <= {align}) }};\n"
        );
        // A value of this type can be dropped while a function runs that makes values of another one.
        for (p, _) in elements.iter().enumerate().filter(|(_, e)| e.is_made()) {
            let _ = writeln!(body, "            let _making{p} = crate::__blood_any::expect_none(<{} as Value>::NUMBER);", erased::path(p));
        }
        body += &format!("            {enter}\n");
        body += "            unsafe { rt::ptr::drop_in_place(object) }; Reply { status: 0, word: 0 }\n";
        let declared = [format!("object: *mut {path}")];
        return Some(for_each_size(drop_symbol, elements, krate, &declared, &body));
    }
    Some(format!(
        "
    #[unsafe(no_mangle)]
    pub extern \"C\" fn {drop_symbol}(object: *mut {path}) -> Reply {{
        guard(|| {{ {enter} unsafe {{ rt::ptr::drop_in_place(object) }}; Reply {{ status: 0, word: 0 }} }})
    }}
"
    ))
}

/// The type in the view.
pub fn definition(object: &Object, own: Own<'_>) -> String {
    let Object { name, size, align, lifetimes, drop_symbol, send, sync, elements, .. } = object;
    // In a bridge, only the driver gives names with a dot. Those of an import have their module in front.
    let unnamed = if own.is_bridge() && name.contains('.') { r#", "unnamed": true"# } else { "" };
    let name = format!("{}{unnamed}", name_of(own.plain(name)));
    let lifetimes = match lifetimes {
        0 => String::new(),
        n => format!(r#", "lifetimes": {n}"#),
    };
    // Blood aligns to words by itself.
    let align = if *align > 8 { format!(r#", "align": {align}"#) } else { String::new() };
    let threads = format!(r#""send": {send}, "sync": {sync}{}"#, element::parameters_json(elements));
    match drop_symbol {
        Some(drop) => {
            let drop = string(drop);
            format!(
                r#"{{"name": {name}, "kind": "object", "size": {size}{align}{lifetimes}, "drop": {drop}, {threads}}}"#
            )
        }
        None => {
            format!(r#"{{"name": {name}, "kind": "inline", "size": {size}{align}{lifetimes}, {threads}}}"#)
        }
    }
}

/// The type where it is used.
pub fn json(object: &Object, own: Own<'_>) -> String {
    json_with(&object.name, &object.of, own)
}

pub fn json_with(name: &str, of: &[String], own: Own<'_>) -> String {
    if of.is_empty() {
        return own.named(name);
    }
    let of = list(of.iter().map(|name| name_of(name)));
    format!(r#"{{"kind": "named", {}, "of": {of}}}"#, own.members(name))
}
