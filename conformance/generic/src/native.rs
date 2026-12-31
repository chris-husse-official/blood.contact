//! What `e2e/generic`'s program measures, done by Rust with types of its own.

use crate::maps::Table;
use std::collections::{BinaryHeap, VecDeque};
use std::hint::black_box;
use std::time::Instant;

/// One that Blood shares with Rust, next to `Table`, which holds any.
#[cfg_attr(blood, blood::expose(methods = [new, insert, get]))]
pub type Numbers = indexmap::IndexMap<u64, u64>;

struct Item {
    id: u64,
    _name: String,
}

fn item(id: u64) -> Item {
    Item { id, _name: format!("the name of number {id}") }
}

/// The time of `put` for each of `values`, and of `ask` for each number below `count`, in nanoseconds.
fn times<C, V>(
    count: u64,
    mut all: C,
    values: Vec<V>,
    mut put: impl FnMut(&mut C, V),
    mut ask: impl FnMut(&mut C, u64) -> u64,
) -> (u64, u64) {
    let start = Instant::now();
    values.into_iter().for_each(|value| put(&mut all, value));
    let filled = Instant::now();
    let sum = (0..count).fold(0, |sum: u64, i| sum.wrapping_add(ask(&mut all, i)));
    black_box(sum);
    ((filled - start).as_nanos() as u64, filled.elapsed().as_nanos() as u64)
}

/// Case number `case` of the program: nanoseconds to put `count` values in, and to get them.
#[cfg_attr(blood, blood::visible)]
pub fn native(case: u32, count: u64) -> (u64, u64) {
    let mixed = |i: u64| i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    match case {
        0 => times(
            count,
            Table::<u64, u64>::new(),
            (0..count).map(|i| (mixed(i), i)).collect(),
            |all, (key, value)| {
                all.insert(key, value);
            },
            |all, i| all.get(&mixed(i)).copied().unwrap_or(0),
        ),
        1 => {
            let keys: Vec<String> = (0..count).map(|i| format!("the key {i}")).collect();
            times(
                count,
                Table::<String, Item>::new(),
                keys.iter().cloned().zip((0..count).map(item)).collect(),
                |all, (key, value)| {
                    all.insert(key, value);
                },
                |all, i| all.get(&keys[i as usize]).map_or(0, |item| item.id),
            )
        }
        2 => times(
            count,
            VecDeque::new(),
            (0..count).collect(),
            VecDeque::push_back,
            |all, _| all.pop_front().unwrap_or(0),
        ),
        3 => times(
            count,
            VecDeque::new(),
            (0..count).map(item).collect(),
            VecDeque::push_back,
            |all, _| all.pop_front().map_or(0, |item| item.id),
        ),
        _ => times(
            count,
            BinaryHeap::new(),
            (0..count).map(mixed).collect(),
            BinaryHeap::push,
            |all, _| all.pop().unwrap_or(0),
        ),
    }
}
