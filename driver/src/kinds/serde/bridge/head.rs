// Blood's own types for Rust's `serde`. This file is no part of the driver: `wrappers.rs` puts it, as a module, into
// each crate that has a function for any type with `Serialize` or `Deserialize`. `conformance/formats` compiles it too, to
// test it against what serde's own derive does.
//
// Such a function is called with the type [`Blood`]. It holds a value as `u64` words and one text, which `std/serde.blood`
// of Blood documents, and the description of the value's type. What serde's derive would have compiled for that type,
// this walks: it makes the same calls to the format, with the same names, lengths and hints. So every format gives the
// same bytes, and the same errors.
//
// The words of a value come from Blood. If they do not fit the description, an index is out of bounds and the call
// panics, which ends the Blood program. Input is checked by serde and by the format, like for any Rust type.

use super::rt;
use super::serde::de::{
    self, Deserialize, DeserializeSeed, Deserializer, EnumAccess, IgnoredAny, MapAccess, SeqAccess,
    Unexpected, VariantAccess, Visitor,
};
use super::serde::ser::{
    Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleVariant, Serializer,
};
use rt::borrow::Cow;
use rt::boxed::Box;
use rt::cell::Cell;
use rt::collections::BTreeMap;
use rt::fmt;
use rt::future::Future;
use rt::marker::PhantomData;
use rt::option::Option::{self, None, Some};
use rt::pin::Pin;
use rt::prelude::v1::*;
use rt::result::Result::{self, Err, Ok};
use rt::string::String;
use rt::sync::RwLock;
use rt::task::{Context, Poll};
use rt::vec::Vec;

/// How deeply the lists, maps, structs and enums of a value may be nested. `serde` recurses, and so does Blood.
const MAX_DEPTH: usize = 128;

/// How many elements that take no words a list may have. The input can claim any number of them for free.
const MAX_EMPTY: u64 = 1 << 20;

