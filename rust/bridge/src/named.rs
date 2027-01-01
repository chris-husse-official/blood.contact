//! Types with the names that the bridge once gave to its own: `NameRef`, `NameMut`, `AnyName`, `NameVariant`, `StartedNameAsk`,
//! `Place`, `Places`, `Values`, `Pending`, and the function `wait_any`. A crate may use all of them, and Blood adds its own next
//! to them.

/// An object that is lent, started, and has all the others around it.
#[cfg_attr(blood, blood::visible)]
pub struct Name(String);

#[cfg_attr(blood, blood::visible)]
pub struct NameRef {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct NameMut {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct AnyName {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct StartedNameAsk {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct Place {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct Places {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct Values {
    pub n: u64,
}
#[cfg_attr(blood, blood::visible)]
pub struct Pending {
    pub n: u64,
}

/// What a name can be: an enum with an object in it, which Blood takes apart.
#[cfg_attr(blood, blood::visible)]
pub enum Naming {
    Known(Name),
    Unknown,
}
#[cfg_attr(blood, blood::visible)]
pub struct NamingVariant {
    pub n: u64,
}

impl Name {
    pub fn new(text: &str) -> Name {
        Name(text.into())
    }
    pub fn text(&self) -> &str {
        &self.0
    }
    pub fn itself(&self) -> &Name {
        self
    }
    pub fn to_change(&mut self) -> &mut Name {
        self
    }
    pub fn add(&mut self, text: &str) {
        self.0.push_str(text);
    }
    pub async fn ask(&self) -> u64 {
        self.0.len() as u64
    }
    pub fn all(&self) -> (NameRef, NameMut, AnyName, StartedNameAsk) {
        (NameRef { n: 1 }, NameMut { n: 2 }, AnyName { n: 3 }, StartedNameAsk { n: 4 })
    }
}

impl Naming {
    pub fn of(text: &str) -> Naming {
        if text.is_empty() { Naming::Unknown } else { Naming::Known(Name::new(text)) }
    }
    pub fn other(&self) -> NamingVariant {
        NamingVariant { n: 5 }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn wait_any(a: Place, b: Places, c: Values, d: Pending) -> u64 {
    a.n + b.n + c.n + d.n
}

/// Lends a value, a list to change, and a list to look at.
pub struct Row<T>(Vec<T>);

#[cfg_attr(blood, blood::expose)]
pub type NamedRow<T> = Row<T>;

impl<T> Row<T> {
    pub fn new(all: Vec<T>) -> Row<T> {
        Row(all)
    }
    pub fn first(&mut self) -> Option<&mut T> {
        self.0.first_mut()
    }
    pub fn to_change(&mut self) -> &mut [T] {
        &mut self.0
    }
    pub fn all(&self) -> &[T] {
        &self.0
    }
}
