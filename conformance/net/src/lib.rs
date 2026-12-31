//! tokio for Blood: timers, TCP, channels, HTTP and tasks. Every server listens on 127.0.0.1, on a port that the system
//! chooses.

pub mod channels;
pub mod http;
mod native;
pub mod tasks;
pub use native::native_ns;

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use std::future::Future;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::runtime::{Handle, Runtime};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinSet};

// ---- the runtime

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));

/// Runs the futures of Blood's calls.
#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    match second() {
        Some(handle) => handle.block_on(future),
        None => RUNTIME.block_on(future),
    }
}

/// Runs the futures that Blood starts.
#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    match second() {
        Some(handle) => handle.spawn(future),
        None => RUNTIME.spawn(future),
    };
}

/// A runtime that a test can stop, and that works in a child process: a fork copies no threads.
static SECOND: Mutex<Option<Runtime>> = Mutex::new(None);
static SECOND_HANDLE: LazyLock<Handle> = LazyLock::new(|| {
    let runtime = Runtime::new().expect("a runtime");
    let handle = runtime.handle().clone();
    *SECOND.lock().unwrap() = Some(runtime);
    handle
});
static USE_SECOND: AtomicBool = AtomicBool::new(false);

fn second() -> Option<&'static Handle> {
    USE_SECOND.load(Ordering::Relaxed).then(|| &*SECOND_HANDLE)
}

/// From now on this process uses the second runtime.
#[cfg_attr(blood, blood::visible)]
pub fn use_second_runtime() {
    USE_SECOND.store(true, Ordering::Relaxed);
}

/// Stops the second runtime. It drops every task, and later ones at once.
#[cfg_attr(blood, blood::visible)]
pub fn stop_second_runtime() {
    LazyLock::force(&SECOND_HANDLE);
    if let Some(runtime) = SECOND.lock().unwrap().take() {
        runtime.shutdown_timeout(Duration::from_secs(2));
    }
}

// ---- timers and tasks

#[cfg_attr(blood, blood::visible)]
pub async fn nap(ms: u64) -> u64 {
    tokio::time::sleep(Duration::from_millis(ms)).await;
    ms
}

/// Returns at once: what is left is the cost of the call.
#[cfg_attr(blood, blood::visible)]
pub async fn echo(n: u64) -> u64 {
    n
}

/// Lets the runtime do something else first.
#[cfg_attr(blood, blood::visible)]
pub async fn echo_later(n: u64) -> u64 {
    tokio::task::yield_now().await;
    n
}

/// The operation has a value of its own of each of these, also of what is behind a `&`.
#[cfg_attr(blood, blood::visible)]
pub async fn letters_later(
    first: char,
    by: &(u8, u32),
    rest: Option<Vec<String>>,
    last: &[(char, u8)],
) -> (String, [u32; 2]) {
    let mut text = String::from(first);
    for part in rest.into_iter().flatten() {
        tokio::task::yield_now().await;
        text.push_str(&part);
    }
    text.extend(last.iter().flat_map(|(letter, times)| std::iter::repeat_n(*letter, usize::from(*times))));
    (text.repeat(usize::from(by.0)), [by.1; 2])
}

/// The squares of `0..n`, each from a task of its own.
#[cfg_attr(blood, blood::visible)]
pub fn sum_of_squares(n: u64) -> impl Future<Output = u64> + Send {
    async move {
        let mut tasks: JoinSet<u64> = (0..n).map(|i| async move { i * i }).collect();
        let mut sum = 0;
        while let Some(square) = tasks.join_next().await {
            sum += square.expect("a square");
        }
        sum
    }
}

/// Small, and no plain data: Blood passes its bytes, and the operation keeps them.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub struct Pace {
    ms: u32,
    times: u8,
}

impl Pace {
    pub fn new(ms: u32, times: u8) -> Pace {
        Pace { ms, times }
    }
}

#[cfg_attr(blood, blood::visible)]
pub async fn paces(first: Pace, then: &Pace, last: Option<Pace>) -> u64 {
    let mut all = 0;
    for pace in [Some(first), Some(*then), last].into_iter().flatten() {
        for _ in 0..pace.times {
            all += nap(pace.ms as u64).await;
        }
    }
    all
}

#[cfg_attr(blood, blood::visible)]
pub async fn panic_after(ms: u64, message: &str) {
    nap(ms).await;
    panic!("{message}");
}

// ---- TCP

#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub enum NetError {
    Refused,
    Closed,
    Other(String),
}

impl From<std::io::Error> for NetError {
    fn from(error: std::io::Error) -> NetError {
        match error.kind() {
            ErrorKind::ConnectionRefused => NetError::Refused,
            ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::BrokenPipe => NetError::Closed,
            _ => NetError::Other(error.to_string()),
        }
    }
}

/// On a port that the system chooses, with room for 1,024 clients that connect at once. `TcpListener::bind` has room for
/// 128, and the system lets each further one wait for a second before it tries again.
fn listen() -> std::io::Result<TcpListener> {
    let socket = TcpSocket::new_v4()?;
    socket.bind(([127, 0, 0, 1], 0).into())?;
    socket.listen(1024)
}

/// Sends back every line. Stops, with all its connections, when it is dropped.
#[cfg_attr(blood, blood::visible)]
pub struct EchoServer {
    port: u16,
    lines: Arc<AtomicU64>,
    task: AbortHandle,
}

impl EchoServer {
    pub async fn listen() -> Result<EchoServer, NetError> {
        let listener = listen()?;
        let port = listener.local_addr()?.port();
        let lines = Arc::new(AtomicU64::new(0));
        let counted = lines.clone();
        let task = tokio::spawn(async move {
            // Dropped with this task, and all connections with it.
            let mut connections = JoinSet::new();
            loop {
                tokio::select! {
                    Ok((stream, _)) = listener.accept() => { connections.spawn(send_back(stream, counted.clone())); }
                    Some(_) = connections.join_next() => {}
                }
            }
        });
        Ok(EchoServer { port, lines, task: task.abort_handle() })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn lines(&self) -> u64 {
        self.lines.load(Ordering::Relaxed)
    }
}

impl Drop for EchoServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn send_back(stream: TcpStream, lines: Arc<AtomicU64>) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut line = Vec::new();
    while read.read_until(b'\n', &mut line).await? > 0 {
        lines.fetch_add(1, Ordering::Relaxed);
        write.write_all(&line).await?;
        line.clear();
    }
    Ok(())
}

#[cfg_attr(blood, blood::visible)]
pub struct Connection {
    read: BufReader<OwnedReadHalf>,
    write: OwnedWriteHalf,
}

impl Connection {
    pub async fn open(port: u16) -> Result<Connection, NetError> {
        let (read, write) = TcpStream::connect(("127.0.0.1", port)).await?.into_split();
        Ok(Connection { read: BufReader::new(read), write })
    }

    /// Sends a line and waits for the one that comes back.
    pub async fn ask(&mut self, line: &str) -> Result<String, NetError> {
        self.write.write_all(format!("{line}\n").as_bytes()).await?;
        let mut back = String::new();
        if self.read.read_line(&mut back).await? == 0 {
            return Err(NetError::Closed);
        }
        back.truncate(back.trim_end().len());
        Ok(back)
    }
}

/// Asks for the last time. It owns the connection, so Blood can start it as well.
#[cfg_attr(blood, blood::visible)]
pub async fn ask_last(mut connection: Connection, line: &str) -> Result<String, NetError> {
    connection.ask(line).await
}

/// Asks over a connection of its own.
#[cfg_attr(blood, blood::visible)]
pub async fn ask(port: u16, line: &str) -> Result<String, NetError> {
    Connection::open(port).await?.ask(line).await
}

// ---- channels

/// The other end is closed.
#[cfg_attr(blood, blood::visible)]
#[derive(Debug)]
pub struct Closed {
    pub sent: u64,
}

/// A task of Rust that gets texts from Blood and sends each back in upper case.
#[cfg_attr(blood, blood::visible)]
pub struct Shouter {
    texts: Mutex<Option<mpsc::Sender<String>>>,
    shouted: tokio::sync::Mutex<mpsc::Receiver<String>>,
    sent: AtomicU64,
}

impl Shouter {
    /// Each channel has room for `room` texts.
    pub async fn new(room: usize) -> Shouter {
        let (texts, mut incoming) = mpsc::channel::<String>(room);
        let (outgoing, shouted) = mpsc::channel(room);
        tokio::spawn(async move {
            while let Some(text) = incoming.recv().await {
                if outgoing.send(text.to_uppercase()).await.is_err() {
                    break;
                }
            }
        });
        Shouter {
            texts: Mutex::new(Some(texts)),
            shouted: tokio::sync::Mutex::new(shouted),
            sent: AtomicU64::new(0),
        }
    }

    /// Waits while the channel is full.
    pub async fn send(&self, text: &str) -> Result<(), Closed> {
        let closed = || Closed { sent: self.sent.load(Ordering::Relaxed) };
        let texts = self.texts.lock().unwrap().clone().ok_or_else(closed)?;
        texts.send(text.into()).await.map_err(|_| closed())?;
        self.sent.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Waits for the next text. `None` after the last one.
    pub async fn next(&self) -> Option<String> {
        self.shouted.lock().await.recv().await
    }

    pub fn close(&self) {
        self.texts.lock().unwrap().take();
    }
}

/// Lends the shouters that it has.
#[cfg_attr(blood, blood::visible)]
pub struct Choir {
    voices: Vec<Shouter>,
}

impl Choir {
    pub async fn new(voices: usize, room: usize) -> Choir {
        let mut choir = Choir { voices: Vec::new() };
        for _ in 0..voices {
            choir.voices.push(Shouter::new(room).await);
        }
        choir
    }

    pub fn voice(&self, i: usize) -> Option<&Shouter> {
        self.voices.get(i)
    }

    pub fn voice_mut(&mut self, i: usize) -> Option<&mut Shouter> {
        self.voices.get_mut(i)
    }
}

impl Shouter {
    /// Starts anew, with other channels.
    pub async fn renew(&mut self, room: usize) {
        *self = Shouter::new(room).await;
    }

    /// Takes the next text, or else the next one of `other`, and shouts it with `mark` behind it.
    pub async fn relay(&self, mark: Option<&str>, other: Option<&Shouter>) -> Option<String> {
        let mut text = self.next().await;
        if let (None, Some(other)) = (&text, other) {
            text = other.next().await;
        }
        text.map(|text| text + mark.unwrap_or_default())
    }
}

// ---- types of tokio itself

#[cfg_attr(blood, blood::expose(methods = [const_new, notified, notify_one, notify_waiters]))]
pub use tokio::sync::Notify;

#[cfg_attr(blood, blood::expose(methods = [new, acquire, available_permits, close]))]
pub use tokio::sync::Semaphore;

#[cfg_attr(blood, blood::expose(methods = [num_permits]))]
pub use tokio::sync::SemaphorePermit;

// ---- HTTP

/// A server that answers `GET /<name>` with `<greeting>, <name>`, and `/` with 404.
#[cfg_attr(blood, blood::visible)]
pub struct Site {
    port: u16,
    task: AbortHandle,
}

impl Site {
    pub async fn listen(greeting: &str) -> Result<Site, NetError> {
        let listener = listen()?;
        let port = listener.local_addr()?.port();
        let greeting: Arc<str> = greeting.into();
        let task = tokio::spawn(async move {
            let mut connections = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                let greeting = greeting.clone();
                let answer = service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                    let name = request.uri().path().trim_start_matches('/').to_string();
                    let greeting = greeting.clone();
                    async move {
                        let (status, body) = match name.as_str() {
                            "" => (404, "nobody".to_string()),
                            name => (200, format!("{greeting}, {name}")),
                        };
                        hyper::Response::builder().status(status).body(Full::new(Bytes::from(body)))
                    }
                });
                let http = hyper::server::conn::http1::Builder::new();
                connections.spawn(http.serve_connection(TokioIo::new(stream), answer));
            }
        });
        Ok(Site { port, task: task.abort_handle() })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg_attr(blood, blood::visible)]
pub struct Page {
    pub status: u16,
    pub body: String,
}

/// Keeps its connections open for the next request.
#[cfg_attr(blood, blood::visible)]
pub struct Client(reqwest::Client);

impl Client {
    pub fn new() -> Result<Client, reqwest::Error> {
        // Not even a proxy that the environment names is asked.
        reqwest::Client::builder().no_proxy().build().map(Client)
    }

    pub async fn get(&self, url: &str) -> Result<Page, reqwest::Error> {
        let response = self.0.get(url).send().await?;
        Ok(Page { status: response.status().as_u16(), body: response.text().await? })
    }
}
