//! Parameters that could be several types, for which the mark picks one.

/// Something that is put around a server.
pub trait Layer {
    fn name(&self) -> String;
}

#[cfg_attr(blood, blood::visible)]
pub struct Retry(u32);

impl Retry {
    pub fn new(times: u32) -> Self {
        Retry(times)
    }
}

impl Layer for Retry {
    fn name(&self) -> String {
        format!("retry {}", self.0)
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Timeout {
    pub millis: u64,
}

impl Layer for Timeout {
    fn name(&self) -> String {
        format!("timeout {}", self.millis)
    }
}

/// What lends the state of a server, as `AsContextMut` of wasmtime.
pub trait AsState {
    type Data;
    fn state(&mut self) -> &mut Self::Data;
}

pub struct Holder<T>(T);

#[cfg_attr(blood, blood::expose)]
pub type Held<T> = Holder<T>;

impl<T> Holder<T> {
    pub fn new(value: T) -> Self {
        Holder(value)
    }
}

impl<T> AsState for Holder<T> {
    type Data = T;
    fn state(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<S: AsState> AsState for &mut S {
    type Data = S::Data;
    fn state(&mut self) -> &mut S::Data {
        (**self).state()
    }
}

/// How what is written down looks, which only the result has in its type.
pub trait Format {
    const MARK: char;
}

pub struct Lines;
pub struct Words;

impl Format for Lines {
    const MARK: char = '\n';
}

impl Format for Words {
    const MARK: char = ' ';
}

pub struct Text<F>(Vec<String>, std::marker::PhantomData<F>);

#[cfg_attr(blood, blood::expose)]
pub type OfLines = Text<Lines>;
#[cfg_attr(blood, blood::expose)]
pub type OfWords = Text<Words>;

impl<F: Format> Text<F> {
    pub fn all(&self) -> String {
        self.0.join(&F::MARK.to_string())
    }
}

pub struct Service<T> {
    layers: Vec<String>,
    last: Option<T>,
}

#[cfg_attr(blood, blood::expose(with = [
    layer(L = Retry), layer(L = Timeout), swap(state = &mut Held), text(F = Lines), text(F = Words),
    remove(N = String), named(name = String),
]))]
pub type Server<T> = Service<T>;

impl<T> Service<T> {
    pub fn new() -> Self {
        Service { layers: Vec::new(), last: None }
    }

    pub fn layer<L: Layer>(&mut self, layer: L) {
        self.layers.push(layer.name());
    }

    /// Takes the value of the state, and leaves the one from before.
    pub fn swap(&mut self, mut state: impl AsState<Data = T>, value: T) {
        self.last = Some(std::mem::replace(state.state(), value));
    }

    pub fn last(&mut self) -> Option<T> {
        self.last.take()
    }

    pub fn text<F: Format>(&self) -> Text<F> {
        Text(self.layers.clone(), std::marker::PhantomData)
    }

    pub fn remove<I: IntoIterator<Item = N>, N: Into<Name>>(&mut self, all: I) {
        let all: Vec<String> = all.into_iter().map(|n| n.into().0).collect();
        self.layers.retain(|layer| !all.contains(layer));
    }

    pub fn named(&self, name: impl Into<Name>) -> usize {
        let name = name.into().0;
        self.layers.iter().filter(|layer| **layer == name).count()
    }
}

pub struct Name(String);

impl From<String> for Name {
    fn from(name: String) -> Self {
        Name(name)
    }
}

impl From<u32> for Name {
    fn from(number: u32) -> Self {
        Name(number.to_string())
    }
}

/// A type whose alias has no parameters, and whose methods take the state of a server with some.
pub struct Port<N>(N);

#[cfg_attr(blood, blood::expose(with = [touch(state = &mut Held), peek(S = Held)]))]
pub type Socket = Port<u32>;

impl Port<u32> {
    pub fn new(number: u32) -> Self {
        Port(number)
    }

    pub fn touch(&self, mut state: impl AsState) -> u32 {
        let _ = state.state();
        self.0 + 1
    }

    pub fn peek<S: AsState>(&self, state: &mut S) -> u32 {
        let _ = state.state();
        self.0
    }
}

/// Functions for arrays of any length.
pub struct Shelf<K, V>(Vec<(K, V)>);

#[cfg_attr(blood, blood::expose(with = [
    both(N = 0), both(N = 1), both(N = 2), both(N = 3), all(N = 2), all(N = 4), at(N = 2), at(N = 3), first(N = 0), first(N = 1), first(N = 3),
    at(N = 0), pairs(N = 2), pairs(N = 0), total(N = 2), total(N = 6),
]))]
pub type Shelves<K: PartialEq, V> = Shelf<K, V>;

impl<K: PartialEq, V> Shelf<K, V> {
    pub fn new() -> Self {
        Shelf(Vec::new())
    }

    pub fn push(&mut self, key: K, value: V) {
        self.0.push((key, value));
    }

    /// The values of these keys, as `get_disjoint_mut` of a map.
    pub fn both<const N: usize>(&mut self, keys: [&K; N]) -> [Option<&mut V>; N] {
        let mut found = [const { None }; N];
        for (key, value) in &mut self.0 {
            if let Some(i) = keys.iter().position(|k| *k == key) {
                found[i] = Some(value);
            }
        }
        found
    }

    pub fn all<const N: usize>(&mut self, keys: [&K; N]) -> Option<[&mut V; N]> {
        let found = self.both(keys);
        found.iter().all(Option::is_some).then(|| found.map(Option::unwrap))
    }

    pub fn at<const N: usize>(&mut self, places: [usize; N]) -> Result<[(&K, &mut V); N], usize> {
        if let Some(bad) = places.iter().find(|i| **i >= self.0.len()) {
            return Err(*bad);
        }
        let all = self.0.get_disjoint_mut(places).map_err(|_| usize::MAX)?;
        Ok(all.map(|(k, v)| (&*k, v)))
    }

    /// As `extract` of a regex: nothing but the caller says how many.
    pub fn first<const N: usize>(&self) -> (usize, [&K; N]) {
        (self.0.len(), std::array::from_fn(|i| &self.0[i].0))
    }

    pub fn pairs<const N: usize>(&mut self, all: [(K, V); N]) -> usize {
        self.0.extend(all);
        N
    }

    pub fn total<const N: usize>(&self, of: [u64; N]) -> u64 {
        of.iter().sum::<u64>() + self.0.len() as u64
    }
}

/// Objects by value and by reference, each an argument of its own.
#[cfg_attr(blood, blood::visible)]
pub fn form_joined(of: [&Port<u32>; 2], with: [Port<u32>; 1]) -> u32 {
    let [with] = with;
    of[0].0 * 100 + of[1].0 * 10 + with.0
}

/// What a list of objects holds.
#[cfg_attr(blood, blood::visible)]
pub struct FormStep(Box<u32>);

impl FormStep {
    pub fn new(n: u32) -> FormStep {
        FormStep(Box::new(n))
    }

    pub fn number(&self) -> u32 {
        *self.0
    }
}

/// A list of objects is an object, and has the methods of `Vec` that are named here.
#[cfg_attr(blood, blood::expose(methods = [new, push, pop, len]))]
pub type Steps = Vec<FormStep>;

pub struct Done(u32);

impl From<FormStep> for Done {
    fn from(step: FormStep) -> Done {
        Done(*step.0)
    }
}

pub struct Walk<T>(Vec<u32>, T);

#[cfg_attr(blood, blood::expose(with = [take(steps = Steps)]))]
pub type WalkOf<T> = Walk<T>;

impl<T> Walk<T> {
    pub fn of(name: T) -> Walk<T> {
        Walk(Vec::new(), name)
    }

    /// The type of `steps` says what its items are.
    pub fn take(&mut self, steps: impl IntoIterator<Item = impl Into<Done>>) {
        self.0.extend(steps.into_iter().map(|step| step.into().0));
    }

    pub fn back(&self) -> Vec<FormStep> {
        self.0.iter().rev().map(|n| FormStep::new(*n)).collect()
    }

    pub fn so_far(&self) -> Vec<u32> {
        self.0.clone()
    }
}

/// A trait whose methods have parameters of their own.
pub trait Mounts<At> {
    fn mount<L: Layer>(&mut self, at: At, layer: L) -> usize;

    /// This one is the trait's own.
    fn name_of<L: Layer>(&self, layer: &L) -> String {
        layer.name()
    }
}

/// With one `impl` the method has its own name and that of the pick.
#[cfg_attr(blood, blood::expose(traits = [Mounts], with = [
    mount(L = Retry), mount(L = Timeout), name_of(L = Timeout),
]))]
pub type WallOf<T> = Wall<T>;

pub struct Wall<T>(Vec<(T, String)>);

impl<T> Wall<T> {
    pub fn new() -> Self {
        Wall(Vec::new())
    }

    pub fn at(&self, i: usize) -> Option<(&T, &str)> {
        self.0.get(i).map(|(at, name)| (at, &name[..]))
    }
}

impl<T> Mounts<T> for Wall<T> {
    fn mount<L: Layer>(&mut self, at: T, layer: L) -> usize {
        self.0.push((at, layer.name()));
        self.0.len()
    }
}

/// With several, that of what each is for stands between the two.
#[cfg_attr(blood, blood::expose(traits = [Mounts], with = [mount(L = Retry), mount(L = Timeout), name_of(L = Retry)]))]
pub type GateOf<T> = Gate<T>;

pub struct Gate<T>(Wall<T>);

impl<T> Gate<T> {
    pub fn new() -> Self {
        Gate(Wall::new())
    }

    pub fn names(&self) -> Vec<String> {
        self.0.0.iter().map(|(_, name)| name.clone()).collect()
    }
}

impl<T: Default> Mounts<u8> for Gate<T> {
    fn mount<L: Layer>(&mut self, at: u8, layer: L) -> usize {
        self.0.0.push((T::default(), format!("{at}: {}", layer.name())));
        self.0.0.len()
    }
}

impl<T: Default> Mounts<String> for Gate<T> {
    fn mount<L: Layer>(&mut self, at: String, layer: L) -> usize {
        self.0.0.push((T::default(), format!("{at}: {}", layer.name())));
        self.0.0.len()
    }
}
