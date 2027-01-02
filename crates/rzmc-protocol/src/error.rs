use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unexpected end of input")]
    UnexpectedEof,
    #[error("VarInt longer than 5 bytes")]
    VarIntTooLong,
    #[error("VarLong longer than 10 bytes")]
    VarLongTooLong,
    #[error("string too long: {len} exceeds {max}")]
    StringTooLong { len: usize, max: usize },
    #[error("invalid UTF-8")]
    InvalidUtf8,
    #[error("invalid identifier: {0}")]
    InvalidIdentifier(String),
    #[error("length {len} out of range, max {max}")]
    LengthOutOfRange { len: i64, max: usize },
    #[error("invalid data: {0}")]
    InvalidData(&'static str),
    #[error("{0} trailing bytes after packet")]
    TrailingBytes(usize),
    #[error("frame length {0} exceeds the maximum")]
    FrameTooLong(usize),
    #[error("empty frame")]
    EmptyFrame,
    #[error("compressed packet size {size} is below threshold {threshold}")]
    BelowThreshold { size: usize, threshold: usize },
    #[error("uncompressed size {0} exceeds the maximum")]
    UncompressedTooLarge(usize),
    #[error("decompression failed: {0}")]
    Decompress(String),
    #[error("decompressed size mismatch")]
    SizeMismatch,
    #[error("compression failed: {0}")]
    Compress(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
