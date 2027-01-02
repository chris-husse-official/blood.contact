// refused: it holds a `&Part`, which is a borrow
#[blood::visible]
pub struct Part { at: Vec<u8> }
#[blood::visible]
pub struct Whole { parts: Vec<Part> }
impl Whole { pub fn placed(&self) -> Vec<(u16, &Part)> { self.parts.iter().map(|p| (p.at.len() as u16, p)).collect() } }
