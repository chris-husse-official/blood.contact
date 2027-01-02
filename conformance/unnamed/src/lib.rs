//! What else can hold values of Blood's: queues, sets, maps, a box, a result, and a list next to one. This crate has no name of its
//! own for one of these, which would be an object.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher};

#[cfg_attr(blood, blood::visible)]
pub fn turned_round<T>(mut queue: VecDeque<T>, by: usize) -> VecDeque<T> {
    if !queue.is_empty() {
        let by = by % queue.len();
        queue.rotate_left(by);
    }
    queue
}

/// Each once: in the order of Blood's `Ord`.
#[cfg_attr(blood, blood::visible)]
pub fn sorted_set<T: Ord>(all: BTreeSet<T>, more: Vec<T>) -> (BTreeSet<T>, usize) {
    let count = all.len();
    (all.into_iter().chain(more).collect(), count)
}

/// How many are in both, and what is only in the first.
#[cfg_attr(blood, blood::visible)]
pub fn set_without<T: Hash + Eq>(all: HashSet<T>, other: Option<HashSet<T>>) -> (usize, HashSet<T>) {
    let other = other.unwrap_or_default();
    let count = all.intersection(&other).count();
    (count, all.into_iter().filter(|x| !other.contains(x)).collect())
}

/// Rust asks nothing of the keys here: the wrapper needs it to make the map.
#[cfg_attr(blood, blood::visible)]
pub fn map_size<K, V>(all: HashMap<K, V>, sorted: BTreeMap<K, V>) -> (usize, usize) {
    (all.len(), sorted.len())
}

#[cfg_attr(blood, blood::visible)]
pub fn by_value<K: Ord, V: Hash + Eq>(all: HashMap<V, K>) -> BTreeMap<K, Vec<V>> {
    let mut by: BTreeMap<K, Vec<V>> = BTreeMap::new();
    for (v, k) in all {
        by.entry(k).or_default().push(v);
    }
    by
}

/// A key that Rust knows, and a map in a list in a map.
#[cfg_attr(blood, blood::visible)]
pub fn by_length<V>(all: BTreeMap<String, V>) -> BTreeMap<usize, Vec<HashMap<String, V>>> {
    let mut by: BTreeMap<usize, Vec<HashMap<String, V>>> = BTreeMap::new();
    for (k, v) in all {
        by.entry(k.len()).or_default().push(HashMap::from([(k, v)]));
    }
    by
}

/// Through a closure both ways, and in an error.
#[cfg_attr(blood, blood::visible)]
pub fn map_through<K: Ord, V>(
    all: BTreeMap<K, V>,
    f: impl Fn(BTreeMap<K, V>) -> BTreeMap<K, V>,
) -> Result<VecDeque<V>, BTreeMap<K, V>> {
    let all = f(all);
    if all.len() > 1 { Err(all) } else { Ok(all.into_values().collect()) }
}

#[cfg_attr(blood, blood::visible)]
pub fn boxed<T>(one: Box<T>, two: Option<Box<T>>, more: Box<[T]>) -> (Box<T>, Box<[T]>) {
    (one, two.map(|x| *x).into_iter().chain(more).collect())
}

/// The first that is right, and all that is wrong.
#[cfg_attr(blood, blood::visible)]
pub fn outcomes<T, E>(one: Result<T, String>, more: Vec<Result<T, E>>, f: impl FnOnce(Result<T, u8>) -> Result<u8, T>) -> (Vec<Result<T, String>>, Vec<E>) {
    let mut wrong = Vec::new();
    let mut right = Vec::new();
    for x in more {
        match x {
            Ok(x) => right.push(x),
            Err(e) => wrong.push(e),
        }
    }
    let last = match right.pop() {
        Some(x) => f(Ok(x)),
        None => f(Err(3)),
    };
    let last = last.map_or_else(Ok, |n| Err(n.to_string()));
    ([one].into_iter().chain(right.into_iter().map(Ok)).chain([last]).collect(), wrong)
}

/// Borrows the values for the call: as a `Vec`, which Blood has none of.
#[cfg_attr(blood, blood::visible)]
pub fn largest<'a, T: Ord>(all: &'a Vec<T>, spare: &'a T) -> &'a T {
    all.iter().max().unwrap_or(spare)
}

#[cfg_attr(blood, blood::visible)]
pub fn counts_lent<T: PartialEq>(all: &Vec<T>, x: &T) -> usize {
    all.iter().filter(|y| *y == x).count()
}

/// Some values stay Blood's, and some end here.
#[cfg_attr(blood, blood::visible)]
pub fn takes_next_to<T>(all: &Vec<T>, mine: VecDeque<T>) -> (usize, usize) {
    (all.len(), mine.len())
}

/// Lists of its own next to values of Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn tagged<T>(rows: Vec<(T, Vec<String>)>, one: (Vec<(u8, String)>, T)) -> Vec<(T, Vec<String>)> {
    let (names, x) = one;
    let names = names.into_iter().map(|(n, name)| format!("{n} {name}")).collect();
    rows.into_iter().chain([(x, names)]).rev().collect()
}

/// What a closure is lent, and what a tuple lends.
pub struct Shelf<T> {
    all: Vec<T>,
}

#[cfg_attr(blood, blood::expose)]
pub type ShelfOf<T> = Shelf<T>;

impl<T> Shelf<T> {
    pub fn of(all: Vec<T>) -> Shelf<T> {
        Shelf { all }
    }

    pub fn shown(&self, f: impl Fn(&Vec<T>) -> usize) -> (&Vec<T>, usize) {
        (&self.all, f(&self.all))
    }
}

/// A number that is never NaN, as crates have them for keys.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq)]
pub struct Finite {
    pub number: f64,
}

impl Eq for Finite {}

impl PartialOrd for Finite {
    fn partial_cmp(&self, other: &Finite) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Finite {
    fn cmp(&self, other: &Finite) -> Ordering {
        self.number.total_cmp(&other.number)
    }
}

impl Hash for Finite {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.number.to_bits().hash(state);
    }
}

/// Arrays that are fields of a key, and a set.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    pub at: [u8; 2],
    pub names: [String; 2],
    pub weight: Finite,
    pub tags: BTreeSet<[u8; 2]>,
}

/// How often each is there.
#[cfg_attr(blood, blood::visible)]
pub fn votes(mut all: HashMap<[u8; 2], u32>, more: Vec<[u8; 2]>) -> BTreeMap<[u8; 2], u32> {
    for one in more {
        *all.entry(one).or_default() += 1;
    }
    all.into_iter().collect()
}

/// An array inside of a key, and one that is a value.
#[cfg_attr(blood, blood::visible)]
pub fn moved_keys(
    all: BTreeMap<(Option<[i16; 3]>, String), [u8; 2]>,
    f: impl Fn(&BTreeSet<[[bool; 2]; 2]>, HashSet<[String; 2]>) -> HashSet<[String; 2]>,
) -> (BTreeMap<[u8; 2], (Option<[i16; 3]>, String)>, HashSet<[String; 2]>) {
    let names = all.keys().map(|(_, name)| [name.clone(), name.to_uppercase()]).collect();
    let names = f(&BTreeSet::from([[[true, false], [false, true]], [[false; 2]; 2]]), names);
    (all.into_iter().map(|(k, v)| (v, k)).collect(), names)
}

#[cfg_attr(blood, blood::visible)]
pub fn heaviest(cells: HashMap<Cell, Finite>) -> BTreeMap<Finite, Cell> {
    cells.into_iter().map(|(cell, more)| (Finite { number: cell.weight.number + more.number }, cell)).collect()
}

/// Sets and maps as keys: how many there are of each, and each map the other way round.
#[cfg_attr(blood, blood::visible)]
pub fn by_set(
    sets: Vec<BTreeSet<u16>>,
    maps: HashSet<BTreeMap<u8, String>>,
) -> (HashMap<BTreeSet<u16>, usize>, BTreeMap<BTreeMap<String, u8>, usize>) {
    let mut all = HashMap::new();
    for set in sets {
        *all.entry(set).or_default() += 1;
    }
    let turned = |map: BTreeMap<u8, String>| map.into_iter().map(|(k, v)| (v, k)).collect::<BTreeMap<_, _>>();
    (all, maps.into_iter().map(|map| (map.len(), turned(map))).map(|(len, map)| (map, len)).collect())
}

#[cfg_attr(blood, blood::visible)]
pub fn against(all: Vec<i32>, one: i32) -> BTreeMap<Ordering, Vec<i32>> {
    let mut by: BTreeMap<Ordering, Vec<i32>> = BTreeMap::new();
    for x in all {
        by.entry(x.cmp(&one)).or_default().push(x);
    }
    by
}

/// A hasher that Rust cannot make by itself, as one with a seed.
pub struct Seeded {
    seed: u64,
}

impl BuildHasher for Seeded {
    type Hasher = DefaultHasher;

    fn build_hasher(&self) -> DefaultHasher {
        let mut hasher = DefaultHasher::new();
        self.seed.hash(&mut hasher);
        hasher
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Counted {
    pub words: HashMap<String, u32, Seeded>,
    pub first: [u8; 2],
}

/// Blood only gets these: nothing that it gives can have one.
#[cfg_attr(blood, blood::visible)]
pub fn counted(
    words: Vec<String>,
    seed: u64,
    f: impl Fn(&HashSet<char, Seeded>) -> usize,
) -> Option<(Counted, HashSet<[u8; 2], Seeded>, usize)> {
    let first = words.first()?.as_bytes().first_chunk().copied()?;
    let mut all = HashMap::with_hasher(Seeded { seed });
    let mut starts = HashSet::with_hasher(Seeded { seed });
    let mut letters = HashSet::with_hasher(Seeded { seed });
    for word in words {
        starts.extend(word.as_bytes().first_chunk());
        letters.extend(word.chars());
        *all.entry(word).or_default() += 1;
    }
    Some((Counted { words: all, first }, starts, f(&letters)))
}

/// The same of values of Blood's.
#[cfg_attr(blood, blood::visible)]
pub fn each_once<T: Hash + Eq>(all: Vec<T>, seed: u64) -> HashMap<T, usize, Seeded> {
    let mut counts = HashMap::with_hasher(Seeded { seed });
    for one in all {
        *counts.entry(one).or_default() += 1;
    }
    counts
}

/// Borrowed texts as keys, values and elements.
#[cfg_attr(blood, blood::visible)]
pub fn lengths<'a>(
    all: HashMap<&'a str, &'a [u8]>,
    skip: &HashSet<&str>,
    more: &HashMap<&'a str, Option<&str>>,
    empty: BTreeSet<&str>,
) -> BTreeMap<String, usize> {
    let all = all.into_iter().map(|(name, bytes)| (name, bytes.len()));
    let more = more.iter().map(|(name, text)| (*name, text.map_or(0, str::len)));
    let all = all.chain(more).filter(|(name, _)| !skip.contains(name)).map(|(name, len)| (name.to_string(), len));
    all.chain(empty.into_iter().map(|name| (name.to_string(), 0))).collect()
}
