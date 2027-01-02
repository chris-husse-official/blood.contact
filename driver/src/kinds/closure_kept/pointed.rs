//! Function pointers: `f: fn(u64) -> u64`, and closures of which a bound asks for more than any closure has, `Fn() + Debug`, for
//! which a pointer does.
//!
//! A pointer has no room for anything, not even for the function of Blood's that it stands for. So each such parameter of a
//! function has a number of functions in Rust, and each of them gets one of Blood's for ever when that is passed for the first
//! time. Blood's function captures nothing and has no state: `()` is there in its place.

use crate::erased;
use crate::kinds::closure::Closure;
use crate::kinds::closure::make::Body;
use crate::wrappers::sizes;
use std::fmt::Write;

/// The sizes of all type parameters of a function are the bytes of one word.
const MOST_PARAMETERS: usize = 8;

/// How many functions of Blood's a parameter can get while the program runs.
const MOST: usize = 64;

/// What makes `<a>_pointer` of the state and the function that `taken` takes over.
pub fn prepared(a: &str, closure: &Closure, body: &Body, taken: &str) -> String {
    let types = closure.annotated.as_ref().expect("those of a pointer are known");
    let abi = if types.is_c { "extern \"C\" " } else { "" };
    let named: Vec<_> = types.parameters.iter().enumerate().map(|(i, ty)| format!("x{i}: {ty}")).collect();
    let (named, gives) = (named.join(", "), &types.result);
    let source = body.whole(closure, &format!("let {a}_kept = {a}_all.at(I);\nlet {a}: {} = unsafe {{ rt::mem::transmute({a}_kept.0) }};\nlet {a}_kept = &{a}_kept.1;", body.callback));
    let all = format!("{named} {gives} {source}");
    // A function in another one has parameters of its own.
    let values: Vec<_> = (0..MOST_PARAMETERS).filter(|p| all.contains(&erased::path(*p))).collect();
    let declared: String = values.iter().map(|p| format!("{}, ", sizes::inner_declared(*p))).collect();
    let passed: String = values.iter().map(|p| format!("{}, ", sizes::inner_passed(*p))).collect();
    let mut made = String::new();
    let _ = write!(
        made,
        "static {a}_all: Pointed = Pointed::new();
         {abi}fn {a}_at<{declared}const I: usize>({named}) -> {gives} {{ {source} }}
         let {a}_pointers: [{abi}fn({}) -> {gives}; {MOST}] = [",
        types.parameters.join(", ")
    );
    (0..MOST).for_each(|i| made += &format!("{a}_at::<{passed}{i}>, "));
    let _ = write!(made, "];\nlet {a}_pointer = {a}_pointers[{a}_all.place({a} as usize, {taken})];");
    made
}

/// Rust source that is pasted into the crate for these.
pub const SOURCE: &str = r#"
    /// The functions of Blood's that one parameter has got, each with the address of the callback for it.
    struct Pointed {
        all: [rt::sync::OnceLock<(usize, Kept)>; 64],
        adds: rt::sync::Mutex<()>,
    }

    impl Pointed {
        const fn new() -> Self {
            Pointed { all: [const { rt::sync::OnceLock::new() }; 64], adds: rt::sync::Mutex::new(()) }
        }

        /// What the function number `i` in Rust stands for. Nobody has that one before there is something.
        fn at(&self, i: usize) -> &(usize, Kept) {
            self.all[i].get().unwrap_or_else(|| unfit())
        }

        /// The number for a function of Blood's: the one that it has, or a new one.
        fn place(&self, callback: usize, kept: Kept) -> usize {
            let _adds = self.adds.lock().unwrap_or_else(|error| error.into_inner());
            let is_it = |known: &(usize, Kept)| known.0 == callback && known.1.has_words_of(&kept);
            for (i, place) in self.all.iter().enumerate() {
                match place.get() {
                    Some(known) if is_it(known) => return i,
                    Some(_) => {}
                    None => {
                        let _ = place.set((callback, kept));
                        return i;
                    }
                }
            }
            rt::panic!("a parameter that is a function pointer has got 64 different functions from Blood, and there is no room for more")
        }
    }
"#;
