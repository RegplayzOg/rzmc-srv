use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use bytes::{Buf, BufMut};

pub(crate) fn need(buf: &[u8], n: usize) -> Result<(), ProtocolError> {
    if buf.len() < n {
        Err(ProtocolError::UnexpectedEof)
    } else {
        Ok(())
    }
}

impl Encode for bool {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_u8(*self as u8);
    }
}

impl Decode for bool {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(u8::decode(buf)? != 0)
    }
}

macro_rules! num {
    ($t:ty, $n:expr, $put:ident, $get:ident) => {
        impl Encode for $t {
            fn encode<B: BufMut>(&self, buf: &mut B) {
                buf.$put(*self);
            }
        }
        impl Decode for $t {
            fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
                need(buf, $n)?;
                Ok(buf.$get())
            }
        }
    };
}

num!(u8, 1, put_u8, get_u8);
num!(i8, 1, put_i8, get_i8);
num!(i16, 2, put_i16, get_i16);
num!(u16, 2, put_u16, get_u16);
num!(i32, 4, put_i32, get_i32);
num!(i64, 8, put_i64, get_i64);
num!(f32, 4, put_f32, get_f32);
num!(f64, 8, put_f64, get_f64);

impl Encode for uuid::Uuid {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_slice(self.as_bytes());
    }
}

impl Decode for uuid::Uuid {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        need(buf, 16)?;
        let mut b = [0u8; 16];
        buf.copy_to_slice(&mut b);
        Ok(uuid::Uuid::from_bytes(b))
    }
}

impl Encode for () {
    fn encode<B: BufMut>(&self, _: &mut B) {}
}

impl Decode for () {
    fn decode(_: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(())
    }
}
