use crate::error::ProtocolError;
use crate::traits::{Decode, Encode};
use bytes::BufMut;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

macro_rules! vec3 {
    ($t:ident, $f:ty) => {
        impl $t {
            pub const fn new(x: $f, y: $f, z: $f) -> Self {
                Self { x, y, z }
            }
        }
        impl Encode for $t {
            fn encode<B: BufMut>(&self, buf: &mut B) {
                self.x.encode(buf);
                self.y.encode(buf);
                self.z.encode(buf);
            }
        }
        impl Decode for $t {
            fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
                Ok(Self {
                    x: <$f>::decode(buf)?,
                    y: <$f>::decode(buf)?,
                    z: <$f>::decode(buf)?,
                })
            }
        }
    };
}

vec3!(Vec3d, f64);
vec3!(Vec3f, f32);
