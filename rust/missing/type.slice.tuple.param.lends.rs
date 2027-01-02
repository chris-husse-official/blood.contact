// refused: its result borrows from `points`, which crosses as a copy
#[blood::visible]
pub struct Line2<'a> { points: &'a [(f64, f64)], seen: Vec<u8> }
impl<'a> Line2<'a> { pub fn data(mut self, points: &'a [(f64, f64)]) -> Self { self.points = points; self.seen.push(1); self } }
