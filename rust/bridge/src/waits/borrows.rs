//! `async` functions whose result borrows from an argument, or that are given what borrows.

use super::Gate;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

/// Counts the keys that are out.
#[cfg_attr(blood, blood::visible)]
pub struct Vault {
    items: Vec<VaultItem>,
    out: AtomicU64,
}

#[cfg_attr(blood, blood::visible)]
pub struct VaultItem {
    name: String,
}

#[cfg_attr(blood, blood::visible)]
pub struct VaultKey<'a> {
    vault: &'a Vault,
    at: usize,
}

impl Vault {
    pub fn new(names: Vec<String>) -> Vault {
        Vault { items: names.into_iter().map(|name| VaultItem { name }).collect(), out: AtomicU64::new(0) }
    }
    pub fn out(&self) -> u64 {
        self.out.load(SeqCst)
    }
    fn hand_out(&self, at: usize) -> Option<VaultKey<'_>> {
        self.items.get(at)?;
        self.out.fetch_add(1, SeqCst);
        Some(VaultKey { vault: self, at })
    }
    pub async fn key(&self, gate: &Gate, at: usize) -> Option<VaultKey<'_>> {
        gate.pass().await;
        self.hand_out(at)
    }
    /// The key is out while it waits.
    pub async fn key_early(&self, gate: &Gate, at: usize) -> Result<VaultKey<'_>, String> {
        let key = self.hand_out(at);
        gate.pass().await;
        key.ok_or_else(|| format!("no item {at}"))
    }
    pub async fn name(&self, gate: &Gate, at: usize) -> &str {
        gate.pass().await;
        &self.items[at].name
    }
    pub async fn item(&self, gate: &Gate, at: usize) -> Option<&VaultItem> {
        gate.pass().await;
        self.items.get(at)
    }
    pub async fn item_mut(&mut self, gate: &Gate, at: usize) -> Option<&mut VaultItem> {
        gate.pass().await;
        self.items.get_mut(at)
    }
}

impl VaultItem {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn rename(&mut self, name: &str) {
        self.name = name.into();
    }
}

impl Drop for VaultKey<'_> {
    fn drop(&mut self) {
        self.vault.out.fetch_sub(1, SeqCst);
    }
}

impl<'a> VaultKey<'a> {
    pub fn item(&self) -> &'a VaultItem {
        &self.vault.items[self.at]
    }
    /// What it gives borrows from the vault, and not from the key.
    pub async fn item_later(&self, gate: &Gate) -> &'a VaultItem {
        gate.pass().await;
        self.item()
    }
    pub async fn next(self, gate: &Gate) -> Option<VaultKey<'a>> {
        gate.pass().await;
        self.vault.hand_out(self.at + 1)
    }
    pub async fn advance(&mut self, gate: &Gate) -> Option<&'a str> {
        gate.pass().await;
        let next = self.vault.items.get(self.at + 1)?;
        self.at += 1;
        Some(&next.name)
    }
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct VaultLabel<'a>(&'a str);

#[cfg_attr(blood, blood::visible)]
pub fn vault_label(text: &str) -> VaultLabel<'_> {
    VaultLabel(text)
}

#[cfg_attr(blood, blood::visible)]
pub async fn label_later<'a>(gate: &Gate, label: VaultLabel<'a>, other: &VaultLabel<'a>) -> (&'a str, u64) {
    gate.pass().await;
    (label.0, other.0.len() as u64)
}

#[cfg_attr(blood, blood::visible)]
pub async fn first_word_later<'a>(gate: &Gate, text: &'a str) -> &'a str {
    gate.pass().await;
    text.split(' ').next().unwrap_or(text)
}

#[cfg_attr(blood, blood::visible)]
pub async fn longer_later<'a>(gate: &Gate, a: &'a str, b: Option<&'a str>) -> Option<&'a str> {
    gate.pass().await;
    b.filter(|b| b.len() > a.len())
}

#[cfg_attr(blood, blood::visible)]
pub async fn rest_later<'a>(gate: &Gate, all: &'a [u64]) -> &'a [u64] {
    gate.pass().await;
    all.get(1..).unwrap_or(&[])
}

/// Changed while it waits, and then lent back to be read.
#[cfg_attr(blood, blood::visible)]
pub async fn sorted_later<'a>(gate: &Gate, all: &'a mut [u64]) -> &'a [u64] {
    gate.pass().await;
    all.sort();
    all
}

/// Values of Blood's that stay in Rust.
#[cfg_attr(blood, blood::visible)]
pub struct LateShelf<T: Eq + Clone>(Vec<T>);

impl<T: Eq + Clone> LateShelf<T> {
    pub fn new(all: Vec<T>) -> LateShelf<T> {
        LateShelf(all)
    }
    pub async fn get(&self, gate: &Gate, at: usize) -> Option<&T> {
        gate.pass().await;
        self.0.get(at)
    }
    /// Looks for it after the wait. Gives what is there, or what was looked for.
    pub async fn find(&self, gate: &Gate, like: &T) -> Result<&T, T> {
        gate.pass().await;
        self.0.iter().find(|one| *one == like).ok_or_else(|| like.clone())
    }
}
