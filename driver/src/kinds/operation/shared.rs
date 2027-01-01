//! The wrappers that work for every operation, or for several.

use crate::subset::Crate;
use crate::wrappers::extern_function;

/// Also the keys in the view.
pub const SHARED: [&str; 5] = ["wait_for", "cancel", "first", "listen", "leave"];

pub fn wrappers(krate: &Crate) -> String {
    let [wait_for, cancel, first, listen, leave] = shared_symbols(krate);
    let word = "Reply { status: 0, word: wait_for(unsafe { head(operation) }, nanoseconds) as u64 }";
    let declared = ["operation: u64", "nanoseconds: u64"].map(String::from);
    let mut source = extern_function(&wait_for, &declared, &format!("            {word}\n"));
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
    let body = format!("            unsafe {{ leave({all}, bell) }}; Reply {{ status: 0, word: 0 }}\n");
    source += &extern_function(&leave, &declared, &body);
    source
}

/// Of the functions that work for every operation.
pub fn shared_symbols(krate: &Crate) -> [String; 5] {
    SHARED.map(|name| format!("__blood_{}__0{name}", krate.name))
}
