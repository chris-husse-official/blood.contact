//! Objects with type parameters that Rust lends, in a result and to a closure.

/// What is in it, and how often it has changed.
pub struct Basket<T> {
    all: Vec<T>,
    changes: u64,
}

/// Two with the same parameters, which lends either.
pub struct Cellar<K, V> {
    keys: Basket<K>,
    values: Basket<V>,
}

/// As wasmtime's `Caller<'_, T>`: one that borrows, and that a closure gets as `&mut`.
pub struct Guest<'a, T> {
    host: &'a mut T,
    name: &'a str,
}

#[cfg_attr(blood, blood::expose)]
pub type LentBasket<T> = Basket<T>;
#[cfg_attr(blood, blood::expose)]
pub type LentCellar<K, V> = Cellar<K, V>;
#[cfg_attr(blood, blood::expose)]
pub type LentGuest<'a, T> = Guest<'a, T>;

impl<T> Basket<T> {
    pub fn new() -> Self {
        Basket { all: Vec::new(), changes: 0 }
    }
    pub fn push(&mut self, one: T) {
        self.changes += 1;
        self.all.push(one);
    }
    pub fn pop(&mut self) -> Option<T> {
        self.changes += 1;
        self.all.pop()
    }
    pub fn first(&self) -> Option<&T> {
        self.all.first()
    }
    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.all.first_mut()
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn changes(&self) -> u64 {
        self.changes
    }
    /// Itself, as a part of a tuple.
    pub fn itself(&self) -> (&Self, usize) {
        (self, self.all.len())
    }
}

impl<K, V> Cellar<K, V> {
    pub fn new() -> Self {
        Cellar { keys: Basket::new(), values: Basket::new() }
    }
    pub fn put(&mut self, key: K, value: V) {
        self.keys.push(key);
        self.values.push(value);
    }
    pub fn keys(&self) -> &Basket<K> {
        &self.keys
    }
    pub fn values(&self) -> Option<&Basket<V>> {
        (!self.values.all.is_empty()).then_some(&self.values)
    }
    pub fn values_mut(&mut self) -> &mut Basket<V> {
        &mut self.values
    }
    /// What closures get.
    pub fn visit(&self, mut f: impl FnMut(&Basket<K>, Option<&Basket<V>>) -> u64) -> u64 {
        f(&self.keys, None) + f(&self.keys, Some(&self.values))
    }
    pub fn change(&mut self, mut f: impl FnMut(&mut Basket<V>)) {
        f(&mut self.values)
    }
}

impl<T> Guest<'_, T> {
    pub fn data(&self) -> &T {
        self.host
    }
    pub fn data_mut(&mut self) -> &mut T {
        self.host
    }
    pub fn name(&self) -> &str {
        self.name
    }
}

/// The two have to be of one type.
#[cfg_attr(blood, blood::visible)]
pub fn lent_longer<'a, T>(a: &'a Basket<T>, b: Option<&'a Basket<T>>) -> &'a Basket<T> {
    b.filter(|b| b.all.len() > a.all.len()).unwrap_or(a)
}

#[cfg_attr(blood, blood::visible)]
pub fn lent_sum<T, U>(a: &Basket<T>, b: &Basket<T>, c: &Basket<U>) -> usize {
    a.all.len() + b.all.len() + c.all.len()
}

/// Calls the closure for each name, and gives the host back.
#[cfg_attr(blood, blood::visible)]
pub fn lent_call<T>(mut host: T, names: &str, mut f: impl FnMut(&mut Guest<'_, T>) -> bool) -> T {
    for name in names.split(' ') {
        if !f(&mut Guest { host: &mut host, name }) {
            break;
        }
    }
    host
}

/// The same with a closure that Rust keeps.
pub struct Calls<T> {
    all: Vec<Box<dyn Fn(&mut Guest<'_, T>, u64) -> u64 + Send + Sync>>,
}

#[cfg_attr(blood, blood::expose)]
pub type LentCalls<T> = Calls<T>;

impl<T> Calls<T> {
    pub fn new() -> Self {
        Calls { all: Vec::new() }
    }
    pub fn add(&mut self, f: impl Fn(&mut Guest<'_, T>, u64) -> u64 + Send + Sync + 'static) {
        self.all.push(Box::new(f));
    }
    pub fn run(&self, mut host: T, n: u64) -> (T, u64) {
        let n = self.all.iter().fold(n, |n, f| f(&mut Guest { host: &mut host, name: "kept" }, n));
        (host, n)
    }
}
