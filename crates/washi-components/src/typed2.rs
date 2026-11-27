use crate::codec::{err, list_items, list_of, read_varint, take, write_varint, CodecError, R};
use crate::reg;
use crate::schema::Schemas;
use washi_nbt::{Compound, Tag};

fn bp_ty(s: &Schemas) -> R<crate::schema::TyId> {
    s.names.get("block_predicate").copied().ok_or_else(|| CodecError("missing block_predicate".into()))
}

pub fn norm_adventure(s: &Schemas, tag: &Tag) -> R<Tag> {
    let bp = bp_ty(s)?;
    match tag {
        Tag::Compound(_) => crate::codec::norm(s, bp, tag),
        _ => {
            let items = list_items(tag).map_err(|_| CodecError("Not a map".into()))?;
            if items.is_empty() {
                return err("List must have contents");
            }
            let mut out = Vec::with_capacity(items.len());
            for it in &items {
                out.push(crate::codec::norm(s, bp, it)?);
            }
            if out.len() == 1 {
                return Ok(out.pop().unwrap());
            }
            Ok(list_of(out))
        }
    }
}

pub fn net_write_adventure(s: &Schemas, tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let bp = bp_ty(s)?;
    match tag {
        Tag::Compound(_) => {
            write_varint(out, 1);
            crate::codec::net_write(s, bp, tag, out)
        }
        _ => {
            let items = list_items(tag)?;
            write_varint(out, items.len() as i32);
            for it in &items {
                crate::codec::net_write(s, bp, it, out)?;
            }
            Ok(())
        }
    }
}

pub fn net_read_adventure(s: &Schemas, buf: &mut &[u8]) -> R<Tag> {
    let bp = bp_ty(s)?;
    let n = read_varint(buf)?;
    if n < 0 {
        return err("negative size");
    }
    let mut v = Vec::new();
    for _ in 0..n {
        v.push(crate::codec::net_read(s, bp, buf)?);
    }
    if v.len() == 1 {
        return Ok(v.pop().unwrap());
    }
    Ok(list_of(v))
}

pub fn norm_debug_stick(tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut entries: Vec<(String, String)> = Vec::new();
    for (k, v) in c.iter() {
        let Some(id) = reg::parse_identifier(k) else {
            return err("invalid block id");
        };
        let Some(block) = washi_data::latest::blocks::block_by_name(&id) else {
            return err(format!("unknown block {id}"));
        };
        let Tag::String(prop) = v else {
            return err("expected a string");
        };
        if !block.properties.iter().any(|p| p.name == prop) {
            return err(format!("No property on {id} with name: {prop}"));
        }
        entries.push((id, prop.clone()));
    }
    entries.sort();
    let mut out = Compound::with_capacity(entries.len());
    for (k, v) in entries {
        out.insert(k, Tag::String(v));
    }
    Ok(Tag::Compound(out))
}

pub fn net_write_debug_stick(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    write_varint(out, c.len() as i32);
    for (k, v) in c.iter() {
        let Some(id) = reg::id_of("minecraft:block", k) else {
            return err("unknown block");
        };
        write_varint(out, id as i32);
        let Tag::String(p) = v else {
            return err("expected a string");
        };
        crate::codec::write_string(out, p);
    }
    Ok(())
}

pub fn net_read_debug_stick(buf: &mut &[u8]) -> R<Tag> {
    let n = read_varint(buf)?;
    if n < 0 {
        return err("negative size");
    }
    let mut entries: Vec<(String, String)> = Vec::new();
    for _ in 0..n {
        let id = read_varint(buf)?;
        let Some(name) = (if id >= 0 { reg::name_of("minecraft:block", id as u32) } else { None }) else {
            return err("unknown block id");
        };
        let p = crate::codec::read_string(buf, 32767)?;
        entries.push((name.to_owned(), p));
    }
    entries.sort();
    let mut out = Compound::with_capacity(entries.len());
    for (k, v) in entries {
        out.insert(k, Tag::String(v));
    }
    Ok(Tag::Compound(out))
}

pub fn norm_bounds(tag: &Tag) -> R<Tag> {
    match tag {
        Tag::Compound(c) => {
            let get = |k: &str| -> R<Option<i32>> {
                match c.get(k) {
                    None => Ok(None),
                    Some(t) => match crate::codec::num_of(t) {
                        Some(n) => Ok(Some(n.to_i32())),
                        None => err("expected a number"),
                    },
                }
            };
            let min = get("min")?;
            let max = get("max")?;
            if let (Some(a), Some(b)) = (min, max) {
                if a > b {
                    return err("Min bound is bigger than max");
                }
                if a == b {
                    return Ok(Tag::Int(a));
                }
            }
            let mut out = Compound::new();
            if let Some(a) = min {
                out.insert("min", Tag::Int(a));
            }
            if let Some(b) = max {
                out.insert("max", Tag::Int(b));
            }
            Ok(Tag::Compound(out))
        }
        _ => match crate::codec::num_of(tag) {
            Some(n) => Ok(Tag::Int(n.to_i32())),
            None => err("expected a number or a map"),
        },
    }
}

pub fn net_write_bounds(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let (min, max) = match tag {
        Tag::Int(v) => (Some(*v), Some(*v)),
        Tag::Compound(c) => (c.get_int("min"), c.get_int("max")),
        _ => return err("bad bounds"),
    };
    for b in [min, max] {
        match b {
            Some(v) => {
                out.push(1);
                write_varint(out, v);
            }
            None => out.push(0),
        }
    }
    Ok(())
}

pub fn net_read_bounds(buf: &mut &[u8]) -> R<Tag> {
    let mut b = [None, None];
    for slot in b.iter_mut() {
        if take(buf, 1)?[0] != 0 {
            *slot = Some(read_varint(buf)?);
        }
    }
    if let (Some(x), Some(y)) = (b[0], b[1]) {
        if x == y {
            return Ok(Tag::Int(x));
        }
    }
    let mut out = Compound::new();
    if let Some(x) = b[0] {
        out.insert("min", Tag::Int(x));
    }
    if let Some(y) = b[1] {
        out.insert("max", Tag::Int(y));
    }
    Ok(Tag::Compound(out))
}

pub fn norm_snbt(tag: &Tag) -> R<Tag> {
    let c = match tag {
        Tag::Compound(_) => tag.clone(),
        Tag::String(v) => match crate::snbt::parse(v) {
            Some(t @ Tag::Compound(_)) => t,
            _ => return err("invalid snbt compound"),
        },
        _ => return err("expected a compound or snbt string"),
    };
    Ok(Tag::String(crate::snbt_out::to_snbt(&c)))
}

pub fn net_write_snbt(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::String(v) = tag else {
        return err("expected an snbt string");
    };
    match crate::snbt::parse(v) {
        Some(t @ Tag::Compound(_)) => washi_nbt::write_network(out, &t).map_err(|e| CodecError(e.to_string())),
        _ => err("invalid snbt compound"),
    }
}

pub fn net_read_snbt(buf: &mut &[u8]) -> R<Tag> {
    let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
    match t {
        Tag::Compound(_) => Ok(Tag::String(crate::snbt_out::to_snbt(&t))),
        _ => err("expected a compound"),
    }
}

fn valid_player_name(s: &str) -> bool {
    s.chars().count() <= 16 && s.chars().all(|c| (c as u32) > 32 && (c as u32) < 127)
}

fn norm_uuid(t: &Tag) -> R<Tag> {
    match t {
        Tag::IntArray(a) if a.len() == 4 => Ok(t.clone()),
        Tag::List(l) => {
            let mut v = Vec::new();
            for e in l.iter() {
                match crate::codec::num_of(e) {
                    Some(n) => v.push(n.to_i32()),
                    None => return err("expected a number"),
                }
            }
            if v.len() != 4 {
                return err("expected four ints");
            }
            Ok(Tag::IntArray(v))
        }
        _ => err("expected an int array"),
    }
}

fn norm_properties(t: &Tag) -> R<Vec<(String, String, Option<String>)>> {
    let mut out = Vec::new();
    match t {
        Tag::Compound(c) => {
            for (k, v) in c.iter() {
                let items = list_items(v)?;
                for it in &items {
                    let Tag::String(val) = it else {
                        return err("expected a string");
                    };
                    out.push((k.to_owned(), val.clone(), None));
                }
            }
        }
        _ => {
            let items = list_items(t)?;
            for it in &items {
                let Tag::Compound(c) = it else {
                    return err("expected a compound");
                };
                let (Some(Tag::String(n)), Some(Tag::String(v))) = (c.get("name"), c.get("value")) else {
                    return err("property needs name and value");
                };
                let sig = match c.get("signature") {
                    None => None,
                    Some(Tag::String(s)) => Some(s.clone()),
                    Some(_) => return err("signature must be a string"),
                };
                out.push((n.clone(), v.clone(), sig));
            }
        }
    }
    Ok(out)
}

pub fn norm_profile(tag: &Tag) -> R<Tag> {
    match tag {
        Tag::String(s) => {
            if !valid_player_name(s) {
                return err("invalid player name");
            }
            let mut c = Compound::new();
            c.insert("name", Tag::String(s.clone()));
            Ok(Tag::Compound(c))
        }
        Tag::Compound(c) => {
            let mut out = Compound::new();
            if let Some(n) = c.get("name") {
                let Tag::String(s) = n else {
                    return err("name must be a string");
                };
                if !valid_player_name(s) {
                    return err("invalid player name");
                }
                out.insert("name", n.clone());
            }
            if let Some(i) = c.get("id") {
                out.insert("id", norm_uuid(i)?);
            }
            if let Some(p) = c.get("properties") {
                let props = norm_properties(p)?;
                if !props.is_empty() {
                    let mut l = Vec::new();
                    for (n, v, sig) in props {
                        let mut pc = Compound::new();
                        pc.insert("name", Tag::String(n));
                        pc.insert("value", Tag::String(v));
                        if let Some(sg) = sig {
                            pc.insert("signature", Tag::String(sg));
                        }
                        l.push(Tag::Compound(pc));
                    }
                    out.insert("properties", list_of(l));
                }
            }
            for k in ["texture", "cape", "elytra"] {
                if let Some(v) = c.get(k) {
                    let Tag::String(s) = v else {
                        return err("expected a string");
                    };
                    let Some(id) = reg::parse_identifier(s) else {
                        return err("invalid identifier");
                    };
                    out.insert(k, Tag::String(id));
                }
            }
            if let Some(m) = c.get("model") {
                match m {
                    Tag::String(s) if s == "slim" || s == "wide" => {
                        out.insert("model", m.clone());
                    }
                    _ => return err("invalid model"),
                }
            }
            Ok(Tag::Compound(out))
        }
        _ => err("expected a string or a compound"),
    }
}

pub fn net_write_profile(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a compound");
    };
    let name = c.get_string("name");
    let id = match c.get("id") {
        Some(Tag::IntArray(a)) if a.len() == 4 => Some(a.clone()),
        _ => None,
    };
    let props = match c.get("properties") {
        Some(p) => norm_properties(p)?,
        None => Vec::new(),
    };
    let write_props = |out: &mut Vec<u8>| {
        write_varint(out, props.len() as i32);
        for (n, v, sig) in &props {
            crate::codec::write_string(out, n);
            crate::codec::write_string(out, v);
            match sig {
                Some(s) => {
                    out.push(1);
                    crate::codec::write_string(out, s);
                }
                None => out.push(0),
            }
        }
    };
    match (name, &id) {
        (Some(n), Some(i)) => {
            out.push(1);
            for x in i {
                out.extend_from_slice(&x.to_be_bytes());
            }
            crate::codec::write_string(out, n);
            write_props(out);
        }
        _ => {
            out.push(0);
            match name {
                Some(n) => {
                    out.push(1);
                    crate::codec::write_string(out, n);
                }
                None => out.push(0),
            }
            match &id {
                Some(i) => {
                    out.push(1);
                    for x in i {
                        out.extend_from_slice(&x.to_be_bytes());
                    }
                }
                None => out.push(0),
            }
            write_props(out);
        }
    }
    for k in ["texture", "cape", "elytra"] {
        match c.get_string(k) {
            Some(s) => {
                out.push(1);
                crate::codec::write_string(out, s);
            }
            None => out.push(0),
        }
    }
    match c.get_string("model") {
        Some("wide") => {
            out.push(1);
            write_varint(out, 0);
        }
        Some(_) => {
            out.push(1);
            write_varint(out, 1);
        }
        None => out.push(0),
    }
    Ok(())
}

fn read_uuid(buf: &mut &[u8]) -> R<Tag> {
    let mut v = Vec::new();
    for _ in 0..4 {
        v.push(i32::from_be_bytes(take(buf, 4)?.try_into().unwrap()));
    }
    Ok(Tag::IntArray(v))
}

fn read_props(buf: &mut &[u8]) -> R<Option<Tag>> {
    let n = read_varint(buf)?;
    if !(0..=16).contains(&n) {
        return err("too many properties");
    }
    let mut l = Vec::new();
    for _ in 0..n {
        let name = crate::codec::read_string(buf, 64)?;
        let value = crate::codec::read_string(buf, 32767)?;
        let mut pc = Compound::new();
        pc.insert("name", Tag::String(name));
        pc.insert("value", Tag::String(value));
        if take(buf, 1)?[0] != 0 {
            pc.insert("signature", Tag::String(crate::codec::read_string(buf, 1024)?));
        }
        l.push(Tag::Compound(pc));
    }
    if l.is_empty() {
        Ok(None)
    } else {
        Ok(Some(list_of(l)))
    }
}

pub fn net_read_profile(buf: &mut &[u8]) -> R<Tag> {
    let mut out = Compound::new();
    if take(buf, 1)?[0] != 0 {
        let id = read_uuid(buf)?;
        let name = crate::codec::read_string(buf, 16)?;
        out.insert("name", Tag::String(name));
        out.insert("id", id);
        if let Some(p) = read_props(buf)? {
            out.insert("properties", p);
        }
    } else {
        if take(buf, 1)?[0] != 0 {
            out.insert("name", Tag::String(crate::codec::read_string(buf, 16)?));
        }
        if take(buf, 1)?[0] != 0 {
            out.insert("id", read_uuid(buf)?);
        }
        if let Some(p) = read_props(buf)? {
            out.insert("properties", p);
        }
    }
    for k in ["texture", "cape", "elytra"] {
        if take(buf, 1)?[0] != 0 {
            let s = crate::codec::read_string(buf, 32767)?;
            let Some(id) = reg::parse_identifier(&s) else {
                return err("invalid identifier");
            };
            out.insert(k, Tag::String(id));
        }
    }
    if take(buf, 1)?[0] != 0 {
        match read_varint(buf)? {
            0 => out.insert("model", Tag::String("wide".into())),
            1 => out.insert("model", Tag::String("slim".into())),
            _ => return err("invalid model id"),
        };
    }
    Ok(Tag::Compound(out))
}
