//! Sockets, and what reads and writes them.

pub use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::io::{BufReader, BufWriter, Lines};

#[cfg_attr(blood, blood::expose)]
pub use std::net::IpAddr;
#[cfg_attr(blood, blood::expose)]
pub use std::net::Ipv4Addr;
#[cfg_attr(blood, blood::expose)]
pub use std::net::Ipv6Addr;
#[cfg_attr(blood, blood::expose)]
pub use std::net::Shutdown;
#[cfg_attr(blood, blood::expose)]
pub use std::net::SocketAddr;
#[cfg_attr(blood, blood::expose)]
pub use tokio::io::Interest;
#[cfg_attr(blood, blood::expose)]
pub use tokio::io::Ready;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::TcpListener;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::TcpSocket;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt, AsyncWriteExt]))]
pub use tokio::net::TcpStream;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::UdpSocket;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt]))]
pub use tokio::net::tcp::OwnedReadHalf;
#[cfg_attr(blood, blood::expose(traits = [AsyncWriteExt]))]
pub use tokio::net::tcp::OwnedWriteHalf;

#[cfg_attr(blood, blood::expose)]
pub use tokio::net::UnixDatagram;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::UnixListener;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt, AsyncWriteExt]))]
pub use tokio::net::UnixStream;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt]))]
pub use tokio::net::unix::OwnedReadHalf as UnixReadHalf;
#[cfg_attr(blood, blood::expose(traits = [AsyncWriteExt]))]
pub use tokio::net::unix::OwnedWriteHalf as UnixWriteHalf;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::unix::SocketAddr as UnixAddr;
#[cfg_attr(blood, blood::expose)]
pub use tokio::net::unix::UCred;

#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt, AsyncBufReadExt]))]
pub type TcpReader = BufReader<OwnedReadHalf>;
#[cfg_attr(blood, blood::expose(traits = [AsyncWriteExt]))]
pub type TcpWriter = BufWriter<OwnedWriteHalf>;
#[cfg_attr(blood, blood::expose)]
pub type TcpLines = Lines<BufReader<OwnedReadHalf>>;
