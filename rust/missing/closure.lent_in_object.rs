// refused: Blood lends a closure for the call only
#[blood::visible]
pub struct Options<'a> { told: Option<&'a dyn Fn(u8)>, seen: Vec<u8> }
impl<'a> Options<'a> { pub fn telling(mut self, told: Option<&'a dyn Fn(u8)>) -> Self { self.told = told; self.seen.push(1); self } }
