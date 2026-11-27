use crate::tag::TagType;

#[derive(Debug, thiserror::Error)]
pub enum NbtError {
    #[error("unexpected end of input")]
    UnexpectedEof,
    #[error("invalid tag type id {0}")]
    InvalidTagType(u8),
    #[error("expected a compound root, found {0:?}")]
    RootNotCompound(TagType),
    #[error("nesting deeper than {0} levels")]
    DepthExceeded(usize),
    #[error("input larger than the {0} byte limit")]
    SizeExceeded(usize),
    #[error("negative length {0}")]
    NegativeLength(i32),
    #[error("declared length {0} exceeds the remaining input")]
    LengthExceedsInput(usize),
    #[error("list of type end must be empty")]
    NonEmptyEndList,
    #[error("list element type mismatch: expected {expected:?}, found {found:?}")]
    ListTypeMismatch { expected: TagType, found: TagType },
    #[error("invalid modified UTF-8 string")]
    InvalidMutf8,
    #[error("string of {0} bytes does not fit in 65535")]
    StringTooLong(usize),
    #[error("{0} elements do not fit in an i32 length")]
    LengthOverflow(usize),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
