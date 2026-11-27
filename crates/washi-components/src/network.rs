use crate::codec::{err, CodecError, R};
use crate::comps;
use crate::patch::ComponentPatch;
use crate::stack::ItemStack;
use bytes::BufMut;
use washi_protocol::{Decode, Encode, ProtocolError, VarInt};

pub const MAX_PATCH_ENTRIES: i32 = 4096;

pub fn patch_to_bytes(patch: &ComponentPatch) -> Vec<u8> {
    let mut added: Vec<Vec<u8>> = Vec::new();
    let mut removed: Vec<u16> = Vec::new();
    for e in patch.entries() {
        match &e.value {
            Some(v) => {
                let mut b = Vec::new();
                crate::codec::write_varint(&mut b, e.component as i32);
                if comps::net_write(e.component, v, &mut b).is_ok() {
                    added.push(b);
                }
            }
            None => removed.push(e.component),
        }
    }
    let mut out = Vec::new();
    crate::codec::write_varint(&mut out, added.len() as i32);
    crate::codec::write_varint(&mut out, removed.len() as i32);
    for b in added {
        out.extend_from_slice(&b);
    }
    for id in removed {
        crate::codec::write_varint(&mut out, id as i32);
    }
    out
}

pub fn encode_patch<B: BufMut>(patch: &ComponentPatch, buf: &mut B) {
    if patch.is_empty() {
        buf.put_u8(0);
        buf.put_u8(0);
        return;
    }
    buf.put_slice(&patch_to_bytes(patch));
}

pub fn read_patch(buf: &mut &[u8]) -> R<ComponentPatch> {
    let added = crate::codec::read_varint(buf)?;
    let removed = crate::codec::read_varint(buf)?;
    if !(0..=MAX_PATCH_ENTRIES).contains(&added) || !(0..=MAX_PATCH_ENTRIES).contains(&removed) {
        return err("patch size out of range");
    }
    let mut patch = ComponentPatch::new();
    for _ in 0..added {
        let id = crate::codec::read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        let v = comps::net_read(id as u16, buf)?;
        patch.put(id as u16, Some(v));
    }
    for _ in 0..removed {
        let id = crate::codec::read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        patch.put(id as u16, None);
    }
    Ok(patch)
}

pub fn decode_patch(buf: &mut &[u8]) -> Result<ComponentPatch, ProtocolError> {
    read_patch(buf).map_err(|e| {
        let _: &CodecError = &e;
        ProtocolError::InvalidData("invalid component patch")
    })
}

impl Encode for ItemStack {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        if self.is_empty() {
            VarInt(0).encode(buf);
            return;
        }
        VarInt(self.count()).encode(buf);
        VarInt(self.item() as i32).encode(buf);
        encode_patch(self.patch(), buf);
    }
}

impl Decode for ItemStack {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let count = VarInt::decode(buf)?.0;
        if count <= 0 {
            return Ok(ItemStack::empty());
        }
        let item = VarInt::decode(buf)?.0;
        if item < 0 || washi_data::latest::registries::name_of("minecraft:item", item as u32).is_none() {
            return Err(ProtocolError::InvalidData("unknown item id"));
        }
        let patch = decode_patch(buf)?;
        Ok(ItemStack::with_patch_normalised(item as u32, count, patch))
    }
}

pub fn patch_to_bytes_delimited(patch: &ComponentPatch) -> Vec<u8> {
    let mut added: Vec<Vec<u8>> = Vec::new();
    let mut removed: Vec<u16> = Vec::new();
    for e in patch.entries() {
        match &e.value {
            Some(v) => {
                let mut body = Vec::new();
                if comps::net_write(e.component, v, &mut body).is_ok() {
                    let mut b = Vec::new();
                    crate::codec::write_varint(&mut b, e.component as i32);
                    crate::codec::write_varint(&mut b, body.len() as i32);
                    b.extend_from_slice(&body);
                    added.push(b);
                }
            }
            None => removed.push(e.component),
        }
    }
    let mut out = Vec::new();
    crate::codec::write_varint(&mut out, added.len() as i32);
    crate::codec::write_varint(&mut out, removed.len() as i32);
    for b in added {
        out.extend_from_slice(&b);
    }
    for id in removed {
        crate::codec::write_varint(&mut out, id as i32);
    }
    out
}

pub fn read_patch_delimited(buf: &mut &[u8]) -> R<ComponentPatch> {
    let added = crate::codec::read_varint(buf)?;
    let removed = crate::codec::read_varint(buf)?;
    if !(0..=MAX_PATCH_ENTRIES).contains(&added) || !(0..=MAX_PATCH_ENTRIES).contains(&removed) {
        return err("patch size out of range");
    }
    let mut patch = ComponentPatch::new();
    for _ in 0..added {
        let id = crate::codec::read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        let len = crate::codec::read_varint(buf)?;
        if len < 0 {
            return err("negative length");
        }
        let body = crate::codec::take(buf, len as usize)?;
        let mut sl: &[u8] = body;
        let v = comps::net_read(id as u16, &mut sl)?;
        if !sl.is_empty() {
            return err("component payload not fully consumed");
        }
        patch.put(id as u16, Some(v));
    }
    for _ in 0..removed {
        let id = crate::codec::read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        patch.put(id as u16, None);
    }
    Ok(patch)
}

impl ItemStack {
    pub fn encode_untrusted(&self, out: &mut Vec<u8>) {
        if self.is_empty() {
            out.push(0);
            return;
        }
        crate::codec::write_varint(out, self.count());
        crate::codec::write_varint(out, self.item() as i32);
        out.extend_from_slice(&patch_to_bytes_delimited(self.patch()));
    }

    pub fn decode_untrusted(buf: &mut &[u8]) -> Result<ItemStack, ProtocolError> {
        let bad = |_: CodecError| ProtocolError::InvalidData("invalid untrusted item stack");
        let count = crate::codec::read_varint(buf).map_err(bad)?;
        if count <= 0 {
            return Ok(ItemStack::empty());
        }
        let item = crate::codec::read_varint(buf).map_err(bad)?;
        if item < 0 || washi_data::latest::registries::name_of("minecraft:item", item as u32).is_none() {
            return Err(ProtocolError::InvalidData("unknown item id"));
        }
        let patch = read_patch_delimited(buf).map_err(bad)?;
        Ok(ItemStack::with_patch_normalised(item as u32, count, patch))
    }
}
