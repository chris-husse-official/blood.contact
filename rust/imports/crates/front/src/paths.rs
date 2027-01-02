//! The same names as at the top, and items with more than one path.

pub struct Top(Vec<u8>);

impl Top {
    pub fn new() -> Top {
        Top(vec![1, 2])
    }

    pub fn get(&self) -> u32 {
        self.0.len() as u32
    }
}

impl Default for Top {
    fn default() -> Self {
        Top::new()
    }
}

pub fn free(x: &Top) -> crate::Kind {
    crate::Kind::Number(x.get())
}

/// An enum in a module.
pub enum Turn {
    Left,
    Right(u8),
}

pub fn turned(x: Turn) -> Turn {
    match x {
        Turn::Left => Turn::Right(1),
        Turn::Right(_) => Turn::Left,
    }
}

/// An enum that may get more variants in another version. This one has two.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Mode {
    Once,
    Times(u8),
}

pub fn count(x: Mode) -> u8 {
    match x {
        Mode::Once => 1,
        Mode::Times(n) => n,
    }
}

pub fn mode(count: u8) -> Mode {
    if count == 1 { Mode::Once } else { Mode::Times(count) }
}

pub mod deep {
    /// At the top as well, which is shorter.
    pub struct Short(u8);

    impl Short {
        pub fn new(x: u8) -> Short {
            Short(x)
        }

        pub fn get(&self) -> u8 {
            self.0
        }
    }
}

pub mod z {
    /// `paths::y::Equal` is as long, and comes first.
    pub struct Equal(u8);

    impl Equal {
        pub fn new(x: u8) -> Equal {
            Equal(x)
        }

        pub fn get(&self) -> u8 {
            self.0
        }
    }
}

pub mod y {
    pub use super::z::Equal;
}
