// refused: `f` cannot be exposed: the closure `g` has `Cow<'_, str>` in its type, which is a borrow that the closure gives, and Blood cannot promise to keep it: 
#[blood::visible] pub struct Obj { v: Vec<u8> }
#[blood::visible] #[derive(Clone, Copy)] pub struct Bits { v: u64 }
#[blood::visible] pub fn f(g: impl Fn(&str) -> std::borrow::Cow<'_, str>) { loop {} }
