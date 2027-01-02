//! `PathBuf` is `std.path.OsPath`, which is its bytes, whether they are UTF-8 or not.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[cfg_attr(blood, blood::visible)]
pub fn path_same(path: PathBuf, more: Vec<PathBuf>, pair: (Option<PathBuf>, u8)) -> (Vec<PathBuf>, Option<PathBuf>) {
    ([path].into_iter().chain(more).collect(), pair.0)
}

#[cfg_attr(blood, blood::visible)]
pub fn path_lent(path: &PathBuf, more: &[PathBuf]) -> Vec<PathBuf> {
    more.iter().chain([path]).cloned().collect()
}

/// What is lent is a copy, in both directions.
#[cfg_attr(blood, blood::visible)]
pub fn path_parent(path: &Path) -> Option<&Path> {
    path.parent()
}

#[cfg_attr(blood, blood::visible)]
pub fn path_name(path: &Path) -> &OsStr {
    path.file_name().unwrap_or_default()
}

#[cfg_attr(blood, blood::visible)]
pub fn path_join(path: Option<&Path>, name: &OsStr) -> PathBuf {
    path.unwrap_or(Path::new("none")).join(name)
}

/// The bytes of a name that is no text in UTF-8.
#[cfg_attr(blood, blood::visible)]
pub fn path_bytes(path: &Path) -> Vec<u8> {
    path.as_os_str().as_encoded_bytes().to_vec()
}

#[cfg_attr(blood, blood::visible)]
pub fn path_sizes(all: BTreeMap<PathBuf, u64>) -> BTreeMap<PathBuf, u64> {
    all.into_iter().filter(|(_, size)| *size > 1).collect()
}

/// An error holds the path, next to other data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub enum PathError {
    Missing(PathBuf),
    NotAText { path: PathBuf, at: u32 },
}

#[cfg_attr(blood, blood::visible)]
pub fn path_open(path: &Path) -> Result<String, PathError> {
    if path.as_os_str().is_empty() {
        return Err(PathError::Missing("nowhere".into()));
    }
    path.to_str().map(str::to_string).ok_or(PathError::NotAText { path: path.into(), at: 1 })
}

/// An object that has one.
#[cfg_attr(blood, blood::visible)]
pub struct PathRoot {
    root: PathBuf,
}

impl PathRoot {
    pub fn new(root: impl Into<PathBuf>) -> PathRoot {
        PathRoot { root: root.into() }
    }

    pub fn at(root: &Path) -> PathRoot {
        PathRoot { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Blood gives a name for each.
    pub fn each(&self, names: u32, mut name: impl FnMut(&Path, u32) -> PathBuf) -> Vec<PathBuf> {
        (0..names).map(|n| name(&self.root, n)).collect()
    }
}


/// A list of borrows is a list of copies.
#[cfg_attr(blood, blood::visible)]
pub fn path_ancestors(path: &Path) -> Vec<&Path> {
    path.ancestors().collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn path_absolute<'a>(path: &'a Path, root: Option<Cow<'_, Path>>) -> Cow<'a, Path> {
    match root {
        Some(root) if path.is_relative() => root.join(path).into(),
        _ => path.into(),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn path_mapped(all: Vec<PathBuf>, map: impl Fn(Cow<'_, Path>) -> Cow<'static, Path>) -> Vec<PathBuf> {
    all.iter().map(|path| map(path.into()).into_owned()).collect()
}
