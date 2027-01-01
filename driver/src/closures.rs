//! Closures of Blood's as arguments. A parameter that takes one is a C function and what it gets as its last argument:
//!
//! ```text
//! <name>: extern "C" fn(<arguments>, [answer: u64], context) -> Reply, <name>_context: *mut c_void
//! ```
//!
//! The wrapper makes a Rust closure from the two. That one borrows from the wrapper's own frame, so rustc itself makes
//! sure that no function can keep it, and it is neither `Send` nor `Sync`.
//!
//! If the parameter asks for a lifetime, for `Send` or for `Sync`, or is a `Box<dyn Fn()>`, Rust may keep the closure and
//! call it from anywhere, when Blood's frame is long gone. So Blood gives nothing of its frame: the C function captures
//! nothing, and next to it comes a value of Blood's, the state, and the function to run with it (see `Kept` in
//! [`PRELUDE`]). Each call passes the address of the state in front of the context. Blood takes the state out of there for
//! a `FnOnce`, changes it in place for a `FnMut`, and only reads it for a `Fn`.
//!
//! ```text
//! <name>: extern "C" fn(<arguments>, [answer: u64], state: u64, context) -> Reply, <name>_context: *mut c_void,
//! <name>_end: extern "C" fn(state: u64, context), <name>_end_context: *mut c_void, <name>_state: *const u64
//! ```
//!
//! A value of a type parameter needs no helper, which would have to have the parameter as well: Blood writes its words to
//! `room: u64`, an argument behind `answer`. The other part of such a `Result` is at `answer` by itself then, and the
//! status is that of the part. A `&mut T` is the address of the value, which Blood takes out and puts back.
//!
//! What Rust passes to the closure crosses as a result does (see [`crate::encode`]), except that every word is an
//! argument of its own. An opaque value stays where it is, and its address follows the words: Blood moves it out with a
//! helper `0take`. A `&mut` of plain data is a copy, and the address of the original follows, for a helper `0put`.
//!
//! What the closure gives comes back in the `Reply`, which has a `status` other than 0 if the closure has ended by itself:
//!
//! | Status | Meaning |
//! |---|---|
//! | 0 | the closure has no answer, because Blood is unwinding |
//! | 1 | done; `word` is the value if that has one word, for a `Result` that of its `Ok` |
//! | 2 | the `Err` of a `Result`; `word` is the value |
//! | 1, 2 | the same with the words of the value at `room`, if it has one of a type parameter in it |
//! | 3 | a helper `0put` has written the value to `answer` |
//! | 1 + n | variant `n` of an `Option` or an enum that has two words, with the second one in `word` |
//!
//! A helper is a wrapper like those for functions, and the view describes it like one:
//!
//! ```text
//! __blood_<crate>__0put<n>(to: u64, <value>) -> Reply
//! __blood_<crate>__0take<n>(slot: *mut T, from: u64, [lender: *const u8, u64]) -> Reply
//! ```

use crate::borrows::Source;
use crate::encode::{REFUSED, decode, encode, is_tagged, words};
use crate::erased::Parameter;
use crate::parcel;
use crate::subset::{Function, Object, Plain, PlainKind, Shape, Variant};
use crate::wrappers::Argument;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;
use std::fmt::Write;

/// How often, and by whom at once, a closure may be called.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Fn,
    FnMut,
    FnOnce,
}

/// What Rust may do with a closure that can outlive the call or leave the thread. Blood gives such a one as a value, its
/// state, and a function that captures nothing.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Kept {
    /// Call it on another thread, or drop it there.
    pub send: bool,
    /// Call it on several at once.
    pub sync: bool,
    /// Make more of it, which all have the same state.
    pub clone: bool,
}

/// A parameter that takes a closure.
#[derive(Clone)]
pub struct Closure {
    pub kind: Kind,
    /// `None`: it is lent for the length of the call.
    pub kept: Option<Kept>,
    /// Whether Rust can have several of it, by the bounds of the parameter. All call the same closure of Blood's.
    pub is_copied: bool,
    /// What stands before and after the closure in the call, such as `&` or `rt::boxed::Box::new(` and `)`.
    pub passed: (&'static str, &'static str),
    pub parameters: Vec<Given>,
    /// What it gives, or `T` of a `Result<T, E>`.
    pub result: Answer,
    pub error: Option<Answer>,
}

/// What Rust passes to a closure.
#[derive(Clone)]
pub struct Given {
    pub shape: Shape,
    /// For a `&mut` of plain data: the type, and the helper that changes the original.
    pub changed: Option<Helped>,
    /// For an opaque value: the helper that moves it to Blood.
    pub taken: Option<String>,
}

/// What a closure gives.
#[derive(Clone)]
pub struct Answer {
    pub shape: Shape,
    /// If it does not fit into the `Reply`: the type of the whole answer, and the helper that writes it.
    pub put: Option<Helped>,
    /// Whether its words go to `room`: it has a value of a type parameter in it.
    pub in_room: bool,
}

#[derive(Clone)]
pub struct Helped {
    /// The type as the wrappers write it.
    pub source: String,
    /// Empty until [`helpers`] has named it.
    pub symbol: String,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Fn => "fn",
            Kind::FnMut => "fn_mut",
            Kind::FnOnce => "fn_once",
        }
    }
}

impl Closure {
    pub fn answers(&self) -> impl Iterator<Item = &Answer> {
        [&self.result].into_iter().chain(&self.error)
    }

    /// Whether each part of the `Result` comes by itself.
    pub fn is_parted(&self) -> bool {
        self.error.is_some() && self.answers().any(|answer| answer.in_room)
    }

    /// Whether Blood has a value of Rust's out while the closure runs.
    fn empties(&self) -> bool {
        let is_one =
            |given: &Given| matches!(&given.shape, Shape::Ref { mutable: true, to } if to.holds_element());
        self.parameters.iter().any(is_one)
    }

    /// Everything that crosses for a call of it.
    pub fn shapes(&mut self) -> impl Iterator<Item = &mut Shape> {
        let answers = [&mut self.result].into_iter().chain(&mut self.error).map(|answer| &mut answer.shape);
        self.parameters.iter_mut().map(|p| &mut p.shape).chain(answers)
    }
}

/// Whether the type parameter number `index` of `item` stands for a closure: a bound says how to call it.
pub fn is_one(tcx: TyCtxt<'_>, item: DefId, index: u32) -> bool {
    tcx.predicates_of(item).predicates.iter().any(|(bound, _)| {
        let Some(bound) = bound.as_trait_clause() else { return false };
        tcx.fn_trait_kind_from_def_id(bound.def_id()).is_some()
            && bound.self_ty().skip_binder().is_param(index)
    })
}

/// Whether the value fits into the word of the `Reply`, or into that and the status.
pub fn fits(shape: &Shape, is_part: bool) -> bool {
    let is_plain = matches!(shape, Shape::Scalar(_) | Shape::Plain(_)) && !shape.owns_buffer();
    let most = if is_tagged(shape) && !is_part { 2 } else { 1 };
    is_plain && shape.opaque().is_none() && words(shape) <= most
}

/// Names the helpers of all closures, and describes each as a function. One for a generic object has the type parameters of the
/// function that takes the closure, so these have to be settled.
pub fn helpers(prefix: &str, functions: &mut [Function]) -> Vec<Function> {
    let mut made = Helpers { prefix, symbols: Vec::new(), functions: Vec::new() };
    let parameters = functions.iter_mut().flat_map(|f| f.parameters.iter_mut().map(|(_, shape)| (shape, &f.elements)));
    for (shape, elements) in parameters {
        let Shape::Closure(closure) = shape else { continue };
        for given in &mut closure.parameters {
            if let Some(object) = given.shape.opaque() {
                given.taken = Some(made.take(object, elements));
            }
            if let Some(Helped { source, symbol }) = &mut given.changed {
                let path = format!(
                    "(|to: u64, value: {source}| unsafe {{ *(to as usize as *mut {source}) = value }})"
                );
                *symbol = made.put(path, &given.shape, elements_in(&given.shape, elements));
            }
        }
        let is_result = closure.error.is_some() && !closure.is_parted();
        // A helper that writes a whole `Result` has the type of its other part, too.
        let of_each = closure.answers().map(|answer| elements_in(&answer.shape, elements));
        let of_whole = of_each.max_by_key(Vec::len).unwrap_or_default();
        let answers =
            [(&mut closure.result, "Ok")].into_iter().chain(closure.error.as_mut().map(|e| (e, "Err")));
        for (answer, variant) in answers {
            let Some(Helped { source, symbol }) = &mut answer.put else { continue };
            let (value, of) = match is_result {
                true => (format!("rt::result::Result::{variant}(value)"), of_whole.clone()),
                false => ("value".into(), elements_in(&answer.shape, elements)),
            };
            let path =
                format!("(|to: u64, value| unsafe {{ (to as usize as *mut {source}).write({value}) }})");
            *symbol = made.put(path, &answer.shape, of);
        }
    }
    made.functions
}

/// `elements`, if an object in the value has any of them.
fn elements_in(value: &Shape, elements: &[Parameter]) -> Vec<Parameter> {
    if value.objects().iter().any(|object| !object.of.is_empty()) { elements.to_vec() } else { Vec::new() }
}

struct Helpers<'a> {
    prefix: &'a str,
    /// By what the helper does, and for which type parameters.
    symbols: Vec<(String, Vec<Parameter>, String)>,
    functions: Vec<Function>,
}

impl Helpers<'_> {
    fn put(&mut self, path: String, value: &Shape, elements: Vec<Parameter>) -> String {
        let parameters = vec![("to".into(), Shape::Scalar("u64")), ("value".into(), value.clone())];
        self.add("put", (path, elements), parameters, unit(), Vec::new())
    }

    fn take(&mut self, object: &Object, elements: &[Parameter]) -> String {
        let of = &object.path;
        // The value borrows for the length of the call only. What lends to it in Blood is one of its own locals.
        let (lender, lends) = match object.lifetimes {
            0 => ("", None),
            _ => (", _: &str", Some(("lender".into(), Shape::Str))),
        };
        let path = format!("(|from: u64{lender}| unsafe {{ (from as usize as *const {of}).read() }})");
        let parameters = [("from".into(), Shape::Scalar("u64"))].into_iter().chain(lends).collect();
        let borrows = vec![vec![Source { parameter: 1, lifetime: None }]; object.lifetimes];
        let result = Shape::Object(object.clone());
        self.add("take", (path, elements_in(&result, elements)), parameters, result, borrows)
    }

    fn add(
        &mut self,
        name: &str,
        (path, elements): (String, Vec<Parameter>),
        parameters: Vec<(String, Shape)>,
        result: Shape,
        borrows: Vec<Vec<Source>>,
    ) -> String {
        if let Some((.., symbol)) = self.symbols.iter().find(|(p, e, _)| (p, e) == (&path, &elements)) {
            return symbol.clone();
        }
        let name = format!("{name}{}", self.functions.len());
        let symbol = format!("{}__0{name}", self.prefix);
        self.symbols.push((path.clone(), elements.clone(), symbol.clone()));
        self.functions.push(Function {
            owner: None,
            name,
            path,
            symbol: symbol.clone(),
            lent_symbol: None,
            parameters,
            result,
            error: None,
            borrows,
            elements,
            generics: Vec::new(),
            awaited: None,
            around: Default::default(),
            is_turned: false,
            through: "",
            arrays: Vec::new(),
        });
        symbol
    }
}

pub fn unit() -> Shape {
    let unit = Variant { name: String::new(), path: String::new(), fields: Vec::new() };
    Shape::Plain(Plain { kind: PlainKind::Unit, variants: vec![unit] })
}

pub const PRELUDE: &str = r#"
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

    #[inline(always)]
    fn address<T>(place: &mut rt::mem::MaybeUninit<T>) -> u64 {
        place.as_mut_ptr() as usize as u64
    }

    /// The state of a closure that Rust keeps, as Blood's own words, and the function to run with it. Dropping it drops
    /// the state.
    ///
    /// It is `Send` and `Sync` because Blood asks of the state what the bounds of the parameter say. Where they say
    /// nothing, no code can have relied on either: the closure's type is a parameter there, or a `dyn` without them.
    struct Kept {
        end: extern "C" fn(u64, *mut rt::ffi::c_void),
        /// Whether a call that has the state out to change it has not put it back.
        is_lost: rt::cell::Cell<bool>,
        // Blood's `Fn` closures may share a state that changes inside, an atomic one for example.
        words: rt::cell::UnsafeCell<[rt::mem::MaybeUninit<u64>; KEPT]>,
    }

    /// Eight words for the state, which is in a box if it is larger, and two for the function.
    const KEPT: usize = 10;

    unsafe impl Send for Kept {}
    unsafe impl Sync for Kept {}
    // Blood's code never unwinds, so no one sees a state that is half changed.
    impl rt::panic::UnwindSafe for Kept {}
    impl rt::panic::RefUnwindSafe for Kept {}

    impl Kept {
        /// Takes the state over whose words are at `from`.
        #[inline(always)]
        unsafe fn take(end: extern "C" fn(u64, *mut rt::ffi::c_void), from: *const u64) -> Self {
            let words = unsafe { from.cast::<rt::cell::UnsafeCell<_>>().read() };
            Kept { end, is_lost: rt::cell::Cell::new(false), words }
        }

        /// Where the state is.
        #[inline(always)]
        fn place(&self) -> u64 {
            self.words.get() as usize as u64
        }

        /// The same for a call that changes it. There is none if Blood stopped in the middle of another one.
        #[inline(always)]
        fn place_to_change(&self) -> u64 {
            if self.is_lost.get() {
                no_answer();
            }
            self.place()
        }

        /// Gives the state to Blood, which finds it at the address of the result.
        #[inline(always)]
        fn give(self) -> rt::mem::ManuallyDrop<Self> {
            rt::mem::ManuallyDrop::new(self)
        }
    }

    impl rt::ops::Drop for Kept {
        fn drop(&mut self) {
            if !self.is_lost.get() {
                (self.end)(self.place(), rt::ptr::null_mut());
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn no_answer() -> ! {
        rt::panic!("a closure from Blood has ended without a value")
    }

    /// Blood has stopped while it had a value of Rust's out to change it. Whoever drops that now drops what is gone.
    #[cold]
    #[inline(never)]
    fn emptied() -> ! {
        rt::eprintln!("a closure from Blood has ended without the value that it was to change");
        rt::process::abort()
    }

    #[cold]
    #[inline(never)]
    fn unfit() -> ! {
        rt::panic!("a closure from Blood gave a value that Rust does not have")
    }
"#;

/// The parameters of the wrapper for the closure `a`, and the closure that the wrapper passes on.
pub fn argument(a: &str, closure: &Closure) -> Argument {
    let mut body = String::new();
    if closure.parameters.iter().any(|given| matches!(given.shape, Shape::Nested(_))) {
        let _ = writeln!(body, "{}", parcel::KEPT);
    }
    let (mut declared, mut passed) = (Vec::new(), Vec::new());
    let mut slots = 0;
    for (i, Given { shape, changed, .. }) in closure.parameters.iter().enumerate() {
        let (count, first) = (words(shape), slots);
        // Behind a `&mut`, it is read like behind a `&`.
        let read = if changed.is_some() { &Shape::Copied(Box::new(shape.clone())) } else { shape };
        let encoded = encode(read, &format!("x{i}"), 0, &mut slots);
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
    if let Some(count) = closure.answers().filter(|answer| answer.in_room).map(|a| words(&a.shape)).max() {
        let _ = writeln!(body, "let mut room = [0u64; {count}];");
        passed.push("room.as_mut_ptr() as usize as u64".into());
    }
    if closure.kept.is_some() {
        let place = if closure.kind == Kind::FnMut { "place_to_change" } else { "place" };
        passed.push(format!("{a}_kept.{place}()"));
    }
    declared.extend(passed.iter().map(|_| "u64"));
    declared.push("*mut rt::ffi::c_void");
    // What Rust keeps captures nothing, and what it gets for that is the thread's that passes it.
    passed.push(if closure.kept.is_some() { "rt::ptr::null_mut()".into() } else { format!("{a}_context") });
    let _ = writeln!(body, "let reply = {a}({});", passed.join(", "));
    if closure.empties() {
        body += "if reply.status == 0 { emptied(); }\n";
    }
    if closure.kept.is_some() && closure.kind == Kind::FnMut {
        let _ = writeln!(body, "if reply.status == 0 {{ {a}_kept.is_lost.set(true); }}");
    }

    let start = match (closure.kept, closure.kind) {
        // The state of a `Fn` is only lent to it, so it may run any number of times at once.
        (Some(_), Kind::Fn | Kind::FnMut) => format!("let {a}_kept = &{a}_kept;"),
        (Some(_), Kind::FnOnce) => format!("let {a}_kept = {a}_kept.give();"),
        (None, kind) if kind == Kind::Fn || closure.is_copied => {
            format!("let _running = Running::new({a}_mark);")
        }
        (None, _) => format!("borrowed({a}_mark);"),
    };
    let mut parameters =
        format!("{a}: extern \"C\" fn({}) -> Reply, {a}_context: *mut rt::ffi::c_void", declared.join(", "));
    let mut prepared = format!("let {a}_mark = &rt::cell::Cell::new(false);");
    if closure.kept.is_some() {
        let _ = write!(
            parameters,
            ", {a}_end: extern \"C\" fn(u64, *mut rt::ffi::c_void), _{a}_end_context: *mut rt::ffi::c_void, \
             {a}_state: *const u64"
        );
        let kept = format!("unsafe {{ Kept::take({a}_end, {a}_state) }}");
        prepared = match closure.kept {
            Some(Kept { clone: true, .. }) => format!("let {a}_kept = rt::sync::Arc::new({kept});"),
            _ => format!("let {a}_kept = {kept};"),
        };
    }
    let (before, after) = closure.passed;
    let names: Vec<_> = (0..closure.parameters.len()).map(|i| format!("x{i}")).collect();
    Argument {
        declared: parameters,
        prepared,
        passed: format!(
            "{before}move |{}| {{\n{start}\n{body}{}\n}}{after}",
            names.join(", "),
            answer(closure)
        ),
        moves: false,
    }
}

/// The value that `reply` stands for.
fn answer(closure: &Closure) -> String {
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
