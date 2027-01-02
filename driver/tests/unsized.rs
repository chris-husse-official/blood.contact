//! Types without a size of their own, which Blood has by a name for the borrow or the box of one.

mod common;

use common::json::Json;
use common::*;

const PART: &str = "
    #[repr(transparent)]
    pub struct Part<T> { items: [T] }
    impl<T> Part<T> {
        pub fn new(items: &[T]) -> &Part<T> { unsafe { &*(items as *const [T] as *const Part<T>) } }
        pub fn new_mut(items: &mut [T]) -> &mut Part<T> { unsafe { &mut *(items as *mut [T] as *mut Part<T>) } }
        pub fn len(&self) -> usize { self.items.len() }
        pub fn at(&self, index: usize) -> Option<&T> { self.items.get(index) }
        pub fn at_mut(&mut self, index: usize) -> Option<&mut T> { self.items.get_mut(index) }
        pub fn rest(&self) -> Option<&Part<T>> { self.items.get(1..).map(Part::new) }
        pub fn rest_mut(&mut self) -> Option<&mut Part<T>> { self.items.get_mut(1..).map(Part::new_mut) }
        pub fn into_first(self: Box<Self>) -> Option<T> {
            unsafe { Box::from_raw(Box::into_raw(self) as *mut [T]) }.into_vec().into_iter().next()
        }
    }
";

fn view(source: &str) -> Json {
    let dir = fresh_dir("unsized");
    let source = format!("{PART}{source}");
    let out = compile(&dir, "good", &[], &source);
    assert!(out.status.success(), "{source}\n{}", stderr(&out));
    Json::parse(&std::fs::read_to_string(dir.join("libgood.bview.json")).unwrap())
}

fn methods<'a>(view: &'a Json, owner: &str) -> Vec<&'a str> {
    let of_owner = |f: &&Json| !matches!(f["owner"], Json::Null) && f["owner"].str() == owner;
    view["functions"].list().iter().filter(of_owner).map(|f| f["name"].str()).collect()
}

#[test]
fn a_borrow_has_the_methods_that_read() {
    let view = view("#[blood::expose] pub type PartRef<'a, T> = &'a Part<T>;");
    // Its copies are free, so there is nothing to release.
    assert_eq!(view["types"].find("name", "PartRef")["kind"].str(), "inline");
    let names = methods(&view, "PartRef");
    for name in ["len", "at", "rest"] {
        assert!(names.contains(&name), "no `{name}` in {names:?}");
    }
    for name in ["at_mut", "rest_mut", "into_first"] {
        assert!(!names.contains(&name), "`{name}` in {names:?}");
    }
}

#[test]
fn a_borrow_that_changes_has_all_but_what_takes_it() {
    let view = view(
        "#[blood::expose] pub type PartRef<'a, T> = &'a Part<T>;
         #[blood::expose] pub type PartMut<'a, T> = &'a mut Part<T>;",
    );
    let names = methods(&view, "PartMut");
    for name in ["len", "at", "rest", "at_mut", "rest_mut"] {
        assert!(names.contains(&name), "no `{name}` in {names:?}");
    }
    assert!(!names.contains(&"into_first"), "{names:?}");
}

#[test]
fn a_box_has_all() {
    let view = view(
        "#[blood::expose] pub type PartRef<'a, T> = &'a Part<T>;
         #[blood::expose] pub type PartMut<'a, T> = &'a mut Part<T>;
         #[blood::expose] pub type PartBox<T> = Box<Part<T>>;",
    );
    let names = methods(&view, "PartBox");
    for name in ["len", "at", "rest", "at_mut", "rest_mut", "into_first"] {
        assert!(names.contains(&name), "no `{name}` in {names:?}");
    }
}

#[test]
fn a_bare_type_names_what_leads_to_it() {
    let view = view(
        "#[blood::expose] pub type Bare<T: Clone> = Part<T>;
         #[blood::visible] pub fn count<T: Clone>(of: &Part<T>) -> usize { of.items.len() }",
    );
    assert_eq!(view["types"].find("name", "Bare.Ref")["kind"].str(), "inline");
    let names = |owner| methods(&view, owner);
    let (lent, changed, owned) = (names("Bare.Ref"), names("Bare.Mut"), names("Bare.Box"));
    assert!(lent.contains(&"rest") && !lent.contains(&"rest_mut"), "{lent:?}");
    assert!(changed.contains(&"rest_mut") && !changed.contains(&"into_first"), "{changed:?}");
    assert!(owned.contains(&"into_first"), "{owned:?}");
    assert!(view["functions"].list().iter().any(|f| f["name"].str() == "count"));
}

#[test]
fn what_the_crate_has_named_keeps_its_name() {
    let view = view(
        "#[blood::expose] pub type Bare<T> = Part<T>;
         #[blood::expose] pub type PartRef<'a, T> = &'a Part<T>;",
    );
    assert!(methods(&view, "PartRef").contains(&"rest"));
    assert!(methods(&view, "Bare.Ref").is_empty());
    assert!(methods(&view, "Bare.Mut").contains(&"at_mut"));
}

#[test]
fn a_bare_type_that_cannot_be_named() {
    for (source, why) in [
        ("#[blood::expose(methods = [into_first])] pub type Bare<T> = Part<T>;", "have different methods"),
        ("#[blood::expose(data)] pub type Bare<T> = Part<T>;", "have different methods"),
        (
            "#[blood::expose] pub type Bare<T> = Part<T>; #[blood::expose] pub type Other<T> = Part<T>;",
            "`Other` is there already, as `Bare`",
        ),
        (
            "#[blood::expose] pub type Bare<T> = Part<T>;
             pub mod other { #[blood::visible] pub struct Bare { pub(crate) _a: std::cell::Cell<u8> } }",
            "is there already",
        ),
    ] {
        let out = compile(&fresh_dir("unsized"), "bad", &[], &format!("{PART}{source}"));
        assert_eq!(out.status.code(), Some(1), "{source}\n{}", stderr(&out));
        assert!(stderr(&out).contains(why), "{source}\n{}", stderr(&out));
    }
}
