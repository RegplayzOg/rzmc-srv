use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use crate::varint::VarInt;
use bytes::BufMut;

pub fn encode_string<B: BufMut>(s: &str, buf: &mut B) {
    VarInt(s.len() as i32).encode(buf);
    buf.put_slice(s.as_bytes());
}

pub fn decode_string_with_max(buf: &mut &[u8], max_chars: usize) -> Result<String, ProtocolError> {
    let len = VarInt::decode(buf)?.0;
    let max_bytes = max_chars * 3;
    if len < 0 {
        return Err(ProtocolError::LengthOutOfRange {
            len: len as i64,
            max: max_bytes,
        });
    }
    let len = len as usize;
    if len > max_bytes {
        return Err(ProtocolError::StringTooLong {
            len,
            max: max_bytes,
        });
    }
    if buf.len() < len {
        return Err(ProtocolError::UnexpectedEof);
    }
    let (head, tail) = buf.split_at(len);
    let s = std::str::from_utf8(head).map_err(|_| ProtocolError::InvalidUtf8)?;
    let units = s.encode_utf16().count();
    if units > max_chars {
        return Err(ProtocolError::StringTooLong {
            len: units,
            max: max_chars,
        });
    }
    *buf = tail;
    Ok(s.to_owned())
}

impl Encode for str {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        encode_string(self, buf);
    }
}

impl Encode for String {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        encode_string(self, buf);
    }
}

impl Decode for String {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        decode_string_with_max(buf, 32767)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct BoundedString<const N: usize>(String);

impl<const N: usize> BoundedString<N> {
    pub fn new(s: impl Into<String>) -> Result<Self, ProtocolError> {
        let s = s.into();
        let units = s.encode_utf16().count();
        if units > N || s.len() > N * 3 {
            return Err(ProtocolError::StringTooLong {
                len: units,
                max: N,
            });
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl<const N: usize> Encode for BoundedString<N> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        encode_string(&self.0, buf);
    }
}

impl<const N: usize> Decode for BoundedString<N> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(Self(decode_string_with_max(buf, N)?))
    }
}
