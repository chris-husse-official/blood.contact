//! Lists of texts that Rust borrows: `&[&str]`.

#[cfg_attr(blood, blood::visible)]
pub fn join(texts: &[&str], between: &str) -> String {
    texts.join(between)
}

/// The place of the longest, and how many bytes all have.
#[cfg_attr(blood, blood::visible)]
pub fn longest(texts: &[&str]) -> (Option<usize>, usize) {
    let all = texts.iter().map(|text| text.len()).sum();
    ((0..texts.len()).rev().max_by_key(|i| texts[*i].len()), all)
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Default)]
pub struct Table {
    names: Vec<String>,
}

impl Table {
    /// Two lists, and an error that owns what it took from one.
    pub fn rename(mut self, from: &[&str], to: &[&str]) -> Result<Table, String> {
        for (old, new) in from.iter().zip(to) {
            let name = self.names.iter_mut().find(|name| name == old).ok_or_else(|| format!("no {old}"))?;
            *name = new.to_string();
        }
        Ok(self)
    }
    pub fn add(&mut self, names: &[&str]) {
        self.names.extend(names.iter().map(|name| name.to_string()));
    }
    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }
}
