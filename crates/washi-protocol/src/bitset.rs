use crate::error::ProtocolError;
use crate::prim::need;
use crate::traits::{Decode, Encode};
use crate::varint::VarInt;
use bytes::{Buf, BufMut};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitSet(pub Vec<u64>);

impl BitSet {
    pub fn get(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|w| (w >> (i % 64)) & 1 == 1)
    }

    pub fn set(&mut self, i: usize, value: bool) {
        let w = i / 64;
        if w >= self.0.len() {
            if !value {
                return;
            }
            self.0.resize(w + 1, 0);
        }
        if value {
            self.0[w] |= 1 << (i % 64);
        } else {
            self.0[w] &= !(1 << (i % 64));
        }
    }
}

impl Encode for BitSet {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        let mut bytes: Vec<u8> = Vec::with_capacity(self.0.len() * 8);
        for w in &self.0 {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        VarInt(bytes.len() as i32).encode(buf);
        buf.put_slice(&bytes);
    }
}

impl Decode for BitSet {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let len = VarInt::decode(buf)?.0;
        if len < 0 {
            return Err(ProtocolError::LengthOutOfRange {
                len: len as i64,
                max: usize::MAX,
            });
        }
        let len = len as usize;
        need(buf, len)?;
        let mut out = vec![0u64; len.div_ceil(8)];
        for i in 0..len {
            out[i / 8] |= u64::from(buf.get_u8()) << (8 * (i % 8));
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        Ok(Self(out))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedBitSet<const N: usize>(Vec<u8>);

impl<const N: usize> Default for FixedBitSet<N> {
    fn default() -> Self {
        Self(vec![0; N.div_ceil(8)])
    }
}

impl<const N: usize> FixedBitSet<N> {
    pub fn get(&self, i: usize) -> bool {
        i < N && (self.0[i / 8] >> (i % 8)) & 1 == 1
    }

    pub fn set(&mut self, i: usize, value: bool) {
        assert!(i < N);
        if value {
            self.0[i / 8] |= 1 << (i % 8);
        } else {
            self.0[i / 8] &= !(1 << (i % 8));
        }
    }
}

impl<const N: usize> Encode for FixedBitSet<N> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_slice(&self.0);
    }
}

impl<const N: usize> Decode for FixedBitSet<N> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let n = N.div_ceil(8);
        need(buf, n)?;
        let mut bytes = buf[..n].to_vec();
        if !N.is_multiple_of(8) {
            bytes[n - 1] &= (1u8 << (N % 8)) - 1;
        }
        *buf = &buf[n..];
        Ok(Self(bytes))
    }
}
