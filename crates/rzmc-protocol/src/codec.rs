use bytes::Bytes;

pub const MAX_FRAME_LEN: usize = 2_097_151;
pub const MAX_UNCOMPRESSED_LEN: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPacket {
    pub id: i32,
    pub body: Bytes,
}

impl RawPacket {
    pub fn new(id: i32, body: impl Into<Bytes>) -> Self {
        Self {
            id,
            body: body.into(),
        }
    }
}

pub trait PacketTranslator: Send {
    fn serverbound(&mut self, packet: RawPacket, out: &mut Vec<RawPacket>);
    fn clientbound(&mut self, packet: RawPacket, out: &mut Vec<RawPacket>);
}
