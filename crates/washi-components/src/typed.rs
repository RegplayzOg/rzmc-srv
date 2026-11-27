use crate::codec::{err, list_items, list_of, read_varint, take, write_varint, CodecError, R};
use crate::custom::{net_read_patch, net_write_patch};
use crate::reg;
use crate::schema::Schemas;
use washi_nbt::{Compound, Tag};

pub fn norm_typed(tag: &Tag, registry: &str) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a compound");
    };
    let Some(Tag::String(id)) = c.get("id") else {
        return err("missing id");
    };
    let Some(id) = reg::parse_identifier(id) else {
        return err("invalid id");
    };
    if reg::id_of(registry, &id).is_none() {
        return err(format!("unknown registry entry {id}"));
    }
    let mut out = Compound::new();
    out.insert("id", Tag::String(id));
    for (k, v) in c.iter() {
        if k != "id" {
            out.insert(k.to_owned(), v.clone());
        }
    }
    Ok(Tag::Compound(out))
}

pub fn net_write_typed(tag: &Tag, registry: &str, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a compound");
    };
    let Some(Tag::String(id)) = c.get("id") else {
        return err("missing id");
    };
    let Some(n) = reg::id_of(registry, id) else {
        return err("unknown registry entry");
    };
    write_varint(out, n as i32);
    let mut rest = Compound::new();
    for (k, v) in c.iter() {
        if k != "id" {
            rest.insert(k.to_owned(), v.clone());
        }
    }
    washi_nbt::write_network(out, &Tag::Compound(rest)).map_err(|e| CodecError(e.to_string()))
}

pub fn net_read_typed(buf: &mut &[u8], registry: &str) -> R<Tag> {
    let n = read_varint(buf)?;
    let Some(name) = (if n >= 0 { reg::name_of(registry, n as u32) } else { None }) else {
        return err("unknown registry id");
    };
    let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
    let Tag::Compound(c) = t else {
        return err("expected a compound");
    };
    let mut out = Compound::new();
    out.insert("id", Tag::String(name.to_owned()));
    for (k, v) in c.iter() {
        if k != "id" {
            out.insert(k.to_owned(), v.clone());
        }
    }
    Ok(Tag::Compound(out))
}

pub fn norm_global_pos(tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a compound");
    };
    let Some(Tag::String(d)) = c.get("dimension") else {
        return err("missing dimension");
    };
    let Some(dim) = reg::parse_identifier(d) else {
        return err("invalid dimension");
    };
    let Some(pos) = c.get("pos") else {
        return err("missing pos");
    };
    let v: Vec<i32> = match pos {
        Tag::IntArray(a) => a.clone(),
        Tag::List(l) => {
            let mut v = Vec::new();
            for e in l.iter() {
                match crate::codec::num_of(e) {
                    Some(n) => v.push(n.to_i32()),
                    None => return err("expected a number"),
                }
            }
            v
        }
        _ => return err("expected an int array"),
    };
    if v.len() != 3 {
        return err("pos must have three elements");
    }
    let mut out = Compound::new();
    out.insert("dimension", Tag::String(dim));
    out.insert("pos", Tag::IntArray(v));
    Ok(Tag::Compound(out))
}

fn pack_pos(x: i32, y: i32, z: i32) -> i64 {
    (((x as i64) & 0x3FF_FFFF) << 38) | (((z as i64) & 0x3FF_FFFF) << 12) | ((y as i64) & 0xFFF)
}

fn unpack_pos(v: i64) -> (i32, i32, i32) {
    let x = (v >> 38) as i32;
    let y = ((v << 52) >> 52) as i32;
    let z = ((v << 26) >> 38) as i32;
    (x, y, z)
}

pub fn net_write_global_pos(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a compound");
    };
    let (Some(Tag::String(d)), Some(Tag::IntArray(p))) = (c.get("dimension"), c.get("pos")) else {
        return err("bad global pos");
    };
    if p.len() != 3 {
        return err("pos must have three elements");
    }
    crate::codec::write_string(out, d);
    out.extend_from_slice(&pack_pos(p[0], p[1], p[2]).to_be_bytes());
    Ok(())
}

pub fn net_read_global_pos(buf: &mut &[u8]) -> R<Tag> {
    let d = crate::codec::read_string(buf, 32767)?;
    let Some(dim) = reg::parse_identifier(&d) else {
        return err("invalid dimension");
    };
    let v = i64::from_be_bytes(take(buf, 8)?.try_into().unwrap());
    let (x, y, z) = unpack_pos(v);
    let mut out = Compound::new();
    out.insert("dimension", Tag::String(dim));
    out.insert("pos", Tag::IntArray(vec![x, y, z]));
    Ok(Tag::Compound(out))
}

pub fn norm_container(s: &Schemas, tag: &Tag) -> R<Tag> {
    let ety = s.names.get("container_entry").copied().ok_or_else(|| CodecError("missing container_entry".into()))?;
    let items = list_items(tag)?;
    let mut slots: Vec<(i32, Tag)> = Vec::new();
    for it in &items {
        let n = crate::codec::norm(s, ety, it)?;
        let Tag::Compound(c) = &n else {
            return err("bad container entry");
        };
        let slot = c.get_int("slot").unwrap_or(0);
        let item = c.get("item").cloned().unwrap_or(Tag::Compound(Compound::new()));
        if let Some(e) = slots.iter_mut().find(|e| e.0 == slot) {
            e.1 = item;
        } else {
            slots.push((slot, item));
        }
    }
    if slots.len() > 256 {
        return err("too many slots");
    }
    slots.sort_by_key(|e| e.0);
    let mut out = Vec::with_capacity(slots.len());
    for (slot, item) in slots {
        let mut c = Compound::new();
        c.insert("slot", Tag::Int(slot));
        c.insert("item", item);
        out.push(Tag::Compound(c));
    }
    Ok(list_of(out))
}

pub fn net_write_container(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let items = list_items(tag)?;
    let mut size = 0usize;
    for it in &items {
        if let Tag::Compound(c) = it {
            size = size.max(c.get_int("slot").unwrap_or(0) as usize + 1);
        }
    }
    write_varint(out, size as i32);
    for i in 0..size {
        let mut found = None;
        for it in &items {
            if let Tag::Compound(c) = it {
                if c.get_int("slot") == Some(i as i32) {
                    found = c.get_compound("item");
                }
            }
        }
        match found {
            None => out.push(0),
            Some(t) => {
                out.push(1);
                write_template(t, out)?;
            }
        }
    }
    Ok(())
}

pub fn write_template(t: &Compound, out: &mut Vec<u8>) -> R<()> {
    let Some(Tag::String(id)) = t.get("id") else {
        return err("missing id");
    };
    let Some(item) = reg::id_of("minecraft:item", id) else {
        return err("unknown item");
    };
    let count = t.get_int("count").unwrap_or(1);
    write_varint(out, item as i32);
    write_varint(out, count);
    match t.get("components") {
        Some(p) => net_write_patch(p, out),
        None => {
            write_varint(out, 0);
            write_varint(out, 0);
            Ok(())
        }
    }
}

pub fn net_read_container(buf: &mut &[u8]) -> R<Tag> {
    let n = read_varint(buf)?;
    if !(0..=256).contains(&n) {
        return err("container too large");
    }
    let mut out = Vec::new();
    for i in 0..n {
        if take(buf, 1)?[0] == 0 {
            continue;
        }
        let item = read_varint(buf)?;
        let count = read_varint(buf)?;
        if count < 1 {
            return err("invalid count");
        }
        let Some(name) = (if item >= 0 { reg::name_of("minecraft:item", item as u32) } else { None }) else {
            return err("unknown item id");
        };
        let patch = net_read_patch(buf)?;
        let mut t = Compound::new();
        t.insert("id", Tag::String(name.to_owned()));
        if count != 1 {
            t.insert("count", Tag::Int(count));
        }
        if let Tag::Compound(pc) = &patch {
            if !pc.is_empty() {
                t.insert("components", patch.clone());
            }
        }
        let mut c = Compound::new();
        c.insert("slot", Tag::Int(i));
        c.insert("item", Tag::Compound(t));
        out.push(Tag::Compound(c));
    }
    Ok(list_of(out))
}
