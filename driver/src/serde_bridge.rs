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

// ---- the description of a type

pub struct Shape {
    nodes: Vec<Node>,
    root: usize,
}

/// A number in it is the index of another node. The kinds are numbered as in `std/serde.blood`.
enum Node {
    Unit,
    Bool,
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Char,
    Str,
    Bytes,
    Option(usize),
    List(usize),
    Map(usize, usize),
    Tuple(Vec<usize>),
    Array(usize, usize),
    Struct(Record),
    Enum(Enum),
    /// Whatever the format has: `null`, a `bool`, a number, a text, a list, or a map with texts as keys. The first word
    /// says which.
    Any,
}

// What an `Any` is.
const IS_NULL: u64 = 0;
const IS_BOOL: u64 = 1;
const IS_U64: u64 = 2;
const IS_I64: u64 = 3;
const IS_F64: u64 = 4;
const IS_STR: u64 = 5;
const IS_LIST: u64 = 6;
const IS_MAP: u64 = 7;

/// A struct, or a variant.
struct Record {
    name: &'static str,
    /// `struct Order`, `struct variant Figure::Box`: for messages.
    what: String,
    form: Form,
    /// A field that is not there is an error, not ignored.
    deny: bool,
    /// It has the fields of another struct among its own, so `serde` treats it as a map.
    flat: bool,
    /// The field that is a map with all that no other one takes. It has no name.
    rest: Option<usize>,
    fields: Vec<Field>,
    /// The number of words with bits before the fields.
    bit_words: usize,
    /// All names and aliases, in the order of the fields.
    names: &'static [&'static str],
    /// The same, sorted, each with its field.
    sorted: Vec<(&'static str, usize)>,
}

struct Field {
    name: &'static str,
    /// For a field that may be missing: its bit.
    bit: Option<usize>,
    /// An `Option` without a default: it may be missing in a map, but not in a sequence.
    by_name_only: bool,
    of: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Unit,
    Newtype,
    Tuple,
    Record,
}

struct Enum {
    name: &'static str,
    tagging: Tagging,
    deny: bool,
    variants: Vec<Record>,
    names: &'static [&'static str],
}

#[derive(Clone, Copy)]
enum Tagging {
    External,
    Internal(&'static str),
    /// The names of the tag and of the content.
    Adjacent(&'static [&'static str; 2]),
    Untagged,
}

const DENY_UNKNOWN: u64 = 1;
const FLATTENED: u64 = 2;
const UNTAGGED: u64 = 4;
const MAY_MISS: u64 = 1;
const BY_NAME_ONLY: u64 = 2;
const REST: u64 = 4;

struct Reader<'a> {
    words: &'a [u64],
    at: usize,
    text: &'static str,
    /// Where each node starts in `words`.
    starts: Vec<usize>,
}

/// A name, and the node that is meant: a transparent struct that holds itself needs a number before it has a kind.
const SAME: u64 = 22;

impl Reader<'_> {
    fn word(&mut self) -> u64 {
        self.at += 1;
        self.words[self.at - 1]
    }

    fn index(&mut self) -> usize {
        self.word() as usize
    }

    /// A node that the current one is made of.
    fn of(&mut self) -> usize {
        let mut node = self.index();
        // Each step is a struct around the next, so there are fewer than there are nodes.
        for _ in 0..self.starts.len() {
            let start = self.starts[node];
            if self.words[start] != SAME {
                return node;
            }
            node = self.words[start + 3] as usize;
        }
        rt::panic!("Blood describes a type that holds nothing but itself")
    }

    fn text(&mut self) -> &'static str {
        let start = self.index();
        let len = self.index();
        &self.text[start..start + len]
    }

    fn record(&mut self, name: &'static str, what: String, form: Form) -> Record {
        let flags = self.word();
        let (mut fields, mut names, mut sorted, mut bits) = (Vec::new(), Vec::new(), Vec::new(), 0);
        let mut rest = None;
        for i in 0..self.index() {
            let (name, alias, about, of) = (self.text(), self.text(), self.word(), self.of());
            // In the order that serde's derive has them in its messages.
            for name in [name.min(alias), name.max(alias)] {
                if !name.is_empty() {
                    names.push(name);
                    sorted.push((name, i));
                }
            }
            let bit = (about & MAY_MISS != 0).then(|| {
                bits += 1;
                bits - 1
            });
            if about & REST != 0 {
                rest = Some(i);
            }
            fields.push(Field { name, bit, by_name_only: about & BY_NAME_ONLY != 0, of });
        }
        sorted.sort_unstable();
        Record {
            name,
            what,
            form,
            deny: flags & DENY_UNKNOWN != 0 && form != Form::Unit,
            flat: flags & FLATTENED != 0,
            rest,
            fields,
            bit_words: bits.div_ceil(64),
            names: names.leak(),
            sorted,
        }
    }

    fn node(&mut self) -> Node {
        match self.word() {
            0 => Node::Unit,
            1 => Node::Bool,
            2 => Node::U8,
            3 => Node::U16,
            4 => Node::U32,
            5 => Node::U64,
            6 => Node::I8,
            7 => Node::I16,
            8 => Node::I32,
            9 => Node::I64,
            10 => Node::F32,
            11 => Node::F64,
            12 => Node::Char,
            13 => Node::Str,
            14 => Node::Bytes,
            15 => Node::Option(self.of()),
            16 => Node::List(self.of()),
            17 => Node::Map(self.of(), self.of()),
            18 => {
                let count = self.index();
                Node::Tuple((0..count).map(|_| self.of()).collect())
            }
            19 => Node::Array(self.index(), self.of()),
            20 => {
                let name = self.text();
                Node::Struct(self.record(name, rt::format!("struct {name}"), Form::Record))
            }
            21 => {
                let (name, flags, tag, content) = (self.text(), self.word(), self.text(), self.text());
                let count = self.index();
                let variants: Vec<Record> = (0..count)
                    .map(|_| {
                        let variant = self.text();
                        let (form, what) = match self.word() {
                            0 => (Form::Unit, "unit"),
                            1 => (Form::Newtype, "newtype"),
                            2 => (Form::Tuple, "tuple"),
                            _ => (Form::Record, "struct"),
                        };
                        self.record(variant, rt::format!("{what} variant {name}::{variant}"), form)
                    })
                    .collect();
                let names: Vec<_> = variants.iter().map(|v| v.name).collect();
                let tagging = if flags & UNTAGGED != 0 {
                    Tagging::Untagged
                } else if tag.is_empty() {
                    Tagging::External
                } else if content.is_empty() {
                    Tagging::Internal(tag)
                } else {
                    Tagging::Adjacent(Box::leak(Box::new([tag, content])))
                };
                Node::Enum(Enum {
                    name,
                    tagging,
                    deny: flags & DENY_UNKNOWN != 0,
                    variants,
                    names: names.leak(),
                })
            }
            SAME => {
                self.text();
                self.index();
                Node::Unit
            }
            23 => Node::Any,
            kind => rt::panic!("Blood describes a type of the unknown kind {kind}"),
        }
    }
}

impl Record {
    #[inline]
    fn find<const FLAT: bool>(&self, guess: usize, name: &[u8]) -> Option<usize> {
        // Most input has the fields in their order.
        if let Some(field) = self.fields.get(guess) {
            if field.name.as_bytes() == name && (!FLAT || self.rest != Some(guess)) {
                return Some(guess);
            }
        }
        let at = self.sorted.binary_search_by(|(known, _)| known.as_bytes().cmp(name)).ok()?;
        Some(self.sorted[at].1)
    }

    fn has(&self, field: &Field, words: &[u64], start: usize) -> bool {
        field.bit.map_or(true, |bit| words[start + bit / 64] >> (bit % 64) & 1 != 0)
    }
}

/// The descriptions stay for as long as the process runs: there is one for each type that the program uses here.
static SHAPES: RwLock<BTreeMap<(u64, u64), &'static Shape>> = RwLock::new(BTreeMap::new());

const RECENT: usize = 16;

rt::thread_local! {
    /// Some of `SHAPES`, without the lock.
    static KNOWN: [Cell<Option<(u64, u64, &'static Shape)>>; RECENT] = const { [const { Cell::new(None) }; RECENT] };

    /// The type that the running function is to make, for each of its type parameters. `Deserialize` has no parameter
    /// that could say it.
    static EXPECTED: [Cell<Option<&'static Shape>>; 8] = const { [const { Cell::new(None) }; 8] };
}

/// The description of the type with this id, as a number for Blood, or 0.
pub fn known(low: u64, high: u64) -> u64 {
    KNOWN.with(|known| {
        let slot = &known[low as usize % RECENT];
        if let Some((l, h, shape)) = slot.get() {
            if (l, h) == (low, high) {
                return handle(shape);
            }
        }
        let shapes = SHAPES.read().unwrap_or_else(|e| e.into_inner());
        let Some(&shape) = shapes.get(&(low, high)) else { return 0 };
        slot.set(Some((low, high, shape)));
        handle(shape)
    })
}

/// Keeps the description that `std.serde.Shapes.finish` has written.
pub fn describe(low: u64, high: u64, words: &[u64], text: &str) -> u64 {
    let mut shapes = SHAPES.write().unwrap_or_else(|e| e.into_inner());
    let shape = *shapes.entry((low, high)).or_insert_with(|| {
        let mut reader = Reader { words, at: 0, text: String::from(text).leak(), starts: Vec::new() };
        reader.at = 1;
        let count = reader.index();
        let begin = reader.at;
        for _ in 0..count {
            let len = reader.index();
            reader.starts.push(reader.at);
            reader.at += len;
        }
        reader.at = begin;
        let nodes = (0..count).map(|_| {
            let end = reader.index() + reader.at;
            let node = reader.node();
            rt::assert_eq!(reader.at, end, "Blood's description of a type has another length");
            node
        });
        let nodes = nodes.collect();
        reader.at = 0;
        Box::leak(Box::new(Shape { nodes, root: reader.of() }))
    });
    handle(shape)
}

fn handle(shape: &'static Shape) -> u64 {
    shape as *const Shape as usize as u64
}

/// # Safety
/// The number is from [`known`] or [`describe`].
pub unsafe fn shape(handle: u64) -> &'static Shape {
    unsafe { &*(handle as usize as *const Shape) }
}

// ---- a value

/// A value of one of Blood's types, the `N`th of those that a function is generic over.
#[derive(Clone)]
pub struct Blood<'a, const N: usize> {
    shape: &'static Shape,
    words: Cow<'a, [u64]>,
    text: Cow<'a, str>,
}

impl<'a, const N: usize> Blood<'a, N> {
    /// For a call that does not keep the value.
    pub fn lent(shape: &'static Shape, words: &'a [u64], text: &'a str) -> Self {
        Blood { shape, words: Cow::Borrowed(words), text: Cow::Borrowed(text) }
    }

    pub fn owned(shape: &'static Shape, words: &[u64], text: &str) -> Self {
        Blood { shape, words: Cow::Owned(words.to_vec()), text: Cow::Owned(String::from(text)) }
    }

    /// The words and the text, for Blood to read as a value of the type `shape`.
    pub fn taken(self, shape: &'static Shape) -> (Vec<u64>, String) {
        rt::assert!(rt::ptr::eq(self.shape, shape), "Rust gives a value of another Blood type");
        (self.words.into_owned(), self.text.into_owned())
    }

    /// The elements of a list that Blood sent as one value: they share its text.
    pub fn all_lent(shape: &'static Shape, words: &'a [u64], text: &'a str) -> Vec<Self> {
        each(shape, words, text, |from, to| Blood::lent(shape, &words[from..to], text))
    }

    /// The same for a call that may keep them. Each has a text of its own, so one that is kept holds no other.
    pub fn all_owned(shape: &'static Shape, words: &[u64], text: &str) -> Vec<Self> {
        each(shape, words, text, |from, _| {
            let mut out = Out::new(shape);
            Data { nodes: &shape.nodes, words, text }.copy(shape.root, from, &mut out);
            Blood { shape, words: Cow::Owned(out.words), text: Cow::Owned(out.text) }
        })
    }

    /// The words and the text of all of them as one list, for Blood to read.
    pub fn all_taken(all: Vec<Self>, shape: &'static Shape) -> (Vec<u64>, String) {
        let mut out = Out::new(shape);
        out.words.reserve(1 + all.iter().map(|x| x.words.len()).sum::<usize>());
        out.words.push(all.len() as u64);
        for x in all {
            rt::assert!(rt::ptr::eq(x.shape, shape), "Rust gives a value of another Blood type");
            Data { nodes: &shape.nodes, words: &x.words, text: &x.text }.copy(shape.root, 0, &mut out);
        }
        (out.words, out.text)
    }
}

/// `make` gets where each element of the list starts and ends.
fn each<T>(shape: &'static Shape, words: &[u64], text: &str, make: impl Fn(usize, usize) -> T) -> Vec<T> {
    let data = Data { nodes: &shape.nodes, words, text };
    // Only elements without words can be more than there are words.
    let mut all = Vec::with_capacity(words.len().min(words[0] as usize));
    let mut at = 1;
    for _ in 0..words[0] {
        let end = data.skip(shape.root, at);
        all.push(make(at, end));
        at = end;
    }
    all
}

impl<const N: usize> fmt::Debug for Blood<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value of Blood's")
    }
}

impl<const N: usize> Serialize for Blood<'_, N> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let data = Data { nodes: &self.shape.nodes, words: &self.words, text: &self.text };
        Part::new(&data, self.shape.root, 0).serialize(s)
    }
}

impl<'de, const N: usize> Deserialize<'de> for Blood<'static, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let Some(shape) = EXPECTED.with(|e| e[N].get()) else {
            return Err(de::Error::custom(
                "the Rust library makes a Blood value where no call says of which type: on another thread, or in a drop",
            ));
        };
        let (words, text) = read(shape, d)?;
        Ok(Blood { shape, words: Cow::Owned(words), text: Cow::Owned(text) })
    }
}

/// The words and the text of a value of the type `shape`.
pub fn read<'de, D: Deserializer<'de>>(shape: &'static Shape, d: D) -> Result<(Vec<u64>, String), D::Error> {
    let mut out = Out::new(shape);
    Make { out: &mut out, node: shape.root }.deserialize(d)?;
    Ok((out.words, out.text))
}

/// Until this is dropped, a `Blood<N>` that is deserialized on this thread is of the type `shape`.
pub struct Expected<const N: usize> {
    before: Option<&'static Shape>,
    /// Not `Send`: it belongs to its thread.
    _thread: PhantomData<*const ()>,
}

pub fn expect<const N: usize>(shape: &'static Shape) -> Expected<N> {
    Expected { before: EXPECTED.with(|e| e[N].replace(Some(shape))), _thread: PhantomData }
}

impl<const N: usize> Drop for Expected<N> {
    fn drop(&mut self) {
        // A call within the call has its own types.
        let _ = EXPECTED.try_with(|e| e[N].set(self.before));
    }
}

/// A future that knows the type it is to read, wherever it is polled.
pub struct Expecting<const N: usize, F> {
    shape: &'static Shape,
    future: Pin<Box<F>>,
}

pub fn expecting<const N: usize, F: Future>(shape: &'static Shape, future: F) -> Expecting<N, F> {
    Expecting { shape, future: Box::pin(future) }
}

impl<const N: usize, F: Future> Future for Expecting<N, F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let _expected = expect::<N>(self.shape);
        self.future.as_mut().poll(context)
    }
}

// ---- from Blood

struct Data<'a> {
    nodes: &'static [Node],
    words: &'a [u64],
    text: &'a str,
}

/// A part of a value: what serde sees as a value of its own.
struct Part<'a> {
    data: &'a Data<'a>,
    node: usize,
    start: usize,
    /// Where it ends, once a format has gone through it.
    end: Cell<usize>,
}

const UNREAD: usize = usize::MAX;

impl<'a> Part<'a> {
    fn new(data: &'a Data<'a>, node: usize, start: usize) -> Self {
        Part { data, node, start, end: Cell::new(UNREAD) }
    }

    /// Where the next part starts. A format may leave a part out.
    #[inline]
    fn end(&self) -> usize {
        let end = self.end.get();
        if end == UNREAD { self.data.skip(self.node, self.start) } else { end }
    }

    /// The only word of the part.
    #[inline]
    fn word(&self) -> u64 {
        self.end.set(self.start + 1);
        self.data.words[self.start]
    }
}

impl Data<'_> {
    fn text(&self, start: usize) -> &str {
        let from = self.words[start] as usize;
        &self.text[from..from + self.words[start + 1] as usize]
    }

    #[cold]
    fn skip(&self, node: usize, start: usize) -> usize {
        match &self.nodes[node] {
            Node::Unit => start,
            Node::Str => start + 2,
            Node::Bytes => start + 1 + (self.words[start] as usize).div_ceil(8),
            Node::Option(of) if self.words[start] != 0 => self.skip(*of, start + 1),
            Node::List(of) => (0..self.words[start]).fold(start + 1, |at, _| self.skip(*of, at)),
            Node::Map(key, value) => {
                (0..self.words[start]).fold(start + 1, |at, _| self.skip(*value, self.skip(*key, at)))
            }
            Node::Tuple(parts) => parts.iter().fold(start, |at, of| self.skip(*of, at)),
            Node::Array(count, of) => (0..*count).fold(start, |at, _| self.skip(*of, at)),
            Node::Struct(record) => self.skip_record(record, start),
            Node::Enum(e) => self.skip_record(&e.variants[self.words[start] as usize], start + 1),
            Node::Any => match self.words[start] {
                IS_NULL => start + 1,
                IS_STR => start + 3,
                IS_LIST => (0..self.words[start + 1]).fold(start + 2, |at, _| self.skip(node, at)),
                // The key is a text.
                IS_MAP => (0..self.words[start + 1]).fold(start + 2, |at, _| self.skip(node, at + 2)),
                _ => start + 2,
            },
            _ => start + 1,
        }
    }

    fn skip_record(&self, record: &Record, start: usize) -> usize {
        let there = record.fields.iter().filter(|f| record.has(f, self.words, start));
        there.fold(start + record.bit_words, |at, f| self.skip(f.of, at))
    }

    /// Puts the part at the end of `out`, with its texts, and says where the next one starts.
    fn copy(&self, node: usize, start: usize, out: &mut Out) -> usize {
        let as_it_is = |out: &mut Out, end: usize| {
            out.words.extend_from_slice(&self.words[start..end]);
            end
        };
        match &self.nodes[node] {
            Node::Str => {
                out.put_text(self.text(start));
                start + 2
            }
            Node::Option(of) if self.words[start] != 0 => {
                let at = as_it_is(out, start + 1);
                self.copy(*of, at, out)
            }
            Node::List(of) => {
                let at = as_it_is(out, start + 1);
                (0..self.words[start]).fold(at, |at, _| self.copy(*of, at, out))
            }
            Node::Map(key, value) => {
                let at = as_it_is(out, start + 1);
                (0..self.words[start]).fold(at, |at, _| {
                    let at = self.copy(*key, at, out);
                    self.copy(*value, at, out)
                })
            }
            Node::Tuple(parts) => parts.iter().fold(start, |at, of| self.copy(*of, at, out)),
            Node::Array(count, of) => (0..*count).fold(start, |at, _| self.copy(*of, at, out)),
            Node::Struct(record) => self.copy_record(record, start, out),
            Node::Enum(e) => {
                let at = as_it_is(out, start + 1);
                self.copy_record(&e.variants[self.words[start] as usize], at, out)
            }
            Node::Any => match self.words[start] {
                IS_STR => {
                    out.words.push(IS_STR);
                    out.put_text(self.text(start + 1));
                    start + 3
                }
                IS_LIST => {
                    let at = as_it_is(out, start + 2);
                    (0..self.words[start + 1]).fold(at, |at, _| self.copy(node, at, out))
                }
                IS_MAP => {
                    let at = as_it_is(out, start + 2);
                    (0..self.words[start + 1]).fold(at, |at, _| {
                        out.put_text(self.text(at));
                        self.copy(node, at + 2, out)
                    })
                }
                _ => as_it_is(out, self.skip(node, start)),
            },
            // No text in it.
            _ => as_it_is(out, self.skip(node, start)),
        }
    }

    fn copy_record(&self, record: &Record, start: usize, out: &mut Out) -> usize {
        let first = start + record.bit_words;
        out.words.extend_from_slice(&self.words[start..first]);
        let there = record.fields.iter().filter(|f| record.has(f, self.words, start));
        there.fold(first, |at, f| self.copy(f.of, at, out))
    }

    /// How many fields are there.
    fn count(&self, record: &Record, start: usize) -> usize {
        if record.bit_words == 0 {
            return record.fields.len();
        }
        record.fields.iter().filter(|f| record.has(f, self.words, start)).count()
    }
}

/// Evaluates `$put` with `$x` as the value at `$at`, and goes on to the next one. The frequent kinds have a call of
/// their own with Rust's own type, as in the code that serde's derive makes: that is a third faster.
macro_rules! put {
    ($data:expr, $of:expr, $at:ident, |$x:ident| $put:expr) => {{
        let data = $data;
        macro_rules! word {
            ($value:expr) => {{
                let $x = &$value;
                $put?;
                $at += 1;
            }};
        }
        match &data.nodes[$of] {
            Node::Str => {
                let $x = data.text($at);
                $put?;
                $at += 2;
            }
            Node::Bool => word!(data.words[$at] != 0),
            Node::U32 => word!(data.words[$at] as u32),
            Node::U64 => word!(data.words[$at]),
            Node::I32 => word!(data.words[$at] as i32),
            Node::I64 => word!(data.words[$at] as i64),
            Node::F64 => word!(f64::from_bits(data.words[$at])),
            _ => {
                let part = Part::new(data, $of, $at);
                let $x = &part;
                $put?;
                $at = part.end();
            }
        }
    }};
}

/// Puts the fields of `$record`, whose words start at `$start`, with `$put` into anything of serde's that takes fields,
/// and says with `$skip` which one is missing. Gives the end of the last.
macro_rules! put_fields {
    ($data:expr, $record:expr, $start:expr, |$name:ident, $x:ident| $put:expr, $skip:expr) => {{
        let (data, record, start): (&Data<'_>, &'static Record, usize) = ($data, $record, $start);
        let mut at = start + record.bit_words;
        for field in &record.fields {
            let $name = field.name;
            if record.has(field, data.words, start) {
                put!(data, field.of, at, |$x| $put);
            } else {
                $skip?;
            }
        }
        at
    }};
}

impl Serialize for Part<'_> {
    #[inline]
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Data { nodes, words, .. } = *self.data;
        match &nodes[self.node] {
            Node::Unit => {
                self.end.set(self.start);
                s.serialize_unit()
            }
            Node::Bool => s.serialize_bool(self.word() != 0),
            Node::U8 => s.serialize_u8(self.word() as u8),
            Node::U16 => s.serialize_u16(self.word() as u16),
            Node::U32 => s.serialize_u32(self.word() as u32),
            Node::U64 => s.serialize_u64(self.word()),
            Node::I8 => s.serialize_i8(self.word() as i8),
            Node::I16 => s.serialize_i16(self.word() as i16),
            Node::I32 => s.serialize_i32(self.word() as i32),
            Node::I64 => s.serialize_i64(self.word() as i64),
            Node::F32 => s.serialize_f32(f32::from_bits(self.word() as u32)),
            Node::F64 => s.serialize_f64(f64::from_bits(self.word())),
            Node::Char => {
                s.serialize_char(char::from_u32(self.word() as u32).expect("Blood's `Char` is one"))
            }
            Node::Str => {
                self.end.set(self.start + 2);
                s.serialize_str(self.data.text(self.start))
            }
            Node::Bytes => {
                let len = words[self.start] as usize;
                let held = &words[self.start + 1..][..len.div_ceil(8)];
                self.end.set(self.start + 1 + held.len());
                let mut bytes: Vec<u8> = held.iter().flat_map(|w| w.to_le_bytes()).collect();
                bytes.truncate(len);
                s.serialize_bytes(&bytes)
            }
            Node::Option(of) => {
                if self.word() == 0 {
                    return s.serialize_none();
                }
                let (mut at, done) = (self.start + 1, Cell::new(None));
                put!(self.data, *of, at, |x| s.serialize_some(x).map(|ok| done.set(Some(ok))));
                self.end.set(at);
                Ok(done.into_inner().expect("it went well"))
            }
            Node::List(of) => {
                let count = self.word();
                let mut s = s.serialize_seq(Some(count as usize))?;
                let mut at = self.start + 1;
                for _ in 0..count {
                    put!(self.data, *of, at, |x| s.serialize_element(x));
                }
                self.end.set(at);
                s.end()
            }
            Node::Map(key, value) => {
                let count = self.word();
                let mut s = s.serialize_map(Some(count as usize))?;
                let mut at = self.start + 1;
                for _ in 0..count {
                    let k = Part::new(self.data, *key, at);
                    // The value starts where the key ends, which is known before the key is written.
                    at = self.data.skip(*key, at);
                    put!(self.data, *value, at, |x| s.serialize_entry(&k, x));
                }
                self.end.set(at);
                s.end()
            }
            Node::Tuple(parts) => self.tuple(s, parts.len(), |i| parts[i]),
            Node::Array(count, of) => self.tuple(s, *count, |_| *of),
            Node::Struct(record) => {
                let (done, end) = self.record(s, record, record.name, self.start, None)?;
                self.end.set(end);
                Ok(done)
            }
            Node::Enum(e) => {
                let number = words[self.start];
                let (done, end) = self.variant(s, e, number as u32, &e.variants[number as usize])?;
                self.end.set(end);
                Ok(done)
            }
            Node::Any => self.any(s),
        }
    }
}

impl Part<'_> {
    fn any<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let words = self.data.words;
        let mut at = self.start + 2;
        let done = match words[self.start] {
            IS_NULL => {
                at = self.start + 1;
                s.serialize_unit()?
            }
            IS_BOOL => s.serialize_bool(words[at - 1] != 0)?,
            IS_U64 => s.serialize_u64(words[at - 1])?,
            IS_I64 => s.serialize_i64(words[at - 1] as i64)?,
            IS_F64 => s.serialize_f64(f64::from_bits(words[at - 1]))?,
            IS_STR => {
                at = self.start + 3;
                s.serialize_str(self.data.text(self.start + 1))?
            }
            IS_LIST => {
                let count = words[at - 1];
                let mut s = s.serialize_seq(Some(count as usize))?;
                for _ in 0..count {
                    put!(self.data, self.node, at, |x| s.serialize_element(x));
                }
                s.end()?
            }
            IS_MAP => {
                let count = words[at - 1];
                let mut s = s.serialize_map(Some(count as usize))?;
                self.entries(&mut s, count, &mut at)?;
                s.end()?
            }
            kind => rt::panic!("a value of the unknown kind {kind}"),
        };
        self.end.set(at);
        Ok(done)
    }

    /// The entries of an `Any` that is a map.
    fn entries<M: SerializeMap>(&self, s: &mut M, count: u64, at: &mut usize) -> Result<(), M::Error> {
        for _ in 0..count {
            let key = self.data.text(*at);
            let value = Part::new(self.data, self.node, *at + 2);
            s.serialize_entry(key, &value)?;
            *at = value.end();
        }
        Ok(())
    }

    fn tuple<S: Serializer>(
        &self,
        s: S,
        count: usize,
        of: impl Fn(usize) -> usize,
    ) -> Result<S::Ok, S::Error> {
        let mut s = s.serialize_tuple(count)?;
        let mut at = self.start;
        for i in 0..count {
            put!(self.data, of(i), at, |x| s.serialize_element(x));
        }
        self.end.set(at);
        s.end()
    }

    /// Puts the fields of a flat record, and those of the map in it, into one map. Gives the end of the last.
    fn flat_entries<M: SerializeMap>(
        &self,
        s: &mut M,
        record: &'static Record,
        start: usize,
    ) -> Result<usize, M::Error> {
        let data = self.data;
        let mut at = start + record.bit_words;
        for (i, field) in record.fields.iter().enumerate() {
            if !record.has(field, data.words, start) {
                continue;
            }
            match &data.nodes[field.of] {
                Node::Map(key, value) if record.rest == Some(i) => {
                    at += 1;
                    for _ in 0..data.words[at - 1] {
                        let value = Part::new(data, *value, data.skip(*key, at));
                        s.serialize_entry(&Part::new(data, *key, at), &value)?;
                        at = value.end();
                    }
                }
                _ => put!(data, field.of, at, |x| s.serialize_entry(field.name, x)),
            }
        }
        Ok(at)
    }

    /// A struct, or the fields of a variant as one. `tag` is the tag that stands before the fields, and its value.
    fn record<S: Serializer>(
        &self,
        s: S,
        record: &'static Record,
        name: &'static str,
        start: usize,
        tag: Option<(&'static str, &'static str)>,
    ) -> Result<(S::Ok, usize), S::Error> {
        if record.flat {
            let mut s = s.serialize_map(None)?;
            if let Some((tag, value)) = tag {
                s.serialize_entry(tag, value)?;
            }
            let end = self.flat_entries(&mut s, record, start)?;
            return Ok((s.end()?, end));
        }
        let count = self.data.count(record, start) + usize::from(tag.is_some());
        let mut s = s.serialize_struct(name, count)?;
        if let Some((tag, value)) = tag {
            s.serialize_field(tag, value)?;
        }
        let end =
            put_fields!(self.data, record, start, |name, x| s.serialize_field(name, x), s.skip_field(name));
        Ok((s.end()?, end))
    }

    fn variant<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        number: u32,
        record: &'static Record,
    ) -> Result<(S::Ok, usize), S::Error> {
        let start = self.start + 1;
        match e.tagging {
            Tagging::External => self.external(s, e, number, record, start),
            Tagging::Internal(tag) => self.internal(s, e, tag, record, start),
            Tagging::Adjacent([tag, content]) => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                let unit = record.form == Form::Unit;
                let mut s = s.serialize_struct(e.name, if unit { 1 } else { 2 })?;
                s.serialize_field(tag, &Name { of: e.name, number, name: record.name })?;
                if !unit {
                    s.serialize_field(content, &body)?;
                }
                Ok((s.end()?, body.end.get()))
            }
            Tagging::Untagged => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                Ok((body.serialize(s)?, body.end.get()))
            }
        }
    }

    fn external<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        number: u32,
        record: &'static Record,
        start: usize,
    ) -> Result<(S::Ok, usize), S::Error> {
        match record.form {
            Form::Unit => Ok((s.serialize_unit_variant(e.name, number, record.name)?, start)),
            Form::Newtype => {
                let part = Part::new(self.data, record.fields[0].of, start);
                let done = s.serialize_newtype_variant(e.name, number, record.name, &part)?;
                Ok((done, part.end()))
            }
            Form::Tuple => {
                let mut s = s.serialize_tuple_variant(e.name, number, record.name, record.fields.len())?;
                let end = put_fields!(self.data, record, start, |_name, x| s.serialize_field(x), Ok(()));
                Ok((s.end()?, end))
            }
            Form::Record if record.flat => {
                let body = Body { part: self, e, record, start, end: Cell::new(start) };
                let done = s.serialize_newtype_variant(e.name, number, record.name, &body)?;
                Ok((done, body.end.get()))
            }
            Form::Record => {
                let count = self.data.count(record, start);
                let mut s = s.serialize_struct_variant(e.name, number, record.name, count)?;
                let end = put_fields!(
                    self.data,
                    record,
                    start,
                    |name, x| s.serialize_field(name, x),
                    s.skip_field(name)
                );
                Ok((s.end()?, end))
            }
        }
    }

    fn internal<S: Serializer>(
        &self,
        s: S,
        e: &'static Enum,
        tag: &'static str,
        record: &'static Record,
        start: usize,
    ) -> Result<(S::Ok, usize), S::Error> {
        let tagged = Some((tag, record.name));
        if record.form != Form::Newtype {
            return self.record(s, record, e.name, start, tagged);
        }
        // What is in the variant gets the tag as well, so it has to be a map of some kind.
        let (mut of, mut at) = (record.fields[0].of, start);
        while let Node::Option(some) = &self.data.nodes[of] {
            if self.data.words[at] == 0 {
                break;
            }
            (of, at) = (*some, at + 1);
        }
        match &self.data.nodes[of] {
            Node::Struct(inner) => self.record(s, inner, inner.name, at, tagged),
            Node::Unit => {
                let mut s = s.serialize_map(Some(1))?;
                s.serialize_entry(tag, record.name)?;
                Ok((s.end()?, at))
            }
            Node::Map(key, value) => {
                let count = self.data.words[at];
                let mut s = s.serialize_map(Some(count as usize + 1))?;
                s.serialize_entry(tag, record.name)?;
                at += 1;
                for _ in 0..count {
                    let k = Part::new(self.data, *key, at);
                    at = self.data.skip(*key, at);
                    put!(self.data, *value, at, |x| s.serialize_entry(&k, x));
                }
                Ok((s.end()?, at))
            }
            Node::Enum(inner) => {
                let variant = &inner.variants[self.data.words[at] as usize];
                match inner.tagging {
                    Tagging::External => {
                        let mut s = s.serialize_map(Some(2))?;
                        s.serialize_entry(tag, record.name)?;
                        let body = Body {
                            part: self,
                            e: inner,
                            record: variant,
                            start: at + 1,
                            end: Cell::new(at + 1),
                        };
                        s.serialize_entry(variant.name, &body)?;
                        Ok((s.end()?, body.end.get()))
                    }
                    _ => Err(refused_inside(e, record, "an enum with a tag of its own")),
                }
            }
            Node::Any => match self.data.words[at] {
                IS_NULL => {
                    let mut s = s.serialize_map(Some(1))?;
                    s.serialize_entry(tag, record.name)?;
                    Ok((s.end()?, at + 1))
                }
                IS_MAP => {
                    let count = self.data.words[at + 1];
                    let mut s = s.serialize_map(Some(count as usize + 1))?;
                    s.serialize_entry(tag, record.name)?;
                    at += 2;
                    Part::new(self.data, of, at).entries(&mut s, count, &mut at)?;
                    Ok((s.end()?, at))
                }
                kind => {
                    let kinds = ["", "a boolean", "an integer", "an integer", "a float", "a string"];
                    Err(refused_inside(e, record, kinds.get(kind as usize).unwrap_or(&"a sequence")))
                }
            },
            Node::List(_) => Err(refused_inside(e, record, "a sequence")),
            Node::Tuple(_) | Node::Array(..) => Err(refused_inside(e, record, "a tuple")),
            Node::Option(_) => Err(refused_inside(e, record, "an optional")),
            Node::Bool => Err(refused_inside(e, record, "a boolean")),
            Node::F32 | Node::F64 => Err(refused_inside(e, record, "a float")),
            Node::Char => Err(refused_inside(e, record, "a char")),
            Node::Str => Err(refused_inside(e, record, "a string")),
            Node::Bytes => Err(refused_inside(e, record, "a byte array")),
            _ => Err(refused_inside(e, record, "an integer")),
        }
    }
}

#[cold]
fn refused_inside<E: super::serde::ser::Error>(e: &Enum, record: &Record, what: &str) -> E {
    E::custom(rt::format_args!(
        "cannot serialize tagged newtype variant {}::{} containing {what}",
        e.name,
        record.name
    ))
}

/// The value of an adjacent tag.
struct Name {
    of: &'static str,
    number: u32,
    name: &'static str,
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_unit_variant(self.of, self.number, self.name)
    }
}

/// What a variant holds, without a word about which one it is.
struct Body<'a> {
    part: &'a Part<'a>,
    e: &'static Enum,
    record: &'static Record,
    start: usize,
    end: Cell<usize>,
}

impl Serialize for Body<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let data = self.part.data;
        let (done, end) = match self.record.form {
            Form::Unit => (s.serialize_unit()?, self.start),
            Form::Newtype => {
                let part = Part::new(data, self.record.fields[0].of, self.start);
                (part.serialize(s)?, part.end())
            }
            Form::Tuple => {
                let mut s = s.serialize_tuple(self.record.fields.len())?;
                let end =
                    put_fields!(data, self.record, self.start, |_name, x| s.serialize_element(x), Ok(()));
                (s.end()?, end)
            }
            Form::Record => self.part.record(s, self.record, self.e.name, self.start, None)?,
        };
        self.end.set(end);
        Ok(done)
    }
}

// ---- to Blood

struct Out {
    nodes: &'static [Node],
    words: Vec<u64>,
    text: String,
    depth: usize,
    /// Of the structs that are being read: the fields so far, and where each starts.
    marks: Vec<(usize, usize)>,
}

/// To forget what came after it.
struct Mark {
    words: usize,
    text: usize,
    depth: usize,
    marks: usize,
}

impl Out {
    fn new(shape: &'static Shape) -> Out {
        Out { nodes: &shape.nodes, words: Vec::new(), text: String::new(), depth: 0, marks: Vec::new() }
    }

    /// Goes into a list, a map, a struct or an enum. An error ends the whole value, so only success has to come out.
    fn enter<E: de::Error>(&mut self) -> Result<(), E> {
        if self.depth == MAX_DEPTH {
            return Err(E::custom("recursion limit exceeded"));
        }
        self.depth += 1;
        Ok(())
    }

    fn put_text(&mut self, text: &str) {
        self.words.push(self.text.len() as u64);
        self.words.push(text.len() as u64);
        self.text.push_str(text);
    }

    fn put_bytes(&mut self, bytes: &[u8]) {
        self.words.push(bytes.len() as u64);
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.words.push(u64::from_le_bytes(word));
        }
    }

    fn mark(&self) -> Mark {
        Mark { words: self.words.len(), text: self.text.len(), depth: self.depth, marks: self.marks.len() }
    }

    fn back_to(&mut self, mark: &Mark) {
        self.words.truncate(mark.words);
        self.text.truncate(mark.text);
        self.marks.truncate(mark.marks);
        self.depth = mark.depth;
    }

    /// `part` is what a list or a map gave for its next part, which `read` was to put here. A format may say that there is
    /// none although it has begun with one: what could not be read, or was cut off, is the end for some. Then nothing of
    /// that stays.
    #[inline]
    fn next<T, E>(&mut self, read: impl FnOnce(&mut Out) -> Result<Option<T>, E>) -> Result<Option<T>, E> {
        let mark = self.mark();
        let part = read(self)?;
        if part.is_none() {
            self.back_to(&mark);
        }
        Ok(part)
    }
}

/// Reads one value of the type `node` and puts it at the end of `out`.
struct Make<'o> {
    out: &'o mut Out,
    node: usize,
}

impl<'de> DeserializeSeed<'de> for Make<'_> {
    type Value = ();

    #[inline]
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let Make { out, node } = self;
        let nodes = out.nodes;
        let word = match &nodes[node] {
            Node::Unit => return <()>::deserialize(d),
            Node::Bool => u64::from(bool::deserialize(d)?),
            Node::U8 => u64::from(u8::deserialize(d)?),
            Node::U16 => u64::from(u16::deserialize(d)?),
            Node::U32 => u64::from(u32::deserialize(d)?),
            Node::U64 => u64::deserialize(d)?,
            Node::I8 => i64::from(i8::deserialize(d)?) as u64,
            Node::I16 => i64::from(i16::deserialize(d)?) as u64,
            Node::I32 => i64::from(i32::deserialize(d)?) as u64,
            Node::I64 => i64::deserialize(d)? as u64,
            Node::F32 => u64::from(f32::deserialize(d)?.to_bits()),
            Node::F64 => f64::deserialize(d)?.to_bits(),
            Node::Char => u64::from(u32::from(char::deserialize(d)?)),
            Node::Str => return d.deserialize_str(ToText(out)),
            Node::Bytes => return d.deserialize_byte_buf(ToBytes(out)),
            Node::Option(of) => return d.deserialize_option(ToOption(out, *of)),
            Node::List(of) => return d.deserialize_seq(ToList(out, *of)),
            Node::Map(key, value) => return d.deserialize_map(ToMap(out, *key, *value)),
            Node::Tuple(parts) => {
                return d.deserialize_tuple(
                    parts.len(),
                    ToTuple { out, count: parts.len(), of: |i| parts[i], array: false },
                );
            }
            Node::Array(count, of) => {
                return d.deserialize_tuple(*count, ToTuple { out, count: *count, of: |_| *of, array: true });
            }
            Node::Struct(record) => return make_record(d, out, record, record.name, false),
            Node::Enum(e) => return make_enum(d, out, e),
            Node::Any => return d.deserialize_any(ToAny(out, node)),
        };
        out.words.push(word);
        Ok(())
    }
}

struct ToText<'o>(&'o mut Out);

impl<'de> Visitor<'de> for ToText<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    #[inline]
    fn visit_str<E: de::Error>(self, text: &str) -> Result<(), E> {
        self.0.put_text(text);
        Ok(())
    }

    fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<(), E> {
        match rt::str::from_utf8(bytes) {
            Ok(text) => self.visit_str(text),
            Err(_) => Err(E::invalid_value(Unexpected::Bytes(bytes), &self)),
        }
    }
}

struct ToBytes<'o>(&'o mut Out);

impl<'de> Visitor<'de> for ToBytes<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("byte array")
    }

    fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<(), E> {
        self.0.put_bytes(bytes);
        Ok(())
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<(), E> {
        self.visit_bytes(text.as_bytes())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut bytes = Vec::new();
        while let Some(byte) = seq.next_element::<u8>()? {
            bytes.push(byte);
        }
        self.visit_bytes(&bytes)
    }
}

/// The words of an `Any`, whose node is the second.
struct ToAny<'o>(&'o mut Out, usize);

impl ToAny<'_> {
    fn put<E>(self, kind: u64, word: u64) -> Result<(), E> {
        self.0.words.extend_from_slice(&[kind, word]);
        Ok(())
    }
}

impl<'de> Visitor<'de> for ToAny<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    fn visit_bool<E: de::Error>(self, x: bool) -> Result<(), E> {
        self.put(IS_BOOL, u64::from(x))
    }

    fn visit_u64<E: de::Error>(self, x: u64) -> Result<(), E> {
        self.put(IS_U64, x)
    }

    fn visit_i64<E: de::Error>(self, x: i64) -> Result<(), E> {
        self.put(if x < 0 { IS_I64 } else { IS_U64 }, x as u64)
    }

    fn visit_f64<E: de::Error>(self, x: f64) -> Result<(), E> {
        // JSON has no such numbers.
        if x.is_finite() { self.put(IS_F64, x.to_bits()) } else { self.visit_unit() }
    }

    fn visit_str<E: de::Error>(self, x: &str) -> Result<(), E> {
        self.0.words.push(IS_STR);
        self.0.put_text(x);
        Ok(())
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        // Each could be around the next without an end.
        self.0.enter()?;
        d.deserialize_any(ToAny(&mut *self.0, self.1))?;
        self.0.depth -= 1;
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.0.words.push(IS_NULL);
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<(), A::Error> {
        self.0.words.push(IS_LIST);
        ToList(self.0, self.1).visit_seq(seq)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToAny(out, node) = self;
        out.enter()?;
        out.words.push(IS_MAP);
        let start = out.words.len();
        out.words.push(0);
        while out.next(|out| map.next_key_seed(AsText(out)))?.is_some() {
            map.next_value_seed(Make { out, node })?;
            out.words[start] += 1;
        }
        out.depth -= 1;
        Ok(())
    }
}

/// A key of an `Any`.
struct AsText<'o>(&'o mut Out);

impl<'de> DeserializeSeed<'de> for AsText<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_str(ToText(self.0))
    }
}

struct ToOption<'o>(&'o mut Out, usize);

impl<'de> Visitor<'de> for ToOption<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("option")
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.0.words.push(0);
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let ToOption(out, of) = self;
        out.words.push(1);
        // A type that is an option of itself has no list, struct or map that would count.
        let nested = usize::from(rt::matches!(out.nodes[of], Node::Option(_)));
        if nested != 0 {
            out.enter()?;
        }
        Make { out, node: of }.deserialize(d)?;
        out.depth -= nested;
        Ok(())
    }
}

struct ToList<'o>(&'o mut Out, usize);

impl<'de> Visitor<'de> for ToList<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a sequence")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let ToList(out, of) = self;
        out.enter()?;
        let start = out.words.len();
        out.words.push(0);
        let mut count: u64 = 0;
        while out.next(|out| seq.next_element_seed(Make { out, node: of }))?.is_some() {
            count += 1;
            if count > MAX_EMPTY && out.words.len() == start + 1 {
                return Err(de::Error::custom("too many elements without content"));
            }
        }
        out.words[start] = count;
        out.depth -= 1;
        Ok(())
    }
}

struct ToMap<'o>(&'o mut Out, usize, usize);

impl<'de> Visitor<'de> for ToMap<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToMap(out, key, value) = self;
        out.enter()?;
        let start = out.words.len();
        out.words.push(0);
        let mut count: u64 = 0;
        while out.next(|out| map.next_key_seed(Make { out, node: key }))?.is_some() {
            map.next_value_seed(Make { out, node: value })?;
            count += 1;
            if count > MAX_EMPTY && out.words.len() == start + 1 {
                return Err(de::Error::custom("too many entries without content"));
            }
        }
        out.words[start] = count;
        out.depth -= 1;
        Ok(())
    }
}

struct ToTuple<'o, F> {
    out: &'o mut Out,
    count: usize,
    of: F,
    array: bool,
}

impl<'de, F: Fn(usize) -> usize> Visitor<'de> for ToTuple<'_, F> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.array { "an array of length" } else { "a tuple of size" };
        rt::write!(f, "{what} {}", self.count)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        self.out.enter()?;
        for i in 0..self.count {
            if seq.next_element_seed(Make { out: &mut *self.out, node: (self.of)(i) })?.is_none() {
                return Err(de::Error::invalid_length(i, &self));
            }
        }
        self.out.depth -= 1;
        Ok(())
    }
}

// ---- structs

fn make_record<'de, D: Deserializer<'de>>(
    d: D,
    out: &mut Out,
    record: &'static Record,
    name: &'static str,
    named: bool,
) -> Result<(), D::Error> {
    let visitor = ToRecord { out, record, named: named || record.flat };
    if record.flat { d.deserialize_map(visitor) } else { d.deserialize_struct(name, record.names, visitor) }
}

struct ToRecord<'o> {
    out: &'o mut Out,
    record: &'static Record,
    /// Only a map will do. A list has no names, and they may be all that tells one variant from another.
    named: bool,
}

impl<'de> Visitor<'de> for ToRecord<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.record.what)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<(), A::Error> {
        record_from_map(self.out, self.record, None, map)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<(), A::Error> {
        if self.named {
            return Err(de::Error::invalid_type(Unexpected::Seq, &self));
        }
        record_from_seq(self.out, self.record, seq)
    }
}

/// Which fields a struct has so far.
enum Seen {
    Few(u64),
    Many(Vec<bool>),
}

impl Seen {
    fn new(count: usize) -> Seen {
        if count <= 64 { Seen::Few(0) } else { Seen::Many(rt::vec![false; count]) }
    }

    fn has(&self, i: usize) -> bool {
        match self {
            Seen::Few(bits) => bits >> i & 1 != 0,
            Seen::Many(all) => all[i],
        }
    }

    fn add(&mut self, i: usize) {
        match self {
            Seen::Few(bits) => *bits |= 1 << i,
            Seen::Many(all) => all[i] = true,
        }
    }
}

/// `tag` is a key that has been taken out of the map already.
#[inline]
fn record_from_map<'de, A: MapAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    tag: Option<&'static str>,
    map: A,
) -> Result<(), A::Error> {
    if record.flat {
        read_fields::<true, A>(out, record, tag, map)
    } else {
        read_fields::<false, A>(out, record, tag, map)
    }
}

/// `FLAT` is what the record says. The code for all other structs, the most frequent there is, has nothing of that.
fn read_fields<'de, const FLAT: bool, A: MapAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    tag: Option<&'static str>,
    mut map: A,
) -> Result<(), A::Error> {
    out.enter()?;
    let start = out.words.len();
    let first = start + record.bit_words;
    out.words.resize(first, 0);
    let marks = out.marks.len();
    let mut seen = Seen::new(record.fields.len());
    let (mut guess, mut ordered) = (0, true);
    let mut others = Vec::new();
    loop {
        let known = others.len();
        let others_of = if FLAT { Some(&mut others) } else { None };
        let Some(key) = map.next_key_seed(ToField::<FLAT> { record, guess, tag, others: others_of })? else {
            // As in `Out::next`: it may have been one of these.
            others.truncate(known);
            break;
        };
        let i = match key {
            Key::Field(i) => i,
            Key::Tag(tag) => return Err(de::Error::duplicate_field(tag)),
            Key::Unknown => {
                match others.last_mut() {
                    Some((_, value)) if FLAT => {
                        *value = map.next_value_seed(Keep { depth: out.depth })?;
                    }
                    _ => {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                continue;
            }
        };
        let field = &record.fields[i];
        if seen.has(i) {
            return Err(de::Error::duplicate_field(field.name));
        }
        seen.add(i);
        ordered &= i >= guess;
        guess = i + 1;
        out.marks.push((i, out.words.len()));
        map.next_value_seed(Make { out, node: field.of })?;
        if let Some(bit) = field.bit {
            out.words[start + bit / 64] |= 1 << (bit % 64);
        }
    }
    for (i, field) in record.fields.iter().enumerate() {
        if field.bit.is_none() && !seen.has(i) && record.rest != Some(i) {
            return Err(de::Error::missing_field(field.name));
        }
    }
    if let (true, Some(i)) = (FLAT, record.rest) {
        let Node::Map(key, value) = out.nodes[record.fields[i].of] else {
            rt::panic!("Blood collects fields in what is no map")
        };
        ordered &= i >= guess;
        out.marks.push((i, out.words.len()));
        ToMap(out, key, value).visit_map(KeptMap { left: &others, value: None, error: PhantomData })?;
    }
    if !ordered {
        in_order(&mut out.words, first, &out.marks[marks..]);
    }
    out.marks.truncate(marks);
    out.depth -= 1;
    Ok(())
}

/// Puts the fields into the order that Blood reads them in. A text stays where it is.
#[cold]
fn in_order(words: &mut Vec<u64>, first: usize, fields: &[(usize, usize)]) {
    let came = words[first..].to_vec();
    let ends = fields[1..].iter().map(|(_, start)| *start).chain([words.len()]);
    let mut parts: Vec<_> =
        fields.iter().zip(ends).map(|(&(i, start), end)| (i, start - first..end - first)).collect();
    parts.sort_unstable_by_key(|(i, _)| *i);
    words.truncate(first);
    for (_, part) in parts {
        words.extend_from_slice(&came[part]);
    }
}

fn record_from_seq<'de, A: SeqAccess<'de>>(
    out: &mut Out,
    record: &'static Record,
    mut seq: A,
) -> Result<(), A::Error> {
    out.enter()?;
    let start = out.words.len();
    out.words.resize(start + record.bit_words, 0);
    for (i, field) in record.fields.iter().enumerate() {
        let there = out.next(|out| seq.next_element_seed(Make { out, node: field.of }))?.is_some();
        match field.bit {
            Some(bit) if there => out.words[start + bit / 64] |= 1 << (bit % 64),
            Some(_) if !field.by_name_only => {}
            _ if there => {}
            _ => return Err(short(i, &record.what, record.fields.len())),
        }
    }
    out.depth -= 1;
    Ok(())
}

#[cold]
fn short<E: de::Error>(i: usize, what: &str, count: usize) -> E {
    let s = if count == 1 { "" } else { "s" };
    E::invalid_length(i, &rt::format!("{what} with {count} element{s}").as_str())
}

enum Key {
    Field(usize),
    Tag(&'static str),
    Unknown,
}

struct ToField<'o, const FLAT: bool> {
    record: &'static Record,
    guess: usize,
    tag: Option<&'static str>,
    /// If the record has a map for them: the names that it does not know, each with a place for the value.
    others: Option<&'o mut Vec<(Content, Content)>>,
}

impl<const FLAT: bool> ToField<'_, FLAT> {
    /// For a key that is the name of no field. Of a struct that serde treats as a map, any key can be one.
    fn other<E: de::Error>(self, key: Content) -> Result<Key, E> {
        if !FLAT {
            return Err(E::invalid_type(Kept::<E>::new(&key).unexpected(), &self));
        }
        if let (Some(others), Some(_)) = (self.others, self.record.rest) {
            others.push((key, Content::Unit));
        }
        Ok(Key::Unknown)
    }
}

impl<'de, const FLAT: bool> DeserializeSeed<'de> for ToField<'_, FLAT> {
    type Value = Key;

    #[inline]
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Key, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de, const FLAT: bool> Visitor<'de> for ToField<'_, FLAT> {
    type Value = Key;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("field identifier")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Key, E> {
        self.other(Content::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Key, E> {
        self.other(Content::Signed(value))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Key, E> {
        self.other(Content::Float(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Key, E> {
        self.other(Content::Unit)
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<Key, E> {
        if FLAT {
            return self.other(Content::Unsigned(i));
        }
        let count = self.record.fields.len();
        match usize::try_from(i) {
            Ok(i) if i < count => Ok(Key::Field(i)),
            _ if self.record.deny => Err(E::invalid_value(
                Unexpected::Unsigned(i),
                &rt::format!("field index 0 <= i < {count}").as_str(),
            )),
            _ => Ok(Key::Unknown),
        }
    }

    #[inline]
    fn visit_str<E: de::Error>(self, name: &str) -> Result<Key, E> {
        self.visit_bytes(name.as_bytes())
    }

    #[inline]
    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<Key, E> {
        if let Some(i) = self.record.find::<FLAT>(self.guess, name) {
            return Ok(Key::Field(i));
        }
        match self.tag {
            Some(tag) if tag.as_bytes() == name => Ok(Key::Tag(tag)),
            _ if self.record.deny => Err(E::unknown_field(&String::from_utf8_lossy(name), self.record.names)),
            _ if !FLAT => Ok(Key::Unknown),
            _ => self.other(match rt::str::from_utf8(name) {
                Ok(name) => Content::Text(String::from(name)),
                Err(_) => Content::Bytes(name.to_vec()),
            }),
        }
    }
}

// ---- enums

fn make_enum<'de, D: Deserializer<'de>>(d: D, out: &mut Out, e: &'static Enum) -> Result<(), D::Error> {
    match e.tagging {
        Tagging::External => d.deserialize_enum(e.name, e.names, ToEnum { out, e }),
        Tagging::Internal(tag) => d.deserialize_any(ToTagged { out, e, tag }),
        Tagging::Adjacent(names) => d.deserialize_struct(e.name, names, ToAdjacent { out, e, names }),
        Tagging::Untagged => {
            let content = Keep { depth: out.depth }.deserialize(d)?;
            let mark = out.mark();
            for i in 0..e.variants.len() {
                if (ToBody { out, e, i, named: true }).deserialize(Kept::<D::Error>::new(&content)).is_ok() {
                    return Ok(());
                }
                out.back_to(&mark);
            }
            let message = rt::format_args!("data did not match any variant of untagged enum {}", e.name);
            Err(de::Error::custom(message))
        }
    }
}

/// The number of a variant.
#[derive(Clone, Copy)]
struct ToVariant(&'static Enum);

impl<'de> DeserializeSeed<'de> for ToVariant {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de> Visitor<'de> for ToVariant {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("variant identifier")
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<usize, E> {
        let count = self.0.variants.len();
        match usize::try_from(i) {
            Ok(i) if i < count => Ok(i),
            _ => Err(E::invalid_value(
                Unexpected::Unsigned(i),
                &rt::format!("variant index 0 <= i < {count}").as_str(),
            )),
        }
    }

    fn visit_str<E: de::Error>(self, name: &str) -> Result<usize, E> {
        self.visit_bytes(name.as_bytes())
    }

    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<usize, E> {
        match self.0.names.iter().position(|known| known.as_bytes() == name) {
            Some(i) => Ok(i),
            None => Err(E::unknown_variant(&String::from_utf8_lossy(name), self.0.names)),
        }
    }
}

/// The same for an adjacent tag, which is a variant without fields for the format.
struct ToAlone(&'static Enum);

impl<'de> DeserializeSeed<'de> for ToAlone {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_enum(self.0.name, self.0.names, self)
    }
}

impl<'de> Visitor<'de> for ToAlone {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "variant of enum {}", self.0.name)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, access: A) -> Result<usize, A::Error> {
        let (i, access) = access.variant_seed(ToVariant(self.0))?;
        access.unit_variant()?;
        Ok(i)
    }
}

struct ToEnum<'o> {
    out: &'o mut Out,
    e: &'static Enum,
}

impl<'de> Visitor<'de> for ToEnum<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "enum {}", self.e.name)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, access: A) -> Result<(), A::Error> {
        let ToEnum { out, e } = self;
        let (i, access) = access.variant_seed(ToVariant(e))?;
        let record = &e.variants[i];
        out.words.push(i as u64);
        match record.form {
            Form::Unit => return access.unit_variant(),
            Form::Newtype => {
                out.enter()?;
                access.newtype_variant_seed(Make { out, node: record.fields[0].of })?;
                out.depth -= 1;
                Ok(())
            }
            Form::Tuple => access.tuple_variant(record.fields.len(), ToRecord { out, record, named: false }),
            Form::Record if record.flat => {
                access.newtype_variant_seed(ToBody { out, e, i, named: true }.without_number())
            }
            Form::Record => access.struct_variant(record.names, ToRecord { out, record, named: false }),
        }
    }
}

/// The variant `i`, of which only the content is still to come. Writes its number as well.
struct ToBody<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    i: usize,
    /// As in [`ToRecord`].
    named: bool,
}

impl<'o> ToBody<'o> {
    fn without_number(self) -> ToContent<'o> {
        ToContent { out: self.out, record: &self.e.variants[self.i], name: self.e.name, named: self.named }
    }
}

impl<'de> DeserializeSeed<'de> for ToBody<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        self.out.words.push(self.i as u64);
        self.without_number().deserialize(d)
    }
}

struct ToContent<'o> {
    out: &'o mut Out,
    record: &'static Record,
    name: &'static str,
    named: bool,
}

impl<'de> DeserializeSeed<'de> for ToContent<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        let ToContent { out, record, name, named } = self;
        match record.form {
            Form::Unit => <()>::deserialize(d),
            Form::Newtype => {
                out.enter()?;
                Make { out, node: record.fields[0].of }.deserialize(d)?;
                out.depth -= 1;
                Ok(())
            }
            Form::Tuple => d.deserialize_tuple(record.fields.len(), ToRecord { out, record, named: false }),
            Form::Record => make_record(d, out, record, name, named),
        }
    }
}

/// An enum whose tag is one of the fields.
struct ToTagged<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    tag: &'static str,
}

impl ToTagged<'_> {
    /// The struct whose fields stand beside the tag, if it is one. Then nothing has to be kept.
    fn beside(&self, record: &'static Record) -> Option<&'static Record> {
        match (record.form, record.fields.first()) {
            (Form::Newtype, Some(field)) => match &self.out.nodes[field.of] {
                Node::Struct(inner) => Some(inner),
                _ => None,
            },
            _ => Some(record),
        }
    }
}

impl<'de> Visitor<'de> for ToTagged<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "internally tagged enum {}", self.e.name)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let depth = self.out.depth;
        let mut before = Vec::new();
        loop {
            match map.next_key_seed(ToTag { tag: self.tag, depth })? {
                None => return Err(de::Error::missing_field(self.tag)),
                Some(None) => break,
                Some(Some(key)) => before.push((key, map.next_value_seed(Keep { depth })?)),
            }
        }
        let i = map.next_value_seed(ToVariant(self.e))?;
        self.out.words.push(i as u64);
        let record = &self.e.variants[i];
        if record.form == Form::Unit {
            // Whatever else is there says nothing, also if its key is no name.
            while let Some(key) = map.next_key_seed(ToTag { tag: self.tag, depth })? {
                if key.is_none() {
                    return Err(de::Error::duplicate_field(self.tag));
                }
                map.next_value::<IgnoredAny>()?;
            }
            return Ok(());
        }
        if let Some(beside) = self.beside(record) {
            let map = Rejoined { before: &before, value: None, rest: map };
            return record_from_map(self.out, beside, Some(self.tag), map);
        }
        while let Some(key) = map.next_key_seed(ToTag { tag: self.tag, depth })? {
            let Some(key) = key else { return Err(de::Error::duplicate_field(self.tag)) };
            before.push((key, map.next_value_seed(Keep { depth })?));
        }
        self.out.enter()?;
        // The tag was all there is to write of a `()`.
        let nothing = before.is_empty() && rt::matches!(self.out.nodes[record.fields[0].of], Node::Unit);
        let left = if nothing { Content::Unit } else { Content::Map(before) };
        Make { out: &mut *self.out, node: record.fields[0].of }.deserialize(Kept::new(&left))?;
        self.out.depth -= 1;
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Some(i) = seq.next_element_seed(ToVariant(self.e))? else {
            return Err(de::Error::missing_field(self.tag));
        };
        self.out.words.push(i as u64);
        let record = &self.e.variants[i];
        if let Some(beside) = self.beside(record) {
            return record_from_seq(self.out, beside, seq);
        }
        let mut rest = Vec::new();
        while let Some(one) = seq.next_element_seed(Keep { depth: self.out.depth })? {
            rest.push(one);
        }
        self.out.enter()?;
        Make { out: &mut *self.out, node: record.fields[0].of }
            .deserialize(Kept::new(&Content::Seq(rest)))?;
        self.out.depth -= 1;
        Ok(())
    }
}

/// `None` for the tag, or another key.
struct ToTag {
    tag: &'static str,
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for ToTag {
    type Value = Option<Content>;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Option<Content>, D::Error> {
        let key = Keep { depth: self.depth }.deserialize(d)?;
        let is_tag = match &key {
            Content::Text(text) => text == self.tag,
            Content::Bytes(bytes) => bytes == self.tag.as_bytes(),
            _ => false,
        };
        Ok(if is_tag { None } else { Some(key) })
    }
}

/// The map that the tag was in.
struct Rejoined<'c, A> {
    before: &'c [(Content, Content)],
    value: Option<&'c Content>,
    rest: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Rejoined<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        let Some(((key, value), left)) = self.before.split_first() else {
            return self.rest.next_key_seed(seed);
        };
        (self.before, self.value) = (left, Some(value));
        seed.deserialize(Kept::new(key)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        match self.value.take() {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => self.rest.next_value_seed(seed),
        }
    }
}

/// An enum with two fields, the tag and the content.
struct ToAdjacent<'o> {
    out: &'o mut Out,
    e: &'static Enum,
    names: &'static [&'static str; 2],
}

/// 0 for the tag, 1 for the content, 2 for any other key.
struct ToHalf {
    names: &'static [&'static str; 2],
    deny: bool,
}

impl<'de> DeserializeSeed<'de> for ToHalf {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl<'de> Visitor<'de> for ToHalf {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "{:?} or {:?}", self.names[0], self.names[1])
    }

    fn visit_u64<E: de::Error>(self, i: u64) -> Result<usize, E> {
        if i > 1 && self.deny {
            Err(E::invalid_value(Unexpected::Unsigned(i), &self))
        } else {
            Ok(i.min(2) as usize)
        }
    }

    fn visit_str<E: de::Error>(self, name: &str) -> Result<usize, E> {
        match self.names.iter().position(|known| *known == name) {
            Some(i) => Ok(i),
            None if self.deny => Err(E::unknown_field(name, self.names)),
            None => Ok(2),
        }
    }

    fn visit_bytes<E: de::Error>(self, name: &[u8]) -> Result<usize, E> {
        self.visit_str(&String::from_utf8_lossy(name))
    }
}

impl<'de> Visitor<'de> for ToAdjacent<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rt::write!(f, "adjacently tagged enum {}", self.e.name)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let ToAdjacent { out, e, names } = self;
        let (mut variant, mut early, mut done) = (None, None, false);
        while let Some(half) = map.next_key_seed(ToHalf { names, deny: e.deny })? {
            match half {
                0 if variant.is_some() => return Err(de::Error::duplicate_field(names[0])),
                0 => {
                    let i = map.next_value_seed(ToAlone(e))?;
                    variant = Some(i);
                    if let Some(content) = &early {
                        ToBody { out, e, i, named: true }.deserialize(Kept::<A::Error>::new(content))?;
                        done = true;
                    }
                }
                1 if done || early.is_some() => return Err(de::Error::duplicate_field(names[1])),
                1 => match variant {
                    Some(i) => {
                        map.next_value_seed(ToBody { out, e, i, named: true })?;
                        done = true;
                    }
                    None => early = Some(map.next_value_seed(Keep { depth: out.depth })?),
                },
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        let Some(i) = variant else { return Err(de::Error::missing_field(names[0])) };
        if done {
            return Ok(());
        }
        let record = &e.variants[i];
        out.words.push(i as u64);
        match (record.form, record.fields.first()) {
            (Form::Unit, _) => Ok(()),
            (Form::Newtype, Some(field)) => match &out.nodes[field.of] {
                Node::Option(_) => {
                    out.words.push(0);
                    Ok(())
                }
                _ => Err(de::Error::missing_field(names[1])),
            },
            _ => Err(de::Error::missing_field(names[1])),
        }
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Some(i) = seq.next_element_seed(ToAlone(self.e))? else {
            return Err(de::Error::invalid_length(0, &self));
        };
        if self.e.variants[i].form == Form::Unit {
            self.out.words.push(i as u64);
            return Ok(());
        }
        // A format that has no names for tag and content has none for the fields either, so a list will do.
        match seq.next_element_seed(ToBody { out: &mut *self.out, e: self.e, i, named: false })? {
            Some(()) => Ok(()),
            None => Err(de::Error::invalid_length(1, &self)),
        }
    }
}

// ---- input that has to wait until its type is known

/// Any value of a format that says what its values are.
enum Content {
    Unit,
    None,
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Char(char),
    Text(String),
    Bytes(Vec<u8>),
    Some(Box<Content>),
    Newtype(Box<Content>),
    Seq(Vec<Content>),
    Map(Vec<(Content, Content)>),
}

/// Reads any value. `depth` is how deep it is.
#[derive(Clone, Copy)]
struct Keep {
    depth: usize,
}

impl Keep {
    fn deeper<E: de::Error>(self) -> Result<Keep, E> {
        if self.depth >= MAX_DEPTH {
            Err(E::custom("recursion limit exceeded"))
        } else {
            Ok(Keep { depth: self.depth + 1 })
        }
    }
}

impl<'de> DeserializeSeed<'de> for Keep {
    type Value = Content;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Keep {
    type Value = Content;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Content, E> {
        Ok(Content::Bool(v))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Content, E> {
        Ok(Content::Unsigned(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Content, E> {
        Ok(Content::Signed(v))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Content, E> {
        Ok(Content::Float(v))
    }

    fn visit_char<E>(self, v: char) -> Result<Content, E> {
        Ok(Content::Char(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<Content, E> {
        Ok(Content::Text(String::from(v)))
    }

    fn visit_string<E>(self, v: String) -> Result<Content, E> {
        Ok(Content::Text(v))
    }

    fn visit_bytes<E>(self, v: &[u8]) -> Result<Content, E> {
        Ok(Content::Bytes(v.to_vec()))
    }

    fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Content, E> {
        Ok(Content::Bytes(v))
    }

    fn visit_unit<E>(self) -> Result<Content, E> {
        Ok(Content::Unit)
    }

    fn visit_none<E>(self) -> Result<Content, E> {
        Ok(Content::None)
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        self.deeper()?.deserialize(d).map(|v| Content::Some(Box::new(v)))
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, d: D) -> Result<Content, D::Error> {
        self.deeper()?.deserialize(d).map(|v| Content::Newtype(Box::new(v)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Content, A::Error> {
        let within = self.deeper()?;
        let mut all = Vec::new();
        while let Some(one) = seq.next_element_seed(within)? {
            all.push(one);
        }
        Ok(Content::Seq(all))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Content, A::Error> {
        let within = self.deeper()?;
        let mut all = Vec::new();
        while let Some(key) = map.next_key_seed(within)? {
            all.push((key, map.next_value_seed(within)?));
        }
        Ok(Content::Map(all))
    }
}

/// Reads from a [`Content`], as serde's own derive does in these places.
struct Kept<'c, E> {
    content: &'c Content,
    error: PhantomData<E>,
}

impl<'c, E: de::Error> Kept<'c, E> {
    fn new(content: &'c Content) -> Self {
        Kept { content, error: PhantomData }
    }

    fn unexpected(&self) -> Unexpected<'c> {
        match self.content {
            Content::Unit => Unexpected::Unit,
            Content::None | Content::Some(_) => Unexpected::Option,
            Content::Bool(v) => Unexpected::Bool(*v),
            Content::Unsigned(v) => Unexpected::Unsigned(*v),
            Content::Signed(v) => Unexpected::Signed(*v),
            Content::Float(v) => Unexpected::Float(*v),
            Content::Char(v) => Unexpected::Char(*v),
            Content::Text(v) => Unexpected::Str(v),
            Content::Bytes(v) => Unexpected::Bytes(v),
            Content::Newtype(_) => Unexpected::NewtypeStruct,
            Content::Seq(_) => Unexpected::Seq,
            Content::Map(_) => Unexpected::Map,
        }
    }
}

/// Fails if a visitor has left something.
fn all_read<T, E: de::Error>(value: T, left: usize, total: usize, what: &str) -> Result<T, E> {
    if left == 0 {
        Ok(value)
    } else {
        Err(E::invalid_length(total, &rt::format!("fewer elements in {what}").as_str()))
    }
}

impl<'de, E: de::Error> Deserializer<'de> for Kept<'_, E> {
    type Error = E;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Unit => v.visit_unit(),
            Content::None => v.visit_none(),
            Content::Bool(b) => v.visit_bool(*b),
            Content::Unsigned(n) => v.visit_u64(*n),
            Content::Signed(n) => v.visit_i64(*n),
            Content::Float(n) => v.visit_f64(*n),
            Content::Char(c) => v.visit_char(*c),
            Content::Text(text) => v.visit_str(text),
            Content::Bytes(bytes) => v.visit_bytes(bytes),
            Content::Some(some) => v.visit_some(Kept::new(some)),
            Content::Newtype(inner) => v.visit_newtype_struct(Kept::new(inner)),
            Content::Seq(all) => {
                let mut seq = KeptSeq { left: all, error: PhantomData };
                let value = v.visit_seq(&mut seq)?;
                all_read(value, seq.left.len(), all.len(), "sequence")
            }
            Content::Map(all) => {
                let mut map = KeptMap { left: all, value: None, error: PhantomData };
                let value = v.visit_map(&mut map)?;
                all_read(value, map.left.len(), all.len(), "map")
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::None => v.visit_none(),
            Content::Some(some) => v.visit_some(Kept::new(some)),
            Content::Unit => v.visit_unit(),
            _ => v.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Newtype(inner) => v.visit_newtype_struct(Kept::new(inner)),
            _ => v.visit_newtype_struct(self),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.content {
            Content::Unit | Content::None => v.visit_unit(),
            _ => Err(E::invalid_type(self.unexpected(), &v)),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, E> {
        match self.content {
            Content::Text(_) => {
                v.visit_enum(KeptEnum { variant: self.content, value: None, error: PhantomData })
            }
            Content::Map(all) => match all.as_slice() {
                [(variant, value)] => {
                    v.visit_enum(KeptEnum { variant, value: Some(value), error: PhantomData })
                }
                _ => Err(E::invalid_value(Unexpected::Map, &"map with a single key")),
            },
            _ => Err(E::invalid_type(self.unexpected(), &"string or map")),
        }
    }

    super::serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

struct KeptSeq<'c, E> {
    left: &'c [Content],
    error: PhantomData<E>,
}

impl<'de, E: de::Error> SeqAccess<'de> for KeptSeq<'_, E> {
    type Error = E;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, E> {
        let Some((one, left)) = self.left.split_first() else { return Ok(None) };
        self.left = left;
        seed.deserialize(Kept::new(one)).map(Some)
    }
}

struct KeptMap<'c, E> {
    left: &'c [(Content, Content)],
    value: Option<&'c Content>,
    error: PhantomData<E>,
}

impl<'de, E: de::Error> MapAccess<'de> for KeptMap<'_, E> {
    type Error = E;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, E> {
        let Some(((key, value), left)) = self.left.split_first() else { return Ok(None) };
        (self.left, self.value) = (left, Some(value));
        seed.deserialize(Kept::new(key)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, E> {
        match self.value.take() {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => Err(E::custom("a value is read before its key")),
        }
    }
}

struct KeptEnum<'c, E> {
    variant: &'c Content,
    value: Option<&'c Content>,
    error: PhantomData<E>,
}

impl<'de, E: de::Error> EnumAccess<'de> for KeptEnum<'_, E> {
    type Error = E;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self), E> {
        Ok((seed.deserialize(Kept::new(self.variant))?, self))
    }
}

impl<'de, E: de::Error> VariantAccess<'de> for KeptEnum<'_, E> {
    type Error = E;

    fn unit_variant(self) -> Result<(), E> {
        self.value.map_or(Ok(()), |value| <()>::deserialize(Kept::new(value)))
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, E> {
        match self.value {
            Some(value) => seed.deserialize(Kept::new(value)),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"newtype variant")),
        }
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value, E> {
        match self.value {
            Some(value @ Content::Seq(_)) => Kept::new(value).deserialize_any(v),
            Some(value) => Err(E::invalid_type(Kept::<E>::new(value).unexpected(), &"tuple variant")),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"tuple variant")),
        }
    }

    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], v: V) -> Result<V::Value, E> {
        match self.value {
            Some(value @ (Content::Seq(_) | Content::Map(_))) => Kept::new(value).deserialize_any(v),
            Some(value) => Err(E::invalid_type(Kept::<E>::new(value).unexpected(), &"struct variant")),
            None => Err(E::invalid_type(Unexpected::UnitVariant, &"struct variant")),
        }
    }
}
