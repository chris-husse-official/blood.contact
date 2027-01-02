//! `set` has a type of the same name.

pub struct Keys(u32);

impl Keys {
    pub fn new() -> Keys {
        Keys(1)
    }

    pub fn count(&self) -> u32 {
        self.0
    }
}

impl Default for Keys {
    fn default() -> Self {
        Keys::new()
    }
}
