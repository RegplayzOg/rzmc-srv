use crate::codec::RawPacket;
use crate::error::ProtocolError;
use crate::traits::{Decode, Encode, decode_exact};
use bytes::BytesMut;

pub trait Packet: Encode + Decode {
    const NAME: &'static str;
}

#[derive(Debug, Default)]
pub struct PacketBuffer {
    buf: BytesMut,
}

impl PacketBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn encode<P: Packet>(&mut self, id: i32, packet: &P) -> RawPacket {
        self.encode_body(id, packet)
    }

    pub fn encode_body<E: Encode>(&mut self, id: i32, body: &E) -> RawPacket {
        self.buf.reserve(256);
        body.encode(&mut self.buf);
        RawPacket {
            id,
            body: self.buf.split().freeze(),
        }
    }
}

impl RawPacket {
    pub fn decode_body<P: Packet>(&self) -> Result<P, ProtocolError> {
        decode_exact(&self.body)
    }
}
