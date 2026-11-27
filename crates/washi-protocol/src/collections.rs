use crate::error::ProtocolError;
use crate::prim::need;
use crate::traits::{Decode, Encode};
use crate::varint::VarInt;
use bytes::{BufMut, Bytes};

fn read_len(buf: &mut &[u8], max: usize) -> Result<usize, ProtocolError> {
    let len = VarInt::decode(buf)?.0;
    if len < 0 || len as usize > max {
        return Err(ProtocolError::LengthOutOfRange {
            len: len as i64,
            max,
        });
    }
    Ok(len as usize)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrefixedArray<T, const MAX: usize = 65536>(pub Vec<T>);

impl<T: Encode, const MAX: usize> Encode for PrefixedArray<T, MAX> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        VarInt(self.0.len() as i32).encode(buf);
        for v in &self.0 {
            v.encode(buf);
        }
    }
}

impl<T: Decode, const MAX: usize> Decode for PrefixedArray<T, MAX> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let len = read_len(buf, MAX)?;
        let mut out = Vec::with_capacity(len.min(buf.len()));
        for _ in 0..len {
            out.push(T::decode(buf)?);
        }
        Ok(Self(out))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrefixedBytes<const MAX: usize = 1_048_576>(pub Bytes);

impl<const MAX: usize> Encode for PrefixedBytes<MAX> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        VarInt(self.0.len() as i32).encode(buf);
        buf.put_slice(&self.0);
    }
}

impl<const MAX: usize> Decode for PrefixedBytes<MAX> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let len = read_len(buf, MAX)?;
        need(buf, len)?;
        let (head, tail) = buf.split_at(len);
        let out = Bytes::copy_from_slice(head);
        *buf = tail;
        Ok(Self(out))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemainingBytes(pub Bytes);

impl Encode for RemainingBytes {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_slice(&self.0);
    }
}

impl Decode for RemainingBytes {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let out = Bytes::copy_from_slice(buf);
        *buf = &buf[buf.len()..];
        Ok(Self(out))
    }
}
