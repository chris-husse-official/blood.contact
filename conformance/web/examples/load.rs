//! `load http://ADDRESS CONNECTIONS SECONDS`: asks a server of `demo/server` as often as it can, with one request at a time
//! on each connection, and prints how many requests a second it answered and how long half and 99 % of them took at most.

use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Reads one answer, whose status must be `status`, and gives its body.
async fn answer(stream: &mut TcpStream, read: &mut Vec<u8>, status: &[u8]) -> Vec<u8> {
    read.clear();
    loop {
        assert!(stream.read_buf(read).await.expect("an answer") > 0, "the server has closed the connection");
        let Some(end) = read.windows(4).position(|four| four == b"\r\n\r\n") else { continue };
        let head = std::str::from_utf8(&read[..end]).expect("a head that is text");
        assert_eq!(&read[9..12], status, "{head}");
        let length = head.lines().find_map(|line| line.strip_prefix("content-length: ")).expect("a length");
        let whole = end + 4 + length.parse::<usize>().expect("a number");
        if read.len() == whole {
            return read[end + 4..].to_vec();
        }
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, url, connections, seconds] = &args[..] else { panic!("usage: load http://ADDRESS CONNECTIONS SECONDS") };
    let address = url.strip_prefix("http://").expect("a URL").to_owned();
    let (connections, seconds): (usize, f64) = (connections.parse().unwrap(), seconds.parse().unwrap());
    let new = r#"{"text":"buy milk","tags":["demo","shop"]}"#;
    let post = format!("POST /notes HTTP/1.1\r\nhost: x\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{new}", new.len());
    let note = r#"{"id":0,"text":"buy milk","tags":["demo","shop"]}"#;
    for (name, request, status, body) in [
        ("POST /notes", post.as_str(), b"201", None),
        ("GET /notes/0", "GET /notes/0 HTTP/1.1\r\nhost: x\r\n\r\n", b"200", Some(note)),
        ("GET /", "GET / HTTP/1.1\r\nhost: x\r\n\r\n", b"200", Some("hello")),
    ] {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        let running: Vec<_> = (0..connections)
            .map(|_| {
                let (address, request) = (address.clone(), request.to_owned());
                tokio::spawn(async move {
                    let mut stream = TcpStream::connect(address).await.expect("a connection");
                    stream.set_nodelay(true).unwrap();
                    let (mut read, mut took) = (Vec::with_capacity(4096), Vec::new());
                    while Instant::now() < end {
                        let start = Instant::now();
                        stream.write_all(request.as_bytes()).await.expect("a request");
                        let got = answer(&mut stream, &mut read, status).await;
                        took.push(start.elapsed().as_nanos() as u64);
                        if let Some(body) = body {
                            assert_eq!(got, body.as_bytes());
                        }
                    }
                    took
                })
            })
            .collect();
        let mut took = Vec::new();
        for one in running {
            took.append(&mut one.await.unwrap());
        }
        took.sort_unstable();
        let at = |part: f64| took[(took.len() as f64 * part) as usize] / 1000;
        println!("{name:<13} {:>8.0} requests/s, half within {} us, 99 % within {} us", took.len() as f64 / seconds, at(0.5), at(0.99));
    }
}
