//! One item for each form that an item of Rust can have, and that no other module needs.

use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;

pub use plainlib::{Above, Base, Everywhere, Lend};
pub use std::cmp::PartialOrd;
pub use std::convert::TryFrom;
pub use std::io::Seek;
pub use std::iter::{DoubleEndedIterator, ExactSizeIterator};
pub use std::ops::Deref;

/// A struct without parts.
#[cfg_attr(blood, blood::visible)]
pub struct ItemNil;

#[cfg_attr(blood, blood::visible)]
pub fn item_nil(nil: ItemNil) -> ItemNil {
    nil
}

#[cfg_attr(blood, blood::visible)]
pub extern "C" fn item_extern_c(x: u32) -> u32 {
    x + 1
}

unsafe extern "C" {
    #[cfg_attr(blood, blood::visible)]
    pub safe fn abs(x: i32) -> i32;
}

#[cfg_attr(blood, blood::visible)]
#[deprecated]
pub fn item_deprecated() -> u8 {
    1
}

macro_rules! item {
    ($name:ident) => {
        #[cfg_attr(blood, blood::visible)]
        pub fn $name() -> u8 {
            2
        }
    };
}
item!(item_of_a_macro);

#[cfg_attr(blood, blood::visible)]
pub fn item_alias(ok: bool) -> std::io::Result<u8> {
    if ok { Ok(3) } else { Err(std::io::Error::other("not ok")) }
}

#[cfg_attr(blood, blood::visible)]
pub fn item_unpin<T: Unpin>(x: T) -> T {
    x
}

#[cfg_attr(blood, blood::visible)]
pub fn item_unsized<T: ?Sized>(_: &T) -> u64 {
    size_of::<&T>() as u64
}

/// The bytes without spaces at the front: borrowed if there is none, otherwise a copy.
#[cfg_attr(blood, blood::visible)]
pub fn item_cow(bytes: &[u8]) -> Cow<'_, [u8]> {
    if bytes.first() == Some(&b' ') { Cow::Owned(bytes.trim_ascii_start().to_vec()) } else { Cow::Borrowed(bytes) }
}

#[cfg_attr(blood, blood::visible(data))]
#[non_exhaustive]
#[derive(Debug)]
pub enum ItemOpen {
    Nothing,
    Number(u8),
}

#[cfg_attr(blood, blood::visible)]
pub fn item_open(x: ItemOpen) -> ItemOpen {
    match x {
        ItemOpen::Nothing => ItemOpen::Number(0),
        ItemOpen::Number(n) => ItemOpen::Number(n + 1),
    }
}

/// Longer than what Blood can count.
#[cfg_attr(blood, blood::visible)]
pub fn item_forever() -> std::time::Duration {
    std::time::Duration::MAX
}

#[cfg_attr(blood, blood::expose(methods = [new, get, set]))]
pub type ItemCell = std::cell::Cell<u8>;

#[cfg_attr(blood, blood::expose(methods = [new, into_inner]))]
pub use std::sync::atomic::AtomicU64;

#[cfg_attr(blood, blood::expose(methods = [new, duplicate]))]
pub type ItemRc = std::rc::Rc<u8>;

#[cfg_attr(blood, blood::visible)]
pub fn item_rc_count(rc: &ItemRc) -> u64 {
    std::rc::Rc::strong_count(rc) as u64
}

#[cfg_attr(blood, blood::expose(methods = [new, insert, len]))]
pub type ItemSet = std::collections::BTreeSet<String>;

#[cfg_attr(blood, blood::expose(methods = [new, pop]))]
pub use std::path::PathBuf;

#[cfg_attr(blood, blood::visible)]
pub fn item_path(text: &str) -> PathBuf {
    text.into()
}

#[cfg_attr(blood, blood::visible)]
pub fn item_path_text(path: &PathBuf) -> String {
    path.display().to_string()
}

#[cfg_attr(blood, blood::expose(traits = [Seek], methods = [new, rewind, stream_position, set_position]))]
pub type ItemCursor = std::io::Cursor<Vec<u8>>;

#[cfg_attr(blood, blood::expose(traits = [DoubleEndedIterator, ExactSizeIterator], methods = [next, next_back, len]))]
pub type ItemBytes<'a> = std::slice::Iter<'a, u8>;

#[cfg_attr(blood, blood::visible)]
pub fn item_bytes(bytes: &[u8]) -> ItemBytes<'_> {
    bytes.iter()
}

#[cfg_attr(blood, blood::expose(traits = [TryFrom, Base, Above, Everywhere, Lend, Deref, PartialOrd],
    methods = [try_from, base, above, everywhere, lend, deref, partial_cmp]))]
pub use plainlib::Even;

pub trait ItemBase {
    fn name(&self) -> String;
}
pub trait ItemSub: ItemBase {}
struct Both;
impl ItemBase for Both {
    fn name(&self) -> String {
        "both".to_string()
    }
}
impl ItemSub for Both {}

#[cfg_attr(blood, blood::expose)]
pub type ItemBoxedSub = Box<dyn ItemSub>;
#[cfg_attr(blood, blood::expose)]
pub type ItemBoxedBase = Box<dyn ItemBase>;

#[cfg_attr(blood, blood::visible)]
pub fn item_sub() -> ItemBoxedSub {
    Box::new(Both)
}

#[cfg_attr(blood, blood::visible)]
pub fn item_upcast(x: ItemBoxedSub) -> ItemBoxedBase {
    x
}

#[cfg_attr(blood, blood::visible)]
pub fn item_name(x: &ItemBoxedBase) -> String {
    x.name()
}

/// What `#[async_trait]` makes of an `async fn` in a trait.
#[cfg_attr(blood, blood::visible)]
pub fn item_boxed_future<'a>(text: &'a str) -> Pin<Box<dyn Future<Output = u64> + Send + 'a>> {
    Box::pin(async { text.len() as u64 })
}
