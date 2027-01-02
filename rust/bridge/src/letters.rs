//! Names with letters that Blood does not have.

#[blood::visible]
pub fn größe(länge: u64, 名: &str) -> u64 {
    länge * 名.len() as u64
}

#[blood::visible]
pub struct Maß {
    pub höhe: u64,
}

#[blood::visible]
pub enum Übung {
    Kür { stück: u8 },
    Pflicht,
}

/// An object, as its text is not public.
#[blood::visible]
pub struct Straße(String);

impl Straße {
    pub fn neu(maß: Maß, übung: Übung) -> Self {
        let stück = if let Übung::Kür { stück } = übung { stück } else { 0 };
        Straße(format!("{} {stück}", maß.höhe))
    }

    pub fn größer(&self) -> Option<Straße> {
        Some(Straße(format!("{}!", self.0)))
    }

    pub fn é(&self) -> String {
        self.0.clone()
    }
}

/// With a type parameter.
pub struct Körbe<T>(Vec<T>);

#[blood::expose]
pub type Körbchen<T> = Körbe<T>;

impl<T> Körbe<T> {
    pub fn füllen(erster: T) -> Self {
        Körbe(vec![erster])
    }

    pub fn jeder(&self, für: impl FnMut(&T)) {
        self.0.iter().for_each(für)
    }
}
