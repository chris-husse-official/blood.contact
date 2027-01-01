//! Functions that return a future, with a runtime that the crate brings: called until they are done, and started.

mod common;

use common::json::Json;
use common::*;
use std::path::Path;

/// A runtime without any crate: `block_on` polls in the caller's thread, and each spawned future has its own.
const RUNTIME: &str = "
    use std::{future::Future, pin::{Pin, pin}, sync::Arc, task::{Context, Poll, Wake, Waker}, thread::Thread};
    struct Unpark(Thread);
    impl Wake for Unpark { fn wake(self: Arc<Self>) { self.0.unpark() } }
    #[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = pin!(future);
        let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
        loop {
            match future.as_mut().poll(&mut Context::from_waker(&waker)) {
                Poll::Ready(value) => return value,
                Poll::Pending => std::thread::park(),
            }
        }
    }
    #[blood::spawn] fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
        std::thread::spawn(|| block_on(future));
    }";

fn view(source: &str) -> Json {
    let dir = fresh_dir("futures");
    let out = compile(&dir, "demo", &[], source);
    assert!(out.status.success(), "{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libdemo.bview.json")).unwrap())
}

fn function<'a>(view: &'a Json, name: &str) -> &'a Json {
    view["functions"].list().iter().find(|f| f["name"].str() == name).unwrap()
}

fn reason<'a>(view: &'a Json, item: &str) -> &'a str {
    let skipped = view["skipped"].list().iter().find(|s| s["item"].str() == item);
    skipped.unwrap_or_else(|| panic!("no {item} in {view:?}"))["reason"].str()
}

#[test]
fn futures_in_the_view() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub struct Client {{ name: String }}
         #[blood::visible] pub struct Local(std::rc::Rc<u8>);
         #[blood::visible] pub enum Bad {{ Closed }}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Plain {{ n: u8 }}
         #[blood::visible] pub struct Pool {{ all: Vec<Client> }}
         impl Pool {{ pub fn first(&mut self) -> &mut Client {{ &mut self.all[0] }} }}
         impl Client {{
             pub async fn new(name: &str) -> Client {{ Client {{ name: name.into() }} }}
             pub async fn fetch(&self, path: &str) -> Result<String, Bad> {{ Ok(format!(\"{{}}{{path}}\", self.name)) }}
             pub async fn name(&self) -> &str {{ &self.name }}
             pub async fn rename(&mut self, name: &str) {{ self.name = name.into() }}
             pub async fn fill(&mut self, by: &Client, of: &[u8], into: &mut [u8], other: &mut Client) -> usize {{ into.len() }}
             pub async fn relay(&self, mark: Option<&str>, all: Option<&[u8]>, other: Option<&Client>) -> u32 {{ 1 }}
             pub async fn owns(&self, other: Option<Client>, label: Option<&Plain>) -> u32 {{ 1 }}
             pub fn boxed<'a>(&'a self) -> Pin<Box<dyn Future<Output = u32> + Send + 'a>> {{ Box::pin(async {{ 7 }}) }}
         }}
         #[blood::visible] pub fn later(n: u32) -> impl Future<Output = u32> {{ async move {{ n + 1 }} }}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Hidden {{ n: u8 }}
         #[blood::visible] pub async fn step(plain: &mut Hidden) {{ plain.n += 1 }}
         #[blood::visible] pub async fn local() -> Local {{ Local(Default::default()) }}
         #[blood::visible] pub async fn of_local(local: &Local) -> u8 {{ *local.0 }}
         #[blood::visible] #[derive(Clone, Copy)] pub struct Label<'a>(&'a str);
         #[blood::visible] pub async fn of_label(label: Label<'_>) -> usize {{ label.0.len() }}
         #[blood::visible] pub async fn of_no_label(label: Option<Label<'_>>) -> usize {{ 0 }}
         #[blood::visible] pub async fn at_label(label: &Label<'_>) -> usize {{ label.0.len() }}
         #[blood::visible] pub async fn holds() {{ let r = std::rc::Rc::new(1); later(1).await; drop(r) }}
         #[blood::visible] pub async fn taken() {{}}
         #[blood::visible] pub fn start_taken() {{}}
         #[blood::visible] pub fn direct() {{}}"
    ));
    let start = |name| &function(&view, name)["async"]["start"];
    let fetch = function(&view, "fetch");
    assert_eq!(fetch["result"]["kind"].str(), "string");
    assert_eq!(fetch["error"]["name"].str(), "Bad");
    assert_eq!(start("fetch")["type"].str(), "Client.StartedFetch");
    assert_eq!(start("fetch")["symbol"].str(), "__blood_demo__0start_Client__fetch");
    assert_eq!(start("fetch")["wait"].str(), "__blood_demo__0wait_Client__fetch");
    assert_eq!(start("fetch")["lent"].list().len(), 1);
    for name in ["new", "boxed", "later"] {
        assert_ne!(*start(name), Json::Null, "{name}");
    }
    // What may be there is lent as well. A copy is not.
    assert_eq!(start("relay")["lent"], Json::parse("[0, 3]"));
    assert_eq!(start("owns")["lent"], Json::parse("[0]"));
    // What it may change, it has until it ends.
    assert_eq!(
        (&start("rename")["lent"], &start("rename")["taken"]),
        (&Json::parse("[]"), &Json::parse("[0]"))
    );
    assert_eq!(
        (&start("fill")["lent"], &start("fill")["taken"]),
        (&Json::parse("[1]"), &Json::parse("[0, 3, 4]"))
    );
    // The wrapper that waits also comes in the form for a client that the pool lends.
    assert_eq!(function(&view, "rename")["lent_symbol"].str(), "__blood_demo__0lent__Client__rename");
    assert_eq!(start("new")["lent"].list().len(), 0);
    assert_eq!(view["operations"]["cancel"].str(), "__blood_demo__0cancel");

    // These can be called, but not started.
    assert_eq!(function(&view, "name")["result"]["kind"].str(), "str");
    assert_eq!(function(&view, "name")["borrows"], Json::parse(r#"[[{"param": 0}]]"#));
    for (item, why) in [
        ("Client::start_name", "borrows from `self`"),
        ("start_step", "`plain` is a `&mut` of a `Copy` value"),
        ("start_local", "result cannot come from another thread"),
        ("start_of_local", "`local` cannot go to another thread"),
        ("start_of_label", "`label` holds a borrow of its own"),
        ("start_of_no_label", "`label` holds a borrow of its own"),
        ("start_at_label", "`label` holds a borrow of its own"),
        ("start_holds", "its future is not `Send`"),
        ("start_taken", "has a function `start_taken` already"),
    ] {
        let name = item.rsplit("start_").next().unwrap();
        assert_eq!(*start(name), Json::Null, "{item}");
        assert!(reason(&view, item).contains(why), "{item}: {}", reason(&view, item));
    }
    assert!(!format!("{:?}", function(&view, "direct")).contains("async"));
}

/// A stream of results gives `Option<Result<T, E>>`. If that is no data, `T` crosses in the `Option`, and the error alone.
#[test]
fn an_error_inside_an_option() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub struct Socket {{ all: Vec<u8> }}
         #[blood::visible] pub struct Sockets {{ all: Vec<Socket> }}
         impl Sockets {{
             pub async fn next(&mut self) -> Option<Result<Socket, std::num::ParseIntError>> {{ Some(Ok(self.all.pop()?)) }}
             pub fn first(&mut self) -> Option<Result<&mut Socket, String>> {{ self.all.first_mut().map(Ok) }}
             pub fn size(&self) -> Option<Result<u8, String>> {{ None }}
         }}
         #[blood::expose] pub type Jobs<T> = std::collections::VecDeque<T>;
         #[blood::visible] pub fn job<T>(jobs: &mut Jobs<T>) -> Option<Result<T, std::num::ParseFloatError>> {{ jobs.pop_front().map(Ok) }}"
    ));
    let of = |f: &str, key: &str| function(&view, f)[key]["kind"].str().to_string();
    for (f, of_error) in [("next", "named"), ("first", "named"), ("job", "named")] {
        assert_eq!((of(f, "result"), of(f, "error")), ("option".into(), of_error.into()), "{f}");
    }
    assert_eq!(function(&view, "next")["error"]["name"].str(), "ParseIntError");
    assert_ne!(function(&view, "next")["async"]["start"], Json::Null);
    // Data stays what it is.
    assert_eq!(function(&view, "size")["error"], Json::Null);
}

/// A text or a list that a function changes goes to Rust as a copy, and what Rust has then comes back.
#[test]
fn texts_and_lists_that_change() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub struct Socket {{ all: Vec<u8> }}
         impl Socket {{
             pub async fn read_to_end<'a>(&'a mut self, into: &'a mut Vec<u8>) -> Result<usize, String> {{ into.append(&mut self.all); Ok(into.len()) }}
             pub fn line(&self, line: &mut String, sizes: &mut Vec<usize>, signs: &mut Vec<isize>) -> Option<String> {{
                 line.push('x'); sizes.push(1); signs.push(-1); None
             }}
             pub fn all(&self, line: &mut Vec<f64>) -> &[u8] {{ line.clear(); &self.all }}
         }}"
    ));
    let of = |f: &str, i: usize| function(&view, f)["params"].list()[i]["type"].clone();
    let list = Json::parse(r#"{"kind": "ref", "mut": true, "to": {"kind": "vec", "of": {"kind": "u8"}}}"#);
    assert_eq!(of("read_to_end", 1), list);
    assert_eq!(of("line", 1), Json::parse(r#"{"kind": "ref", "mut": true, "to": {"kind": "string"}}"#));
    let why = reason(&view, "Socket::start_read_to_end");
    assert!(why.contains("`into` is a list or a text that Rust makes longer"), "{why}");
}

/// The compiler panics at its end if it has shortened a path and then reports nothing, so this crate has no warnings.
#[test]
fn types_that_are_not_send_in_a_crate_without_warnings() {
    let source = format!(
        "#![allow(unused_imports)]
         {RUNTIME}
         #[blood::visible] pub struct Local(std::rc::Rc<u8>);
         #[blood::visible] pub async fn local() -> Local {{ Local(Default::default()) }}
         #[blood::visible] pub async fn of_local(local: &Local) -> u8 {{ *local.0 }}
         #[blood::visible] pub async fn holds() {{ let r = std::rc::Rc::new(1); later().await; drop(r) }}
         async fn later() {{}}",
        RUNTIME = RUNTIME.replace("] fn ", "] pub fn ")
    );
    let dir = fresh_dir("not-send");
    let out = compile(&dir, "demo", &[], &source);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stderr(&out), "");
    let view = Json::parse(&std::fs::read_to_string(dir.join("libdemo.bview.json")).unwrap());
    assert!(
        reason(&view, "start_local").contains("`Local` is not `Send`"),
        "{}",
        reason(&view, "start_local")
    );
    assert!(reason(&view, "start_of_local").contains("`local` cannot go to another thread"));
    assert!(reason(&view, "start_holds").contains("its future is not `Send`"));
}

/// Where a type is `Send` for some lifetimes only, the runtime cannot have it: the operation says nothing about them.
#[test]
fn futures_that_are_send_for_some_lifetimes_only() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub struct Obj(u8);
         pub struct Some<'a>(&'a u8, *const ());
         unsafe impl Send for Some<'static> {{}}
         pub struct All<'a>(&'a u8, *const ());
         unsafe impl Send for All<'_> {{}}
         impl Future for Some<'_> {{ type Output = u8; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> {{ Poll::Ready(*self.0) }} }}
         impl Future for All<'_> {{ type Output = u8; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> {{ Poll::Ready(*self.0) }} }}
         #[blood::visible] pub fn some(obj: &Obj) -> Some<'_> {{ Some(&obj.0, std::ptr::null()) }}
         #[blood::visible] pub fn all(obj: &Obj) -> All<'_> {{ All(&obj.0, std::ptr::null()) }}
         #[blood::visible] pub fn opaque(obj: &Obj) -> impl Future<Output = u8> {{ some(obj) }}
         #[blood::visible] pub async fn inside(obj: &Obj) -> u8 {{ some(obj).await }}
         #[blood::visible] pub async fn all_inside(obj: &Obj) -> u8 {{ all(obj).await }}"
    ));
    for name in ["some", "opaque", "inside"] {
        assert_eq!(function(&view, name)["async"]["start"], Json::Null, "{name}");
        assert!(reason(&view, &format!("start_{name}")).contains("its future is not `Send`"), "{name}");
    }
    for name in ["all", "all_inside"] {
        assert_ne!(function(&view, name)["async"]["start"], Json::Null, "{name}");
    }
}

/// The operation gets values of its own of all that crosses as a copy, also of what is behind a `&`.
#[test]
fn data_that_an_operation_keeps() {
    let view = view(&format!(
        "{RUNTIME}
         use std::{{borrow::Cow, collections::BTreeMap}};
         #[blood::visible] pub struct Obj {{ name: String }}
         #[blood::visible] pub enum Tree {{ Leaf(char), All(Vec<Tree>) }}
         #[blood::visible] pub async fn plain(a: char, b: &(u8, char), c: Option<[u8; 4]>, d: [u64; 9]) -> (char, [u8; 2]) {{ later().await; drop((c, d)); (a, [b.0; 2]) }}
         #[blood::visible] pub async fn kept(a: Tree, b: &Tree, c: &[(u8, String)], d: Option<BTreeMap<String, u8>>) -> usize {{ later().await; drop((a, b, d)); c.len() }}
         #[blood::visible] pub async fn cow(a: Cow<'static, str>, b: &Cow<'static, str>, c: Vec<Cow<'_, str>>) -> Cow<'static, str> {{ later().await; drop(c); format!(\"{{a}}{{b}}\").into() }}
         #[blood::visible] pub async fn pair<'a>(a: &'a Obj, b: &str) -> (&'a str, usize) {{ later().await; (&a.name, b.len()) }}
         pub trait Path: Send {{}} impl Path for &str {{}}
         #[blood::visible] pub async fn exact(at: impl Path) {{ later().await; drop(at) }}
         #[blood::visible] pub async fn texts(all: &[&str], to: &str) -> usize {{ later().await; all.len() + to.len() }}
         async fn later() {{}}"
    ));
    let start = |name| &function(&view, name)["async"]["start"];
    for name in ["plain", "kept", "cow", "exact", "texts"] {
        assert_ne!(*start(name), Json::Null, "{name}: {}", reason(&view, &format!("start_{name}")));
        assert_eq!(start(name)["lent"].list().len(), 0, "{name}");
    }
    assert!(reason(&view, "start_pair").contains("borrows from `a`"), "{}", reason(&view, "start_pair"));
}

/// A call that waits lends a closure as any other does: the future has it, is not `Send` for that reason, and so is polled
/// on the caller's thread only, before the call ends. What goes on after the call cannot have it.
#[test]
fn closures_that_are_lent_to_a_call_that_waits() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub struct Lines(Vec<String>);
         impl Lines {{
             pub async fn each(&self, mut f: impl FnMut(&str)) {{ for line in &self.0 {{ f(line) }} }}
             pub async fn find(&self, f: &dyn Fn(&str) -> bool) -> Option<&str> {{ self.0.iter().map(|x| &x[..]).find(|x| f(x)) }}
         }}
         #[blood::visible] pub async fn first<R>(f: impl FnOnce() -> R) -> R {{ f() }}
         #[blood::visible] pub async fn kept(f: impl Fn(u8) + Send + Sync + 'static) {{ f(1) }}"
    ));
    for name in ["each", "find", "first"] {
        let f = function(&view, name);
        let closure = f["params"].list().last().unwrap();
        assert_eq!(closure["type"]["kind"].str(), "closure", "{name}");
        assert!(!format!("{closure:?}").contains("kept"), "{name}");
        assert_eq!(f["async"]["start"], Json::Null, "{name}");
    }
    assert!(reason(&view, "Lines::start_each").contains("`f` is a closure that Blood lends"));
    assert_ne!(function(&view, "kept")["async"]["start"], Json::Null);
}

/// An operation may have values of Blood's and give them back, whatever their type is.
#[test]
fn operations_with_values_of_any_type() {
    let view = view(&format!(
        "{RUNTIME}
         pub struct Slot<T>(Option<T>);
         #[blood::expose] pub type Place<T> = Slot<T>;
         impl<T> Slot<T> {{
             pub async fn take(&mut self) -> Option<T> {{ self.0.take() }}
             pub async fn offer(&self, value: T) -> Result<bool, T> {{ if self.0.is_some() {{ Err(value) }} else {{ Ok(true) }} }}
             pub async fn is_empty(&self) -> bool {{ self.0.is_none() }}
             pub async fn holds(&self, other: &T) -> usize {{ std::mem::size_of_val(other) }}
             pub async fn first(&self) -> Option<&T> {{ self.0.as_ref() }}
             pub async fn split(self, other: Slot<T>) -> (Slot<T>, Slot<T>) {{ (self, other) }}
         }}
         #[blood::visible] pub async fn both<A, B>(a: A, b: B) -> (B, A) {{ (b, a) }}
         #[blood::visible] pub async fn made<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {{ f() }}
         #[blood::visible] pub async fn new<T: Default + Send + 'static>() -> T {{ T::default() }}
         #[blood::visible] pub async fn twice<T: Copy + Send + 'static>(x: T) -> (T, T) {{ (x, x) }}"
    ));
    for name in ["take", "offer", "is_empty", "split", "both", "made", "twice"] {
        assert_ne!(function(&view, name)["async"]["start"], Json::Null, "{name}");
    }
    assert!(reason(&view, "Place::start_holds").contains("`other` is a value that stays Blood's"));
    assert!(reason(&view, "Place::start_first").contains("borrows from `self`"));
    assert!(reason(&view, "start_new").contains("it may make a `T` by itself"));
}

/// The values of a list that Rust borrows are Blood's again when a call ends, so no operation can have them.
#[test]
fn operations_with_lists_of_values() {
    let view = view(&format!(
        "{RUNTIME}
         #[blood::visible] pub async fn turned<T: Send + 'static>(mut list: Vec<T>) -> Vec<T> {{ list.reverse(); list }}
         #[blood::visible] pub async fn all_of<T: Send + 'static>(list: Option<Vec<T>>) -> Option<Vec<T>> {{ list }}
         #[blood::visible] pub async fn count<T: Sync>(list: &[T]) -> usize {{ list.len() }}
         #[blood::visible] pub async fn count_some<T: Sync>(list: Option<&[T]>) -> usize {{ list.map_or(0, <[T]>::len) }}
         #[blood::visible] pub async fn swap<T: Send>(list: &mut [T]) {{ list.reverse() }}
         #[blood::visible] pub async fn fill<T: Send>(list: &mut Vec<T>) {{ list.clear() }}"
    ));
    for name in ["turned", "all_of"] {
        assert_ne!(function(&view, name)["async"]["start"], Json::Null, "{name}");
    }
    for name in ["count", "count_some", "swap", "fill"] {
        assert_eq!(function(&view, name)["async"]["start"], Json::Null, "{name}");
        let reason = reason(&view, &format!("start_{name}"));
        assert!(
            reason.contains("`list` lends values that stay Blood's: take a `Vec` of them by value"),
            "{reason}"
        );
    }
}

#[test]
fn nothing_starts_without_a_spawn() {
    let source = RUNTIME.replace("#[blood::spawn]", "");
    let view = view(&format!("{source} #[blood::visible] pub async fn f() {{}}"));
    assert_eq!(function(&view, "f")["async"]["start"], Json::Null);
    assert!(!view.keys().contains(&"operations"));
    assert!(reason(&view, "start_f").contains("#[blood::spawn]"));
}

/// Every way an operation can end, from C.
#[test]
fn operations_from_c() {
    let source = format!(
        "{RUNTIME}
         use std::sync::{{Mutex, atomic::{{AtomicI64, Ordering::SeqCst}}}};
         /// Ready when it is opened.
         #[blood::visible] pub struct Gate {{ open: Mutex<(bool, Vec<Waker>)>, inside: AtomicI64, polls: AtomicI64 }}
         /// Counts the futures that hold the gate.
         struct Inside<'a>(&'a Gate);
         impl Drop for Inside<'_> {{ fn drop(&mut self) {{ self.0.inside.fetch_sub(1, SeqCst); }} }}
         impl Gate {{
             pub fn new() -> Gate {{
                 Gate {{ open: Mutex::default(), inside: AtomicI64::new(0), polls: AtomicI64::new(0) }}
             }}
             pub fn open(&self) {{
                 let mut open = self.open.lock().unwrap();
                 open.0 = true;
                 open.1.drain(..).for_each(Waker::wake);
             }}
             pub fn inside(&self) -> i64 {{ self.inside.load(SeqCst) }}
             pub fn polls(&self) -> i64 {{ self.polls.load(SeqCst) }}
             async fn pass(&self) -> Inside<'_> {{
                 self.inside.fetch_add(1, SeqCst);
                 let inside = Inside(self);
                 std::future::poll_fn(|context| {{
                     self.polls.fetch_add(1, SeqCst);
                     let mut open = self.open.lock().unwrap();
                     if open.0 {{ return Poll::Ready(()) }}
                     open.1.push(context.waker().clone());
                     Poll::Pending
                 }}).await;
                 inside
             }}
             pub async fn echo(&self, text: &str) -> Result<String, String> {{
                 let _inside = self.pass().await;
                 if text.is_empty() {{ Err(\"empty\".into()) }} else {{ Ok(text.repeat(2)) }}
             }}
             pub async fn sum(&self, of: &[u64]) -> u64 {{ let _i = self.pass().await; of.iter().sum() }}
             pub async fn copy(&self) -> Gate {{ let _i = self.pass().await; Gate::new() }}
             pub async fn fail(&self) {{ let _i = self.pass().await; panic!(\"on purpose\") }}
             pub async fn fail_late(&self) {{
                 struct Late; impl Drop for Late {{ fn drop(&mut self) {{ panic!(\"in a drop\") }} }}
                 let _late = Late; let _i = self.pass().await;
             }}
         }}
         /// The runtime drops this one, as if it shut down.
         static LOSE: AtomicI64 = AtomicI64::new(0);
         #[blood::visible] pub fn lose(yes: bool) {{ LOSE.store(yes as i64, SeqCst) }}",
        RUNTIME = RUNTIME.replace(
            "std::thread::spawn(|| block_on(future));",
            "if LOSE.load(SeqCst) == 0 { std::thread::spawn(|| block_on(future)); }"
        )
    );
    let dir = fresh_dir("operations");
    let krate = write_crate(&dir, "demo", "", &[("src/lib.rs", &source)]);
    let build = blood_build_in(Path::new(CARGO_BLOOD), &krate, &dir).output().unwrap();
    assert!(build.status.success(), "{}", stderr(&build));
    let run = run_c("operations", &dir.join("out"));
    assert!(run.status.success(), "{:?}\n{}{}", run.status, stdout(&run), stderr(&run));
}

fn refused(source: &str, want: &[&str]) {
    let dir = fresh_dir("refused-futures");
    let out = compile(&dir, "bad", &[], source);
    assert_eq!(out.status.code(), Some(1), "accepted:\n{source}\n{}", stderr(&out));
    for part in want {
        assert!(stderr(&out).contains(part), "no `{part}` for\n{source}\nin\n{}", stderr(&out));
    }
}

#[test]
fn futures_that_cannot_be_run() {
    let f = "#[blood::visible] pub async fn f() {}";
    refused(
        f,
        &["`f` cannot be exposed", "#[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output"],
    );
    refused(
        &format!("{RUNTIME} #[blood::visible] pub async fn f() -> Vec<i128> {{ vec![] }}"),
        &["the result `Vec<i128>`"],
    );
    refused(
        &format!(
            "{RUNTIME} #[blood::visible] pub fn f<'a, 'b>(a: &'a str, b: &'b str) -> Pin<Box<dyn Future<Output = &'a &'b str>>> {{ loop {{}} }}"
        ),
        &["`f`"],
    );
    let mark = "use std::future::Future; #[blood::block_on]";
    for function in [
        "fn run(f: impl Future<Output = ()>) {}",
        "fn run<F: Future + Send>(f: F) -> F::Output { loop {} }",
        "fn run<F: Future + 'static>(f: F) -> F::Output { loop {} }",
        "fn run<F: Future>(f: &mut F) -> F::Output { loop {} }",
        "async fn run<F: Future>(f: F) -> F::Output { f.await }",
        "unsafe fn run<F: Future>(f: F) -> F::Output { loop {} }",
    ] {
        refused(
            &format!("{mark} {function} {f}"),
            &[
                "`run` is marked `blood::block_on`, so it has to be `fn run<F: Future>(future: F) -> F::Output`",
            ],
        );
    }
    refused(
        &format!(
            "{RUNTIME} mod m {{ use super::*; #[blood::spawn] fn run<F: Future<Output = ()> + Sync>(f: F) {{}} }}"
        ),
        &["`blood::spawn` marks `spawn` already"],
    );
    refused(
        &format!(
            "{mark} fn go<F: Future>(f: F) -> F::Output {{ loop {{}} }} #[blood::spawn] fn run<F: Future<Output = ()> + Sync>(f: F) {{}}"
        ),
        &["has to be `fn run<F: Future<Output = ()> + Send + 'static>(future: F)`"],
    );
    refused("#[blood::block_on] struct S;", &["`blood::block_on` belongs on the free function"]);
    refused("#[blood::spawn(now)] fn f() {}", &["`blood::spawn` takes no arguments"]);
}

/// The function for calls that are not `async` and use the runtime all the same: `e2e/aio` makes such calls.
#[test]
fn a_function_that_gets_the_thread_ready() {
    view(
        "#[blood::enter] fn enter() { println!() } #[blood::visible] pub struct S(u8); impl S { pub fn f(&self) -> u8 { self.0 } }",
    );
    let form = ["`ready` is marked `blood::enter`, so it has to be `fn ready()`"];
    for function in [
        "fn ready(now: bool) {}",
        "fn ready() -> bool { true }",
        "fn ready<T>() {}",
        "async fn ready() {}",
        "unsafe fn ready() {}",
    ] {
        refused(&format!("#[blood::enter] {function}"), &form);
    }
    refused("mod m { #[blood::enter] fn ready() {} }", &["cannot be named from the crate root"]);
    refused(
        "#[blood::enter] fn a() { println!() } #[blood::enter] fn b() { println!() }",
        &["`blood::enter` marks `a` already"],
    );
    refused(
        "#[blood::enter] struct S;",
        &["`blood::enter` belongs on the free function that gets a thread ready"],
    );
    refused("#[blood::enter(now)] fn f() {}", &["`blood::enter` takes no arguments"]);
}

/// Without a runtime around it, the first operation would panic in the crate, far from the mistake.
#[test]
fn an_enter_that_enters_nothing() {
    refused(
        "#[blood::enter] fn ready() {}",
        &["`ready` is marked `blood::enter` and does nothing", "std::mem::forget"],
    );
    let runtime = |rest: &str| {
        format!(
            "pub struct Runtime; pub struct Guard<'r>(&'r Runtime);
             impl Runtime {{ fn enter(&self) -> Guard<'_> {{ println!(); Guard(self) }} }}
             impl Drop for Guard<'_> {{ fn drop(&mut self) {{ println!() }} }}
             static RUNTIME: Runtime = Runtime;
             #[blood::enter] fn ready() {{ {rest} }}"
        )
    };
    let said = |rest: &str| {
        let out = compile(&fresh_dir("enter"), "good", &[], &runtime(rest));
        assert!(out.status.success(), "{}", stderr(&out));
        stderr(&out).contains("drops a `Guard<'_>`")
    };
    assert!(said("let _guard = RUNTIME.enter();") && said("RUNTIME.enter();"));
    assert!(!said("std::mem::forget(RUNTIME.enter())"));
}
