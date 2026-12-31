//! What the calls that `e2e/net/src/main.blood` times cost in Rust, with the same runtime.

use crate::channels::relay;
use crate::{block_on, echo, echo_later, nap};
use std::hint::black_box;
use std::time::Instant;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The nanoseconds that `rounds` calls of case number `case` take.
#[cfg_attr(blood, blood::visible)]
pub fn native_ns(case: u64, rounds: u64) -> u64 {
    let start = Instant::now();
    let sum: u64 = match case {
        0 => (0..rounds).map(|i| block_on(echo(black_box(i)))).sum(),
        1 => (0..rounds).map(|i| block_on(echo_later(i))).sum(),
        2 => (0..rounds).map(|i| finish(start_echo_later(i))).sum(),
        3 => {
            for _ in 0..rounds {
                block_on(async { tokio::spawn(nap(600_000)) }).abort();
            }
            0
        }
        4 => (0..rounds).map(start_echo_later).collect::<Vec<_>>().into_iter().map(finish).sum(),
        6 => relayed(rounds),
        // The program is one task that never leaves the runtime.
        _ => block_on(async {
            let tasks: Vec<_> = (0..rounds).map(|i| tokio::spawn(echo_later(i))).collect();
            let mut sum = 0;
            for task in tasks {
                sum += task.await.expect("a number");
            }
            sum
        }),
    };
    black_box(sum);
    start.elapsed().as_nanos() as u64
}

struct Named {
    id: u64,
    _name: String,
}

/// Values through two channels, with a task in between, 64 at a time.
fn relayed(rounds: u64) -> u64 {
    let ((to, from), (on, mut last)) = (mpsc::channel(64), mpsc::channel(64));
    relay(from, on);
    let mut sum = 0;
    for _ in 0..rounds / 64 {
        for id in 0..64 {
            let sent = block_on(to.send(Named { id, _name: format!("the name of number {id}") }));
            assert!(sent.is_ok());
        }
        for _ in 0..64 {
            sum += block_on(last.recv()).map_or(0, |value: Named| value.id);
        }
    }
    sum
}

fn start_echo_later(i: u64) -> JoinHandle<u64> {
    block_on(async { tokio::spawn(echo_later(i)) })
}

fn finish(task: JoinHandle<u64>) -> u64 {
    block_on(task).expect("a number")
}
