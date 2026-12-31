//! What `e2e/containers`' program measures, done by Rust with a type of its own.

use crate::lists::{drained, par_sort, position, queued, truncate};
use std::hint::black_box;
use std::time::Instant;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Item {
    id: u64,
    name: String,
}

fn item(id: u64) -> Item {
    Item { id, name: format!("the name of number {id}") }
}

fn timed<T: Ord + Send>(case: u32, mut values: Vec<T>) -> u64 {
    let start = Instant::now();
    match case {
        0 => values = black_box(drained(black_box(queued(values)))),
        1 => {
            black_box(position(Some(black_box(&values)), &values[0]));
        }
        2 => truncate(black_box(&mut values), usize::MAX),
        _ => par_sort(&mut values),
    }
    let time = start.elapsed().as_nanos() as u64;
    black_box(values);
    time
}

/// Nanoseconds for case number `case` of the program with `count` values, numbers or structs with a text.
#[cfg_attr(blood, blood::visible)]
pub fn native(case: u32, count: u64, numbers: bool) -> u64 {
    let mixed = (0..count).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    if numbers { timed(case, mixed.collect()) } else { timed(case, mixed.map(item).collect()) }
}
