use crate::error::ProtocolError;
use bytes::BufMut;

pub trait Encode {
    fn encode<B: BufMut>(&self, buf: &mut B);
}

pub trait Decode: Sized {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError>;
}

pub fn decode_exact<T: Decode>(mut data: &[u8]) -> Result<T, ProtocolError> {
    let value = T::decode(&mut data)?;
    if data.is_empty() {
        Ok(value)
    } else {
        Err(ProtocolError::TrailingBytes(data.len()))
    }
}

impl<T: Encode + ?Sized> Encode for &T {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        (**self).encode(buf)
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        match self {
            Some(v) => {
                buf.put_u8(1);
                v.encode(buf);
            }
            None => buf.put_u8(0),
        }
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        if bool::decode(buf)? {
            Ok(Some(T::decode(buf)?))
        } else {
            Ok(None)
        }
    }
}
