//! Files.

pub use std::os::fd::AsRawFd;
pub use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

#[cfg_attr(blood, blood::expose)]
pub use std::fs::Metadata;
#[cfg_attr(blood, blood::expose)]
pub use std::io::SeekFrom;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::DirEntry;
#[cfg_attr(blood, blood::expose(traits = [AsyncReadExt, AsyncWriteExt, AsyncSeekExt, AsRawFd]))]
pub use tokio::fs::File;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::OpenOptions;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::ReadDir;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::create_dir_all;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::metadata;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::read;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::read_dir;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::read_to_string;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::remove_dir_all;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::remove_file;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::rename;
#[cfg_attr(blood, blood::expose)]
pub use tokio::fs::write;
