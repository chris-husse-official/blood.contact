//! The corners of the wrapper contract that `geom` does not reach: every kind of word, nesting, objects
//! by value and inside results, and items the wrappers have to find by a path.

// The wrappers contain `unsafe`; a crate that forbids it for itself must still build.

pub mod beside;
pub mod borrowed;
pub mod changed;
pub mod empty;
pub mod changed_if;
pub mod fields;
pub mod generic;
pub mod lent_data;
pub mod lent_parts;
pub mod owned;
pub mod packed;
pub mod phantom;
pub mod single;
pub mod unions;
pub mod wide;

mod hidden {
    /// Reachable only through the re-export in the crate root.
    #[cfg_attr(blood, blood::visible)]
    pub struct Token {
        id: u32,
        text: String,
    }

    impl Token {
        pub fn new(id: u32, text: &str) -> Token {
            Token { id, text: text.to_string() }
        }
        pub fn id(&self) -> u32 {
            self.id
        }
        /// Takes the object by value.
        pub fn into_len(self) -> usize {
            self.text.len()
        }
        pub fn renamed(self, text: &str, panic: bool) -> Token {
            assert!(!panic, "asked to panic");
            Token { id: self.id, text: text.to_string() }
        }
        /// A borrow inside an `Option`, from one of two borrowed parameters.
        pub fn rest<'a>(&'a self, prefix: &str) -> Option<&'a str> {
            self.text.strip_prefix(prefix)
        }
    }
}
pub use hidden::Token;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Meters(pub f32);

#[cfg_attr(blood, blood::visible)]
pub struct Mixed {
    pub tiny: i8,
    pub flag: bool,
    pub r#type: Kind,
    pub limit: Option<i64>,
    pub size: usize,
}

#[cfg_attr(blood, blood::visible)]
pub enum Kind {
    Empty,
    Pair(u16, Meters),
    Named { small: i32 },
}

impl Mixed {
    /// A shared borrow of a value that crosses as words.
    pub fn sum(&self) -> i64 {
        let kind = match &self.r#type {
            Kind::Empty => 0,
            Kind::Pair(a, m) => *a as i64 + m.0 as i64,
            Kind::Named { small } => *small as i64,
        };
        self.tiny as i64 + self.flag as i64 + kind + self.limit.unwrap_or(0) + self.size as i64
    }
    pub fn negated(self) -> Mixed {
        Mixed {
            tiny: -self.tiny,
            flag: !self.flag,
            r#type: match self.r#type {
                Kind::Empty => Kind::Named { small: -1 },
                Kind::Pair(a, m) => Kind::Pair(!a, Meters(-m.0)),
                Kind::Named { .. } => Kind::Empty,
            },
            limit: self.limit.map(|l| -l),
            size: self.size + 1,
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn find(id: u32, fail: bool) -> Result<Option<Token>, Kind> {
    if fail {
        return Err(Kind::Pair(7, Meters(0.5)));
    }
    Ok((id != 0).then(|| Token::new(id, "found")))
}

#[cfg_attr(blood, blood::visible)]
pub fn double(xs: &mut [i32]) {
    xs.iter_mut().for_each(|x| *x *= 2);
}

#[cfg_attr(blood, blood::visible)]
pub fn tail(xs: &[i32]) -> &[i32] {
    &xs[1..]
}

#[cfg_attr(blood, blood::visible)]
pub fn scalars(a: i8, b: bool, c: f32, d: usize, e: u16) -> f64 {
    a as f64 + b as u8 as f64 + c as f64 + d as f64 + e as f64
}

/// Panics again whenever it is dropped.
struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        std::panic::panic_any(Bomb);
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn explode() {
    std::panic::panic_any(Bomb);
}

/// The result borrows from a `&mut` slice: its elements are plain data, which only `&mut` can change.
#[cfg_attr(blood, blood::visible)]
pub fn sorted(xs: &mut [i32]) -> &[i32] {
    xs.sort();
    xs
}
