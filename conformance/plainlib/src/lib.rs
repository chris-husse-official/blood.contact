//! Someone else's crate: it has never heard of Blood.

/// An object: private fields, and an owned text.
pub struct Counter {
    name: String,
    count: u64,
}

impl Counter {
    pub fn new(name: &str) -> Counter {
        Counter { name: name.to_string(), count: 0 }
    }
    /// Without a wrapper this has no symbol to call.
    #[inline]
    pub fn bump(&mut self) -> u64 {
        self.count += 1;
        self.count
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn add_all<I: IntoIterator<Item = u64>>(&mut self, items: I) {
        self.count += items.into_iter().sum::<u64>();
    }
    pub fn read(&mut self, mut from: impl std::io::Read) -> std::io::Result<usize> {
        let mut text = String::new();
        self.count += from.read_to_string(&mut text)? as u64;
        Ok(text.len())
    }
    pub fn words(&self) -> Vec<String> {
        self.name.split(' ').map(String::from).collect()
    }
}

/// `Copy` with private fields.
#[derive(Clone, Copy)]
pub struct Stamp {
    seconds: u64,
    ticks: u32,
}

impl Stamp {
    pub fn new(seconds: u64, ticks: u32) -> Stamp {
        Stamp { seconds, ticks }
    }
    pub fn seconds(&self) -> u64 {
        self.seconds
    }
    pub fn ticks(self) -> u32 {
        self.ticks
    }
    pub fn advance(&mut self, seconds: u64) {
        self.seconds += seconds;
    }
    pub fn reset(&mut self) {
        self.seconds = 0;
    }
}

/// Nothing but public plain fields.
pub struct Span {
    pub from: u64,
    pub to: u64,
}

impl Span {
    pub fn len(&self) -> u64 {
        self.to - self.from
    }
}

std::thread_local! {
    static AT_END: std::cell::RefCell<Option<Box<dyn Fn()>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` on this thread whenever a [`Ticket`] ends there.
pub fn at_end(f: impl Fn() + 'static) {
    AT_END.with(|at_end| *at_end.borrow_mut() = Some(Box::new(f)));
}

/// A number that says when it ends.
pub struct Ticket {
    id: u64,
}

impl Ticket {
    pub fn new(id: u64) -> Ticket {
        Ticket { id }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        AT_END.with(|at_end| {
            if let Some(f) = &*at_end.borrow() {
                f()
            }
        });
    }
}

/// Numbered nodes and the edges between them.
pub struct Net<N, E> {
    nodes: Vec<N>,
    edges: Vec<(usize, usize, E)>,
}

impl<N, E> Net<N, E> {
    pub fn new() -> Net<N, E> {
        Net { nodes: Vec::new(), edges: Vec::new() }
    }

    pub fn add(&mut self, node: N) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    pub fn join(&mut self, a: usize, b: usize, edge: E) {
        self.edges.push((a, b, edge));
    }
}

impl<N, E> Default for Net<N, E> {
    fn default() -> Self {
        Net::new()
    }
}

/// What the functions below ask of a net, as the traits of a graph library do.
pub trait Nodes {
    type Id: Copy + PartialEq;
    fn ids(&self) -> Vec<Self::Id>;
}

pub trait Edges: Nodes {
    type Edge;
    fn from(self, a: Self::Id) -> Vec<(Self::Id, Self::Edge)>;
}

impl<N, E> Nodes for Net<N, E> {
    type Id = usize;
    fn ids(&self) -> Vec<usize> {
        (0..self.nodes.len()).collect()
    }
}

impl<G: Nodes> Nodes for &G {
    type Id = G::Id;
    fn ids(&self) -> Vec<G::Id> {
        (**self).ids()
    }
}

impl<'a, N, E> Edges for &'a Net<N, E> {
    type Edge = &'a E;
    fn from(self, a: usize) -> Vec<(usize, &'a E)> {
        self.edges.iter().filter(|edge| edge.0 == a).map(|edge| (edge.1, &edge.2)).collect()
    }
}

pub fn count<G: Nodes>(net: G) -> usize {
    net.ids().len()
}

/// The cost of a way that always takes the cheapest edge, if it gets to the goal.
pub fn way<G, F>(net: G, start: G::Id, goal: G::Id, mut cost: F) -> Option<(u32, Vec<G::Id>)>
where
    G: Edges + Copy,
    F: FnMut(G::Edge) -> u32,
{
    let (mut at, mut sum, mut seen) = (start, 0, vec![start]);
    while at != goal {
        let all = net.from(at).into_iter().map(|(to, edge)| (to, cost(edge)));
        let (to, next) = all.filter(|(to, _)| !seen.contains(to)).min_by_key(|(_, cost)| *cost)?;
        (at, sum) = (to, sum + next);
        seen.push(at);
    }
    Some((sum, seen))
}

/// Nothing but data, and it reaches itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Group { at: Option<u32>, parts: Vec<Part> },
}

/// How many texts are in it.
pub fn texts(part: &Part) -> usize {
    match part {
        Part::Text(_) => 1,
        Part::Group { parts, .. } => parts.iter().map(texts).sum(),
    }
}

pub fn wrapped(part: Part, at: u32) -> Part {
    Part::Group { at: Some(at), parts: vec![part] }
}

pub trait Base {
    fn base(&self) -> u8;
}

pub trait Above: Base {
    fn above(&self) -> u8;
}

/// For every type that is `Clone`.
pub trait Everywhere {
    fn everywhere(&self) -> u8;
}

impl<T: Clone> Everywhere for T {
    fn everywhere(&self) -> u8 {
        3
    }
}

/// An associated type with a lifetime.
pub trait Lend {
    type Item<'a>
    where
        Self: 'a;
    fn lend<'a>(&'a mut self) -> Self::Item<'a>;
}

/// An even number, which leads to its bytes.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub struct Even {
    number: f64,
    bytes: Vec<u8>,
}

impl Base for Even {
    fn base(&self) -> u8 {
        1
    }
}

impl Above for Even {
    fn above(&self) -> u8 {
        2
    }
}

impl Lend for Even {
    type Item<'a> = &'a [u8];
    fn lend<'a>(&'a mut self) -> &'a [u8] {
        self.bytes.push(0);
        &self.bytes
    }
}

impl TryFrom<u32> for Even {
    type Error = String;
    fn try_from(number: u32) -> Result<Even, String> {
        if number % 2 == 1 {
            return Err(format!("{number} is odd"));
        }
        Ok(Even { number: number.into(), bytes: number.to_le_bytes().to_vec() })
    }
}

impl std::ops::Deref for Even {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}
