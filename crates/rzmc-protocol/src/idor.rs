use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use crate::varint::VarInt;
use bytes::BufMut;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdOr<T> {
    Id(i32),
    Inline(T),
}

impl<T: Encode> Encode for IdOr<T> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        match self {
            IdOr::Id(id) => VarInt(id.wrapping_add(1)).encode(buf),
            IdOr::Inline(v) => {
                VarInt(0).encode(buf);
                v.encode(buf);
            }
        }
    }
}

impl<T: Decode> Decode for IdOr<T> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let v = VarInt::decode(buf)?.0;
        if v == 0 {
            Ok(IdOr::Inline(T::decode(buf)?))
        } else if v > 0 {
            Ok(IdOr::Id(v - 1))
        } else {
            Err(ProtocolError::InvalidData("negative holder id"))
        }
    }
}
