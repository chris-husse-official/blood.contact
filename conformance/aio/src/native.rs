//! What the calls that `e2e/aio/src/main.blood` times cost in Rust, with the same runtime, and a server for both.

use crate::block_on;
use std::hint::black_box;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

/// The address of a server that sends everything back, for as long as the program runs.
#[cfg_attr(blood, blood::visible)]
pub async fn echo_server() -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?.to_string();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _ = stream.set_nodelay(true);
                let (mut from, mut to) = stream.split();
                tokio::io::copy(&mut from, &mut to).await
            });
        }
    });
    Ok(address)
}

/// The nanoseconds that `rounds` calls of case number `case` take. `address` is that of the server.
#[cfg_attr(blood, blood::visible)]
pub fn native_ns(case: u64, rounds: u64, address: &str) -> u64 {
    let (gate, bell, stop) = (Semaphore::new(3), Notify::new(), CancellationToken::new());
    let connect = || {
        let stream = block_on(TcpStream::connect(address)).expect("a connection");
        stream.set_nodelay(true).expect("a socket");
        stream
    };
    let start = Instant::now();
    match case {
        0 => (0..rounds).for_each(|_| _ = black_box(gate.available_permits())),
        1 => (0..rounds).for_each(|_| drop(block_on(gate.acquire()))),
        2 => {
            for _ in 0..rounds {
                bell.notify_one();
                block_on(async { tokio::select! { biased; _ = stop.cancelled() => {}, _ = bell.notified() => {} } });
            }
        }
        3 => {
            let (to, mut from) = mpsc::channel(64);
            for _ in 0..rounds / 64 {
                (0..64u64).for_each(|i| block_on(to.send(i)).expect("a receiver"));
                (0..64).for_each(|_| _ = block_on(from.recv()));
            }
        }
        4 | 5 => {
            let (mut stream, mut buffer) = (connect(), [0; 64]);
            for _ in 0..rounds {
                block_on(async {
                    stream.write_all(&buffer).await.expect("sent");
                    if case == 4 {
                        stream.read_exact(&mut buffer).await.expect("an answer");
                    } else {
                        tokio::select! {
                            biased;
                            _ = stop.cancelled() => {}
                            read = stream.read_exact(&mut buffer) => assert!(read.is_ok()),
                        }
                    }
                });
            }
        }
        _ => {
            let (mut stream, mut buffer) = (connect(), vec![0; 65536]);
            for _ in 0..rounds {
                block_on(async {
                    stream.write_all(&buffer).await.expect("sent");
                    stream.read_exact(&mut buffer).await.expect("an answer");
                });
            }
        }
    }
    start.elapsed().as_nanos() as u64
}
