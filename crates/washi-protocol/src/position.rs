use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use bytes::BufMut;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Position {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Position {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub const fn pack(self) -> i64 {
        (((self.x as i64) & 0x3FF_FFFF) << 38)
            | (((self.z as i64) & 0x3FF_FFFF) << 12)
            | ((self.y as i64) & 0xFFF)
    }

    pub const fn unpack(v: i64) -> Self {
        Self {
            x: (v >> 38) as i32,
            y: ((v << 52) >> 52) as i32,
            z: ((v << 26) >> 38) as i32,
        }
    }
}

impl Encode for Position {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_i64(self.pack());
    }
}

impl Decode for Position {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(Position::unpack(i64::decode(buf)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Angle(pub u8);

impl Angle {
    pub fn from_degrees(deg: f32) -> Self {
        Angle(((deg * 256.0 / 360.0).floor() as i32 & 0xFF) as u8)
    }

    pub fn to_degrees(self) -> f32 {
        self.0 as f32 * 360.0 / 256.0
    }
}

impl Encode for Angle {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        buf.put_u8(self.0);
    }
}

impl Decode for Angle {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Ok(Angle(u8::decode(buf)?))
    }
}
