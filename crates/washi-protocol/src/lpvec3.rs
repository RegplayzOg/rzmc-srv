use crate::error::ProtocolError;
use crate::prim::need;
use crate::traits::{Decode, Encode};
use crate::varint::VarInt;
use crate::vec3::Vec3d;
use bytes::BufMut;

const MAX_QUANTIZED: f64 = 32766.0;
const ABS_MIN: f64 = 3.051944088384301E-5;
const ABS_MAX: f64 = 1.7179869183E10;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LpVec3(pub Vec3d);

fn unpack(v: u64) -> f64 {
    ((v & 32767).min(32766) as f64) * 2.0 / MAX_QUANTIZED - 1.0
}

fn pack(v: f64) -> u64 {
    ((v * 0.5 + 0.5) * MAX_QUANTIZED).round() as u64
}

fn sanitize(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-ABS_MAX, ABS_MAX)
    }
}

impl Encode for LpVec3 {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        let x = sanitize(self.0.x);
        let y = sanitize(self.0.y);
        let z = sanitize(self.0.z);
        let max = x.abs().max(y.abs()).max(z.abs());
        if max < ABS_MIN {
            buf.put_u8(0);
            return;
        }
        let scale = max.ceil() as u64;
        let partial = scale & 3 != scale;
        let markers = if partial { (scale & 3) | 4 } else { scale };
        let s = scale as f64;
        let packed = markers | (pack(x / s) << 3) | (pack(y / s) << 18) | (pack(z / s) << 33);
        buf.put_u8(packed as u8);
        buf.put_u8((packed >> 8) as u8);
        buf.put_u32((packed >> 16) as u32);
        if partial {
            VarInt((scale >> 2) as i32).encode(buf);
        }
    }
}

impl Decode for LpVec3 {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let lowest = u8::decode(buf)?;
        if lowest == 0 {
            return Ok(LpVec3(Vec3d::default()));
        }
        need(buf, 5)?;
        let middle = u8::decode(buf)? as u64;
        let highest = bytes::Buf::get_u32(buf) as u64;
        let packed = (highest << 16) | (middle << 8) | lowest as u64;
        let mut scale = (lowest & 3) as u64;
        if lowest & 4 == 4 {
            scale |= (VarInt::decode(buf)?.0 as u32 as u64) << 2;
        }
        let s = scale as f64;
        Ok(LpVec3(Vec3d {
            x: unpack(packed >> 3) * s,
            y: unpack(packed >> 18) * s,
            z: unpack(packed >> 33) * s,
        }))
    }
}
