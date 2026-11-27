use crate::codec::{self, err, CodecError, R};
use crate::component;
use crate::schema::schemas;
use washi_nbt::Tag;

pub fn id_of(name: &str) -> Option<u16> {
    component::id_of(name)
}

pub fn norm(id: u16, tag: &Tag) -> R<Tag> {
    let s = schemas();
    match s.comp(id) {
        Some(def) => codec::norm(s, def.ty, tag),
        None => err(format!("no schema for component {id}")),
    }
}

pub fn net_write(id: u16, tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let s = schemas();
    match s.comp(id) {
        Some(def) => {
            if def.net_nbt {
                washi_nbt::write_network(out, tag).map_err(|e| CodecError(e.to_string()))
            } else {
                codec::net_write(s, def.ty, tag, out)
            }
        }
        None => err(format!("no schema for component {id}")),
    }
}

pub fn net_read(id: u16, buf: &mut &[u8]) -> R<Tag> {
    let s = schemas();
    match s.comp(id) {
        Some(def) => {
            if def.net_nbt {
                let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
                codec::norm(s, def.ty, &t)
            } else {
                codec::net_read(s, def.ty, buf)
            }
        }
        None => err(format!("no schema for component {id}")),
    }
}

pub fn net_bytes(id: u16, tag: &Tag) -> R<Vec<u8>> {
    let mut v = Vec::new();
    net_write(id, tag, &mut v)?;
    Ok(v)
}
