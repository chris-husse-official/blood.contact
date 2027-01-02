//! A plain Rust crate. The only Blood-specific line per item is the `cfg_attr`, which is inert unless
//! compiled by `blood-rustc`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Winding {
    Clockwise,
    CounterClockwise,
    Degenerate,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub enum GeomError {
    TooFewPoints { have: u64 },
    EmptyName,
}

/// Counts the drops of the polygons it was given to, and of no others.
#[cfg_attr(blood, blood::visible)]
pub struct DropCounter {
    drops: Arc<AtomicU64>,
}

#[cfg_attr(blood, blood::visible)]
pub struct Polygon {
    name: String,
    pts: Vec<Point>,
    touches: Cell<u64>,
    drops: Option<Arc<AtomicU64>>,
}

#[cfg_attr(blood, blood::visible)]
pub fn midpoint(a: Point, b: Point) -> Point {
    Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }
}

impl DropCounter {
    pub fn new() -> DropCounter {
        DropCounter { drops: Arc::new(AtomicU64::new(0)) }
    }
    pub fn drops(&self) -> u64 {
        self.drops.load(Ordering::Relaxed)
    }
    /// The same counter, for another thing that counts its drop.
    pub(crate) fn another(&self) -> Self {
        DropCounter { drops: self.drops.clone() }
    }
    pub(crate) fn count(&self) {
        self.drops.fetch_add(1, Ordering::Relaxed);
    }
}

impl Polygon {
    pub fn new(name: &str) -> Result<Polygon, GeomError> {
        if name.is_empty() {
            return Err(GeomError::EmptyName);
        }
        Ok(Polygon { name: name.to_string(), pts: Vec::new(), touches: Cell::new(0), drops: None })
    }
    pub fn count_drop(&mut self, counter: &DropCounter) {
        self.drops = Some(counter.drops.clone());
    }
    pub fn push(&mut self, p: Point) {
        self.pts.push(p);
    }
    pub fn extend(&mut self, ps: &[Point]) {
        self.pts.extend_from_slice(ps);
    }
    /// Panics if there is no point `i`, while the polygon is lent to be changed.
    pub fn set(&mut self, i: u64, p: Point) {
        self.pts[i as usize] = p;
    }
    pub fn len(&self) -> u64 {
        self.pts.len() as u64
    }
    // site: area
    pub fn area(&self) -> Result<f64, GeomError> { // site-part: result "Result<f64, GeomError>"
        if self.pts.len() < 3 {
            return Err(GeomError::TooFewPoints { have: self.pts.len() as u64 });
        }
        Ok(self.signed_area().abs())
    }
    // site: end
    pub fn winding(&self) -> Winding {
        let a = self.signed_area();
        if a > 0.0 {
            Winding::CounterClockwise
        } else if a < 0.0 {
            Winding::Clockwise
        } else {
            Winding::Degenerate
        }
    }
    /// Returns a borrow tied to `self`: no copy.
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn point(&self, i: u64) -> Option<Point> {
        self.pts.get(i as usize).copied()
    }
    pub fn point_or_panic(&self, i: u64) -> Point {
        self.pts[i as usize]
    }
    /// Changes the polygon through a shared borrow.
    pub fn touch(&self) {
        self.touches.set(self.touches.get() + 1);
    }
    pub fn touches(&self) -> u64 {
        self.touches.get()
    }
    #[cfg_attr(blood, blood::skip)]
    pub fn debug_dump(&self) -> String {
        format!("{} {:?}", self.name, self.pts)
    }
    fn signed_area(&self) -> f64 {
        let n = self.pts.len();
        let cross = |i: usize| {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        };
        (0..n).map(cross).sum::<f64>() / 2.0
    }
}

impl Drop for Polygon {
    fn drop(&mut self) {
        if let Some(drops) = &self.drops {
            drops.fetch_add(1, Ordering::Relaxed);
        }
    }
}
