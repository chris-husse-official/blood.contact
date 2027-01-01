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

