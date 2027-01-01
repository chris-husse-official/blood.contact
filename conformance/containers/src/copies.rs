//! Where Rust asks for values that are `Copy`.

use std::hash::Hash;

/// What a `petgraph` calls its nodes: the values themselves, which it copies.
#[cfg_attr(blood, blood::expose)]
pub type Links<N: Copy + Ord + Hash, E> = petgraph::graphmap::DiGraphMap<N, E>;

/// The nodes of `links` in an order in which each comes before those that it leads to, or one that leads to itself.
#[cfg_attr(blood, blood::visible)]
pub fn sorted<N: Copy + Ord + Hash, E>(links: &Links<N, E>) -> (Vec<N>, Option<N>) {
    match petgraph::algo::toposort(links, None) {
        Ok(all) => (all, None),
        Err(cycle) => (Vec::new(), Some(cycle.node_id())),
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn twice<T: Copy>(value: T) -> [T; 2] {
    [value; 2]
}

/// The largest of the values, and all without it.
#[cfg_attr(blood, blood::visible)]
pub fn without_largest<T: Copy + Ord>(values: &[T]) -> Option<(T, Vec<T>)> {
    let largest = values.iter().copied().max()?;
    Some((largest, values.iter().copied().filter(|x| *x != largest).collect()))
}

/// Moves the last `count` values to the front.
#[cfg_attr(blood, blood::visible)]
pub fn copy_to_front<T: Copy>(values: &mut [T], count: usize) {
    values.copy_within(values.len() - count.., 0);
}
