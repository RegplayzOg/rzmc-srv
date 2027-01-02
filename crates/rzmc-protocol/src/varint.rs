use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use bytes::BufMut;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VarInt(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VarLong(pub i64);

impl VarInt {
    pub const MAX_LEN: usize = 5;

    pub fn encoded_len(self) -> usize {
        let v = self.0 as u32;
        if v == 0 {
            1
        } else {
            (32 - v.leading_zeros() as usize).div_ceil(7)
        }
    }

    pub fn write_to_slice(self, out: &mut [u8]) -> usize {
        let mut v = self.0 as u32;
        let mut i = 0;
        while v >= 0x80 {
            out[i] = (v as u8) | 0x80;
            v >>= 7;
            i += 1;
        }
        out[i] = v as u8;
        i + 1
    }

    pub fn parse(data: &[u8]) -> Result<Option<(i32, usize)>, ProtocolError> {
        let mut value = 0u32;
        for i in 0..Self::MAX_LEN {
            let Some(&b) = data.get(i) else {
                return Ok(None);
            };
            value |= ((b & 0x7F) as u32) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(Some((value as i32, i + 1)));
            }
        }
        Err(ProtocolError::VarIntTooLong)
    }
}

impl VarLong {
    pub const MAX_LEN: usize = 10;

    pub fn encoded_len(self) -> usize {
        let v = self.0 as u64;
        if v == 0 {
            1
        } else {
            (64 - v.leading_zeros() as usize).div_ceil(7)
        }
    }
}

impl Encode for VarInt {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        let mut tmp = [0u8; 5];
        let n = self.write_to_slice(&mut tmp);
        buf.put_slice(&tmp[..n]);
    }
}

impl Decode for VarInt {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        match VarInt::parse(buf)? {
            Some((v, n)) => {
                *buf = &buf[n..];
                Ok(VarInt(v))
            }
            None => Err(ProtocolError::UnexpectedEof),
        }
    }
}

impl Encode for VarLong {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        let mut v = self.0 as u64;
        let mut tmp = [0u8; 10];
        let mut i = 0;
        while v >= 0x80 {
            tmp[i] = (v as u8) | 0x80;
            v >>= 7;
            i += 1;
        }
        tmp[i] = v as u8;
        buf.put_slice(&tmp[..i + 1]);
    }
}

impl Decode for VarLong {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let mut value = 0u64;
        for i in 0..Self::MAX_LEN {
            let Some(&b) = buf.get(i) else {
                return Err(ProtocolError::UnexpectedEof);
            };
            value |= ((b & 0x7F) as u64) << (7 * i);
            if b & 0x80 == 0 {
                *buf = &buf[i + 1..];
                return Ok(VarLong(value as i64));
            }
        }
        Err(ProtocolError::VarLongTooLong)
    }
}

impl From<i32> for VarInt {
    fn from(v: i32) -> Self {
        VarInt(v)
    }
}

impl From<i64> for VarLong {
    fn from(v: i64) -> Self {
        VarLong(v)
    }
}
