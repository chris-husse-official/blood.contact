//! Trait objects: which ways into one there are, and which there must not be.

mod common;

use common::json::Json;
use common::*;

const SHAPE: &str = "pub trait Shape { fn area(&self) -> f64; }\n";

fn view(source: &str) -> Json {
    let dir = fresh_dir("dynamic");
    let out = compile(&dir, "good", &[], &format!("{SHAPE}{source}"));
    assert!(out.status.success(), "refused:\n{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

/// The ways into the type `owner`.
fn ways(view: &Json, owner: &str) -> Vec<String> {
    let of_it = view["functions"].list().iter().filter(|f| matches!(&f["owner"], Json::String(name) if name == owner));
    let mut all: Vec<_> = of_it.map(|f| f["name"].str().to_string()).filter(|name| name.starts_with("from_") || name == "new").collect();
    all.sort();
    all
}

/// The type of the box does not say that there are values of Blood in it. It need not: each of them borrows nothing and may go to
/// any thread. What the trait asks of them, their own type has to ask, as they bring nothing else along.
#[test]
fn a_type_with_parameters_has_a_way_into_a_box() {
    let view = view(
        "#[blood::visible] pub struct Square { side: Vec<f64> }
         impl Shape for Square { fn area(&self) -> f64 { self.side[0] } }
         pub struct Stack<T> { all: Vec<T> }
         #[blood::expose] pub type StackOf<T> = Stack<T>;
         impl<T> Shape for Stack<T> { fn area(&self) -> f64 { self.all.len() as f64 } }
         pub struct Sorted<T> { all: Vec<T> }
         impl<T: Ord> Shape for Sorted<T> { fn area(&self) -> f64 { self.all.len() as f64 } }
         #[blood::expose] pub type SortedOf<T: Ord> = Sorted<T>;
         pub struct Other<T> { all: Vec<T> }
         impl<T: Ord> Shape for Other<T> { fn area(&self) -> f64 { self.all.len() as f64 } }
         #[blood::expose] pub type OtherOf<T> = Other<T>;
         #[blood::visible] pub fn area(of: Box<dyn Shape>) -> f64 { of.area() }
         #[blood::visible] pub fn lent(of: &dyn Shape) -> f64 { of.area() }",
    );
    assert_eq!(ways(&view, "Rust.BoxShape"), ["from_sorted_of", "from_square", "from_stack_of", "new"]);
    assert_eq!(ways(&view, "Rust.DynShape"), ["from_box_shape", "from_sorted_of", "from_square", "from_stack_of"]);
}

/// A box for ever holds nothing that is borrowed, and one that other threads get nothing that has to stay on its own.
#[test]
fn only_what_has_all_that_the_object_says() {
    let view = view(
        "#[blood::visible] pub struct Cut<'a> { side: &'a [f64] }
         impl Shape for Cut<'_> { fn area(&self) -> f64 { self.side[0] } }
         #[blood::visible] pub struct Near { side: std::rc::Rc<f64> }
         impl Shape for Near { fn area(&self) -> f64 { *self.side } }
         #[blood::visible] pub struct Other { side: Vec<f64> }
         #[blood::visible] pub fn kept(of: Box<dyn Shape>) -> f64 { of.area() }
         #[blood::visible] pub fn sent(of: Box<dyn Shape + Send>) -> f64 { of.area() }
         #[blood::visible] pub fn lent(of: &(dyn Shape + Sync)) -> f64 { of.area() }",
    );
    assert_eq!(ways(&view, "Rust.BoxShape"), ["from_near", "new"]);
    assert_eq!(ways(&view, "Rust.BoxShapeSend"), ["new"]);
    assert_eq!(ways(&view, "Rust.DynShapeSync"), ["from_box_shape_sync", "from_cut"]);
}

#[test]
fn what_blood_cannot_implement_says_why() {
    let why = |methods: &str| {
        let view = view(&format!(
            "pub trait Odd {{ {methods} }}
             #[blood::visible] pub fn take(of: Box<dyn Odd>) {{}}"
        ));
        assert_eq!(ways(&view, "Rust.BoxOdd"), [""; 0], "{methods}");
        view["skipped"].find("item", "Rust.BoxOdd::new")["reason"].str().to_string()
    };
    assert!(why("fn end(self: Box<Self>);").contains("its method `end` takes `self` in another way"));
    assert!(why("unsafe fn end(&self);").contains("its method `end` is unsafe"));
}

/// The `impl`s for the types of Blood that have it need the same of the wrappers as a type parameter does.
#[test]
fn a_visible_trait_in_a_crate_without_type_parameters() {
    let view = view(
        "#[blood::visible] pub trait Ear { fn on(&self, at: u32, name: &std::path::Path) -> u128; }
         #[blood::visible] pub fn heard(by: Box<dyn Ear>) -> u128 { by.on(1, \"a\".as_ref()) }",
    );
    assert_eq!(ways(&view, "Rust.BoxEar"), ["new"]);
}

/// Rust lends one as a result and to a closure as the struct that a function takes, and has a list of them for Blood.
#[test]
fn one_that_is_lent_is_the_same_everywhere() {
    let view = view(
        "#[blood::visible] pub struct Square { side: Vec<f64> }
         impl Shape for Square { fn area(&self) -> f64 { self.side[0] } }
         #[blood::visible] pub fn same(of: &dyn Shape) -> &dyn Shape { of }
         #[blood::visible] pub fn each(of: &Square, f: impl Fn(&dyn Shape)) { f(of) }
         #[blood::visible] pub fn all(of: &[&dyn Shape]) -> f64 { of.iter().map(|of| of.area()).sum() }",
    );
    assert_eq!(ways(&view, "Rust.DynShape"), ["from_box_shape", "from_square"]);
    assert_eq!(ways(&view, "Rust.DynShapeList"), ["new"]);
    let all: Vec<_> = view["functions"].list().iter().map(|f| f["name"].str()).collect();
    for name in ["same", "each", "all", "push"] {
        assert!(all.contains(&name), "{name} is missing: {all:?}");
    }
}

/// Nobody can put a borrow behind a `&mut dyn Shape`, so a list of them keeps what it gets as any other object does.
#[test]
fn a_list_to_be_changed_keeps_what_it_gets() {
    let view = view("#[blood::visible] pub fn all(of: &mut [&mut dyn Shape]) -> usize { of.len() }");
    let push = view["functions"].list().iter().find(|f| f["name"].str() == "push").expect("the list has it");
    assert!(matches!(&push["owner"], Json::String(name) if name == "Rust.MutShapeList"));
    assert_eq!(push["keeps"].list().len(), 1);
}

/// But behind a `&mut` to something else there is a place, also if a `dyn` is in it, or one whose trait says the lifetime.
#[test]
fn what_is_behind_a_mut_is_no_place_of_its_own() {
    let more = "pub trait Takes<'a> { fn take(&mut self, of: &'a str); }
        #[blood::visible] pub struct Deep<'a>(pub(crate) &'a mut &'a mut (dyn Shape + 'a));
        #[blood::visible] pub struct Says<'a>(pub(crate) &'a mut (dyn Takes<'a> + 'a));
        #[blood::visible] pub struct Gives<'a>(pub(crate) &'a mut (dyn Iterator<Item = &'a str> + 'a));
        #[blood::visible] pub struct Shared<'a>(pub(crate) std::rc::Rc<std::cell::RefCell<Vec<&'a mut (dyn Shape + 'a)>>>);";
    for of in ["Deep", "Says", "Gives", "Shared"] {
        let source = format!("{SHAPE}{more} #[blood::visible] pub fn f<'a>(x: &mut {of}<'a>, y: &'a str) {{ let _ = (x, y); }}");
        let out = compile(&fresh_dir("dynamic-kept"), "bad", &[], &source);
        assert!(!out.status.success() && stderr(&out).contains("links `x` and `y`"), "{of}: {}", stderr(&out));
    }
}
