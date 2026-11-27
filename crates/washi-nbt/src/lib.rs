mod compound;
mod compress;
mod error;
mod list;
pub mod mutf8;
mod read;
mod snbt;
mod tag;
mod write;

pub use compound::Compound;
pub use compress::{
    read_gzip, read_gzip_file, read_zlib, read_zlib_file, write_gzip, write_gzip_file, write_zlib,
    write_zlib_file,
};
pub use error::NbtError;
pub use list::List;
pub use read::{
    Limits, MAX_DEPTH, read_file_root, read_file_root_with, read_network, read_network_root,
    read_network_with,
};
pub use tag::{Tag, TagType};
pub use write::{write_file_root, write_network, write_network_root};

pub type Result<T> = std::result::Result<T, NbtError>;
