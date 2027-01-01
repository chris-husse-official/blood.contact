//! Generic types and functions of Rust for any type of Blood.

pub mod closures;
pub mod maps;
pub mod native;
pub mod hashes;
pub mod objects;
pub mod shared;

use std::collections::VecDeque;

#[cfg_attr(blood, blood::expose)]
pub type Queue<T> = VecDeque<T>;

/// A queue whose values can be compared.
#[cfg_attr(blood, blood::expose(methods = [new, push_back, len, contains, eq, duplicate]))]
pub type Line<T: PartialEq> = std::collections::LinkedList<T>;

/// A type parameter of a function, and not of a type.
#[cfg_attr(blood, blood::visible)]
pub fn single<U>(value: U) -> Queue<U> {
    [value].into()
}

/// Two queues whose values differ in size.
#[cfg_attr(blood, blood::visible)]
pub fn rotate<A, B>(a: &mut Queue<A>, b: &mut Queue<B>) {
    a.rotate_left(a.len().min(1));
    b.rotate_left(b.len().min(1));
}

/// Takes a value whether or not there is one.
#[cfg_attr(blood, blood::visible)]
pub fn push_some<T>(queue: &mut Queue<T>, value: Option<T>) -> bool {
    value.map(|value| queue.push_back(value)).is_some()
}

/// Takes values inside a tuple and an array.
#[cfg_attr(blood, blood::visible)]
pub fn push_all<T>(queue: &mut Queue<T>, two: (T, u64), more: [T; 2], none: Option<(u8, T)>) -> u64 {
    queue.push_back(two.0);
    queue.extend(more);
    queue.extend(none.map(|(_, value)| value));
    two.1
}

/// A pair in the first place of a pair, and an array of arrays.
#[cfg_attr(blood, blood::expose)]
pub type Pairs<T> = Vec<((T, u64), u64)>;

/// The same values in another order.
#[cfg_attr(blood, blood::visible)]
pub fn shuffled<T>(pairs: Option<((T, u64), u64)>, square: [[T; 2]; 2]) -> (Option<(T, (u64, u64))>, [T; 4]) {
    let [[a, b], [c, d]] = square;
    (pairs.map(|((value, a), b)| (value, (a, b))), [d, c, b, a])
}

/// What the closure gives, taken apart.
#[cfg_attr(blood, blood::visible)]
pub fn made<T>(f: impl FnOnce() -> (((T, u64), u64), [[T; 2]; 2])) -> (Option<(T, (u64, u64))>, [T; 4]) {
    let (pairs, square) = f();
    shuffled(Some(pairs), square)
}

/// Queues in a queue.
#[cfg_attr(blood, blood::expose)]
pub type Queues<T> = VecDeque<VecDeque<T>>;

/// Lets a closure have a whole queue, and takes the one that it gives.
#[cfg_attr(blood, blood::visible)]
pub fn passed<T>(queue: Queue<T>, f: impl FnOnce(Queue<T>, T) -> Queue<T>, more: T) -> Queue<T> {
    f(queue, more)
}

/// A number that belongs to one kind of value only. Rust copies it.
pub struct Id<T>(u32, std::marker::PhantomData<fn() -> T>);

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

#[cfg_attr(blood, blood::expose)]
pub type IdOf<T> = Id<T>;

impl<T> Id<T> {
    pub fn of(queue: &VecDeque<T>) -> Id<T> {
        Id(queue.len() as u32, std::marker::PhantomData)
    }

    pub fn number(self) -> u32 {
        self.0
    }
}

/// Panics while it has a value and a queue in its hands.
#[cfg_attr(blood, blood::visible)]
pub fn lose<T>(queue: Queue<T>, value: T) -> u64 {
    let all = (queue, value);
    all.0.len() as u64
}

/// The bytes that `malloc` has given out and not got back, for a test that nothing is left behind. 0 where that is not
/// known.
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
        }
        let Info(all) = mallinfo2();
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4]) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}
