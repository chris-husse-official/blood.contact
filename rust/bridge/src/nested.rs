//! Data of any size by value, in both directions: every type that a stream can hold, and what it may not do.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// The two languages lay this out in the same way, so a list of it crosses as one block.
#[cfg_attr(blood, blood::visible)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NestedPoint {
    pub x: f64,
    pub y: f64,
    pub tag: u8,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    Id(u32),
    Name { text: String, part: Option<char> },
    Nothing,
}

/// The same with a `bool` and padding.
#[cfg_attr(blood, blood::visible)]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marked {
    pub id: u32,
    pub on: bool,
    pub at: NestedPoint,
}

/// Holds itself in every way there is.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Leaf,
    Text(String),
    Boxed(Box<Tree>),
    Pair { left: Box<Tree>, right: Option<Box<Tree>> },
    Many(Vec<Tree>),
    Named(BTreeMap<String, Tree>),
}

/// One field for each kind of part.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug, PartialEq)]
pub struct Everything {
    pub small: (i8, i16, i32, i64),
    pub large: (u8, u16, u32, u64),
    pub sizes: (usize, isize),
    pub floats: (f32, f64),
    pub yes: bool,
    pub letter: char,
    pub text: String,
    pub cow: Cow<'static, str>,
    pub unit: (),
    pub maybe: Option<Option<String>>,
    pub outcome: Result<Vec<u8>, String>,
    pub bytes: Vec<u8>,
    pub bools: Vec<bool>,
    pub counts: Vec<usize>,
    pub letters: Vec<char>,
    pub points: Vec<NestedPoint>,
    pub queue: VecDeque<String>,
    pub lists: Vec<Vec<String>>,
    pub three: [String; 3],
    pub hash: [u8; 40],
    // site: by-name
    pub by_name: HashMap<String, Vec<i32>>, // site-part: type "HashMap<String, Vec<i32>>"
    // site: end
    pub by_key: BTreeMap<Key, NestedPoint>,
    pub names: HashSet<String>,
    pub keys: BTreeSet<(u8, Key)>,
    pub tree: Tree,
}

#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub enum Broken {
    Items { bad: Vec<String> },
    Nothing,
}

fn everything(n: usize) -> Everything {
    let text = |i: usize| ["", "a", "héllo", "你好 🦀", "\0"][i % 5].repeat(i);
    let point = |i: usize| NestedPoint { x: i as f64, y: -0.5, tag: i as u8 };
    let key = |i: usize| match i % 3 {
        0 => Key::Id(i as u32),
        1 => Key::Name { text: text(i), part: Some('é') },
        _ => Key::Nothing,
    };
    Everything {
        small: (-1, i16::MIN, i32::MIN, i64::MIN),
        large: (u8::MAX, u16::MAX, u32::MAX, u64::MAX),
        sizes: (usize::MAX, isize::MIN),
        floats: (f32::MIN_POSITIVE, f64::MAX),
        yes: true,
        letter: '🦀',
        text: text(n),
        cow: "cow".into(),
        unit: (),
        maybe: [None, Some(None), Some(Some(text(n)))][n % 3].clone(),
        outcome: if n % 2 == 0 { Ok(vec![1, 2, 3]) } else { Err(text(n)) },
        bytes: (0..n).map(|i| i as u8).collect(),
        bools: (0..n).map(|i| i % 3 == 0).collect(),
        counts: (0..n).collect(),
        letters: "aé你🦀".chars().cycle().take(n).collect(),
        points: (0..n).map(point).collect(),
        queue: (0..n).map(text).collect(),
        lists: (0..n).map(|i| (0..i).map(text).collect()).collect(),
        three: [text(1), text(2), text(3)],
        hash: std::array::from_fn(|i| i as u8),
        by_name: (0..n).map(|i| (format!("{i}"), vec![i as i32; i])).collect(),
        by_key: (0..n).map(|i| (key(i), point(i))).collect(),
        names: (0..n).map(|i| format!("{i}")).collect(),
        keys: (0..n).map(|i| (i as u8, key(i))).collect(),
        tree: Tree::Named((0..n).map(|i| (text(i), Tree::Many(vec![Tree::Text(text(i)), Tree::Leaf]))).collect()),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn make(n: usize) -> Everything {
    everything(n)
}

/// Whether Blood gives back what it got.
#[cfg_attr(blood, blood::visible)]
pub fn is_made(all: &Everything, n: usize) -> bool {
    *all == everything(n)
}

#[cfg_attr(blood, blood::visible)]
pub fn same(all: Everything) -> Everything {
    all
}

/// Several streamed arguments, with others in between.
#[cfg_attr(blood, blood::visible)]
pub fn mixed(first: Vec<String>, n: u8, tree: &Tree, name: &str, rest: &[String], last: Option<String>) -> String {
    let list: Vec<&str> = first.iter().chain(rest).chain(&last).map(String::as_str).collect();
    format!("{} {n} {tree:?} {name}", list.join("+"))
}

/// The second parameter has the name that the import gives to what the box holds.
#[cfg_attr(blood, blood::visible)]
pub fn beside_a_box(a: Box<u64>, boxed: u64, some: Option<Box<(Box<u64>, u64)>>) -> String {
    format!("{a} {boxed} {some:?}")
}

/// Texts and lists that Rust keeps.
#[cfg_attr(blood, blood::visible)]
pub fn joined(text: String, bytes: Vec<u8>, sizes: Vec<usize>, points: Vec<NestedPoint>) -> String {
    format!("{text} {bytes:?} {sizes:?} {}", points.iter().map(|p| p.x + p.tag as f64).sum::<f64>())
}

/// Lists in a value that Blood sends, each one block.
#[cfg_attr(blood, blood::visible)]
pub fn sum(bytes: Option<Vec<u8>>) -> u64 {
    bytes.unwrap_or_default().iter().map(|b| u64::from(*b)).sum()
}

#[cfg_attr(blood, blood::visible)]
pub fn marked(lists: &[Vec<Marked>]) -> u64 {
    lists.iter().flatten().filter(|m| m.on).map(|m| u64::from(m.id) + m.at.x as u64 + u64::from(m.at.tag)).sum()
}

// ---- plain values without a name

/// A plain struct may have such fields.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub at: (u32, u32),
    pub mark: char,
    pub rgb: [u8; 3],
}

/// Crosses in registers.
#[cfg_attr(blood, blood::visible)]
pub fn next_letter(letter: char) -> char {
    char::from_u32(letter as u32 + 1).unwrap_or('\0')
}

#[cfg_attr(blood, blood::visible)]
pub fn swapped(pair: (i8, char), three: &[f32; 3]) -> ([f32; 3], (char, i8)) {
    ([three[2], three[1], three[0]], (pair.1, pair.0))
}

/// Too much for registers.
#[cfg_attr(blood, blood::visible)]
pub fn moved(cell: &Cell, by: (u32, u32), turn: Option<[usize; 3]>) -> Cell {
    let rgb = turn.map_or(cell.rgb, |t| t.map(|i| cell.rgb[i]));
    Cell { at: (cell.at.0 + by.0, cell.at.1 + by.1), rgb, ..*cell }
}

/// Only Rust gives away texts and lists in a tuple.
#[cfg_attr(blood, blood::visible)]
pub fn halves(text: &str) -> Option<(String, [Vec<u8>; 2])> {
    let (first, second) = text.split_at_checked(text.len() / 2)?;
    Some((text.to_uppercase(), [first.into(), second.into()]))
}

/// Tuples that Blood lays out in its own way, so they are written one by one.
#[cfg_attr(blood, blood::visible)]
pub fn total(pairs: &[(u8, u64)], letters: &[char]) -> (u64, String) {
    (pairs.iter().map(|(n, of)| u64::from(*n) * of).sum(), letters.iter().collect())
}

/// Copies only if there is a tab. Blood has a text of its own in both cases.
#[cfg_attr(blood, blood::visible)]
pub fn no_tabs(text: &str) -> Cow<'_, str> {
    if text.contains('\t') { text.replace('\t', " ").into() } else { text.into() }
}

/// Parts of either text, with a number: each stays tied to its own.
#[cfg_attr(blood, blood::visible)]
pub fn heads<'a, 'b>(first: &'a str, second: &'b str) -> (&'a str, (Option<&'b str>, usize)) {
    let head = |text: &str| text.find(' ').unwrap_or(text.len());
    (&first[..head(first)], ((!second.is_empty()).then(|| &second[..head(second)]), first.len() + second.len()))
}

#[cfg_attr(blood, blood::visible)]
pub fn points(n: usize) -> Vec<NestedPoint> {
    (0..n).map(|i| NestedPoint { x: i as f64, y: 0.0, tag: 7 }).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn nested_words(text: &str) -> Vec<String> {
    text.split(' ').map(String::from).collect()
}

#[cfg_attr(blood, blood::visible)]
pub fn some_words(text: &str) -> Option<Vec<String>> {
    (!text.is_empty()).then(|| nested_words(text))
}

/// An error of any size, too.
#[cfg_attr(blood, blood::visible)]
pub fn check(items: Vec<String>) -> Result<BTreeMap<String, usize>, Broken> {
    let bad: Vec<String> = items.iter().filter(|item| item.contains('!')).cloned().collect();
    match (items.is_empty(), bad.is_empty()) {
        (true, _) => Err(Broken::Nothing),
        (_, false) => Err(Broken::Items { bad }),
        _ => Ok(items.into_iter().map(|item| (item.clone(), item.len())).collect()),
    }
}

/// `Boxed` in `Boxed`, `depth` times.
#[cfg_attr(blood, blood::visible)]
pub fn deep(depth: usize) -> Tree {
    (0..depth).fold(Tree::Leaf, |tree, _| Tree::Boxed(Box::new(tree)))
}

#[cfg_attr(blood, blood::visible)]
pub fn depth(tree: &Tree) -> usize {
    let (mut tree, mut depth) = (tree, 0);
    while let Tree::Boxed(inner) = tree {
        (tree, depth) = (inner, depth + 1);
    }
    depth
}

/// Each level takes a lot of stack.
#[cfg_attr(blood, blood::visible)]
pub struct Big {
    pub pad: [u64; 1024],
    pub next: Option<Box<Big>>,
}

/// `levels` of them, one in the other.
#[cfg_attr(blood, blood::visible)]
pub fn big(levels: usize) -> Big {
    let big = |next| Big { pad: [levels as u64; 1024], next };
    (1..levels).fold(big(None), |inner, _| big(Some(Box::new(inner))))
}

#[cfg_attr(blood, blood::visible)]
pub fn levels(big: &Big) -> usize {
    std::iter::successors(Some(big), |big| big.next.as_deref()).count()
}

/// Methods of data get a copy of it.
impl Tree {
    pub fn texts(&self) -> Vec<String> {
        match self {
            Tree::Leaf => Vec::new(),
            Tree::Text(text) => vec![text.clone()],
            Tree::Boxed(tree) => tree.texts(),
            Tree::Pair { left, right } => {
                left.texts().into_iter().chain(right.iter().flat_map(|r| r.texts())).collect()
            }
            Tree::Many(all) => all.iter().flat_map(Tree::texts).collect(),
            Tree::Named(all) => all.values().flat_map(Tree::texts).collect(),
        }
    }
}

/// One that holds itself, next to a borrow.
#[cfg_attr(blood, blood::visible)]
pub fn deep_beside(text: &str, levels: usize) -> (&str, Tree) {
    (text, deep(levels))
}
