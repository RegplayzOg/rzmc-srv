use crate::codec::{err, list_items, norm, R};
use crate::comps;
use crate::schema::{Custom, FieldMode, Schemas, Ty, TyId};
use washi_nbt::Tag;

const TAG_EMPTY: u8 = 1;
const TAG_MAP_START: u8 = 2;
const TAG_MAP_END: u8 = 3;
const TAG_LIST_START: u8 = 4;
const TAG_LIST_END: u8 = 5;
const TAG_BYTE: u8 = 6;
const TAG_SHORT: u8 = 7;
const TAG_INT: u8 = 8;
const TAG_LONG: u8 = 9;
const TAG_FLOAT: u8 = 10;
const TAG_DOUBLE: u8 = 11;
const TAG_STRING: u8 = 12;
const TAG_BOOLEAN: u8 = 13;
const TAG_BYTE_ARRAY_START: u8 = 14;
const TAG_BYTE_ARRAY_END: u8 = 15;
const TAG_INT_ARRAY_START: u8 = 16;
const TAG_INT_ARRAY_END: u8 = 17;
const TAG_LONG_ARRAY_START: u8 = 18;
const TAG_LONG_ARRAY_END: u8 = 19;

fn table() -> &'static [u32; 256] {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0x82F6_3B78 } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

pub fn crc32c(data: &[u8]) -> u32 {
    let t = table();
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

fn h(buf: &[u8]) -> u32 {
    crc32c(buf)
}

pub fn h_byte(v: i8) -> u32 {
    h(&[TAG_BYTE, v as u8])
}

pub fn h_short(v: i16) -> u32 {
    let mut b = vec![TAG_SHORT];
    b.extend_from_slice(&v.to_le_bytes());
    h(&b)
}

pub fn h_int(v: i32) -> u32 {
    let mut b = vec![TAG_INT];
    b.extend_from_slice(&v.to_le_bytes());
    h(&b)
}

pub fn h_long(v: i64) -> u32 {
    let mut b = vec![TAG_LONG];
    b.extend_from_slice(&v.to_le_bytes());
    h(&b)
}

pub fn h_float(v: f32) -> u32 {
    let mut b = vec![TAG_FLOAT];
    let v = if v == 0.0 { 0.0 } else { v };
    b.extend_from_slice(&v.to_bits().to_le_bytes());
    h(&b)
}

pub fn h_double(v: f64) -> u32 {
    let mut b = vec![TAG_DOUBLE];
    let v = if v == 0.0 { 0.0 } else { v };
    b.extend_from_slice(&v.to_bits().to_le_bytes());
    h(&b)
}

pub fn h_bool(v: bool) -> u32 {
    h(&[TAG_BOOLEAN, v as u8])
}

pub fn h_string(s: &str) -> u32 {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut b = vec![TAG_STRING];
    b.extend_from_slice(&(units.len() as i32).to_le_bytes());
    for u in units {
        b.extend_from_slice(&u.to_le_bytes());
    }
    h(&b)
}

pub fn h_empty() -> u32 {
    h(&[TAG_EMPTY])
}

pub fn h_list(items: &[u32]) -> u32 {
    let mut b = vec![TAG_LIST_START];
    for i in items {
        b.extend_from_slice(&i.to_le_bytes());
    }
    b.push(TAG_LIST_END);
    h(&b)
}

pub fn h_map(entries: &mut Vec<(u32, u32)>) -> u32 {
    entries.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut b = vec![TAG_MAP_START];
    for (k, v) in entries.iter() {
        b.extend_from_slice(&k.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.push(TAG_MAP_END);
    h(&b)
}

pub fn h_byte_array(a: &[i8]) -> u32 {
    let mut b = vec![TAG_BYTE_ARRAY_START];
    b.extend(a.iter().map(|x| *x as u8));
    b.push(TAG_BYTE_ARRAY_END);
    h(&b)
}

pub fn h_int_array(a: &[i32]) -> u32 {
    let mut b = vec![TAG_INT_ARRAY_START];
    for x in a {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.push(TAG_INT_ARRAY_END);
    h(&b)
}

pub fn h_long_array(a: &[i64]) -> u32 {
    let mut b = vec![TAG_LONG_ARRAY_START];
    for x in a {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.push(TAG_LONG_ARRAY_END);
    h(&b)
}

pub fn hash_tag(t: &Tag) -> u32 {
    match t {
        Tag::Byte(v) => h_byte(*v),
        Tag::Short(v) => h_short(*v),
        Tag::Int(v) => h_int(*v),
        Tag::Long(v) => h_long(*v),
        Tag::Float(v) => h_float(*v),
        Tag::Double(v) => h_double(*v),
        Tag::String(v) => h_string(v),
        Tag::ByteArray(a) => h_byte_array(a),
        Tag::IntArray(a) => h_int_array(a),
        Tag::LongArray(a) => h_long_array(a),
        Tag::List(_) => {
            let items = list_items(t).unwrap_or_default();
            let v: Vec<u32> = items.iter().map(hash_tag).collect();
            h_list(&v)
        }
        Tag::Compound(c) => {
            let mut e: Vec<(u32, u32)> = c.iter().map(|(k, v)| (h_string(k), hash_tag(v))).collect();
            h_map(&mut e)
        }
    }
}

const STYLE_BOOLS: [&str; 6] = ["bold", "italic", "underlined", "strikethrough", "obfuscated", "interpret"];

fn hash_text(t: &Tag) -> u32 {
    match t {
        Tag::Compound(c) => {
            let mut e: Vec<(u32, u32)> = Vec::new();
            for (k, v) in c.iter() {
                let hv = match (k, v) {
                    (key, Tag::Byte(b)) if STYLE_BOOLS.contains(&key) => h_bool(*b != 0),
                    ("extra", Tag::List(l)) => {
                        let items: Vec<u32> = l.iter().map(hash_text).collect();
                        h_list(&items)
                    }
                    ("with", Tag::List(l)) => {
                        let items: Vec<u32> = l.iter().map(|x| match x {
                            Tag::Compound(_) | Tag::String(_) | Tag::List(_) => hash_text(x),
                            o => hash_tag(o),
                        }).collect();
                        h_list(&items)
                    }
                    _ => hash_tag(v),
                };
                e.push((h_string(k), hv));
            }
            h_map(&mut e)
        }
        other => hash_tag(other),
    }
}

pub fn hash_ty(s: &Schemas, ty: TyId, tag: &Tag) -> R<u32> {
    Ok(match s.ty(ty) {
        Ty::Bool => match tag {
            Tag::Byte(v) => h_bool(*v != 0),
            _ => return err("bool expected"),
        },
        Ty::Byte { .. } | Ty::Short | Ty::Int { .. } | Ty::Long { .. } | Ty::Float { .. } | Ty::Double => hash_tag(tag),
        Ty::Str { .. } | Ty::Ident | Ty::Enum { .. } | Ty::Holder { .. } => hash_tag(tag),
        Ty::Compound | Ty::AnyTag | Ty::IntList => hash_tag(tag),
        Ty::Unit => h_map(&mut Vec::new()),
        Ty::HolderSet { .. } => hash_tag(tag),
        Ty::HolderInl { inline, .. } => match tag {
            Tag::String(_) => hash_tag(tag),
            _ => hash_ty(s, *inline, tag)?,
        },
        Ty::List { elem, .. } => {
            let items = list_items(tag)?;
            let mut v = Vec::with_capacity(items.len());
            for it in &items {
                v.push(hash_ty(s, *elem, it)?);
            }
            h_list(&v)
        }
        Ty::Map { key, val } => {
            let Tag::Compound(c) = tag else {
                return err("map expected");
            };
            let mut e = Vec::with_capacity(c.len());
            for (k, v) in c.iter() {
                e.push((hash_ty(s, *key, &Tag::String(k.to_owned()))?, hash_ty(s, *val, v)?));
            }
            h_map(&mut e)
        }
        Ty::Rec { fields, .. } => {
            let Tag::Compound(c) = tag else {
                return err("record expected");
            };
            let mut e = Vec::with_capacity(c.len());
            for f in fields {
                if let Some(v) = c.get(&f.name) {
                    e.push((h_string(&f.name), hash_ty(s, f.ty, v)?));
                } else if f.mode == FieldMode::Required {
                    return err("missing field");
                }
            }
            h_map(&mut e)
        }
        Ty::Either { a, b } => {
            if norm(s, *a, tag).is_ok() {
                hash_ty(s, *a, tag)?
            } else {
                hash_ty(s, *b, tag)?
            }
        }
        Ty::Alt { a, .. } => hash_ty(s, *a, tag)?,
        Ty::Dispatch { key, variants, reg: dreg } => {
            let Tag::Compound(c) = tag else {
                return err("record expected");
            };
            let Some(Tag::String(k)) = c.get(key) else {
                return err("missing dispatch type");
            };
            let is_enum = dreg.starts_with("enum:");
            let Some((_, vt)) = variants.iter().find(|(n, _)| if is_enum { n == k } else { format!("minecraft:{n}") == *k }) else {
                return err("unknown dispatch type");
            };
            let mut e = vec![(h_string(key), h_string(k))];
            let mut rest = washi_nbt::Compound::new();
            for (kk, v) in c.iter() {
                if kk != key {
                    rest.insert(kk.to_owned(), v.clone());
                }
            }
            if let Ty::Rec { fields, .. } = s.ty(*vt) {
                for f in fields {
                    if let Some(v) = rest.get(&f.name) {
                        e.push((h_string(&f.name), hash_ty(s, f.ty, v)?));
                    }
                }
            }
            h_map(&mut e)
        }
        Ty::Custom(c) => hash_custom(s, *c, tag)?,
        Ty::Forward(n) => return err(format!("unresolved type {n}")),
    })
}

fn hash_custom(s: &Schemas, c: Custom, tag: &Tag) -> R<u32> {
    Ok(match c {
        Custom::Text => hash_text(tag),
        Custom::CustomData | Custom::Snbt | Custom::TypedEntity | Custom::TypedBlockEntity | Custom::GlobalPos => hash_tag(tag),
        Custom::Patch => {
            let Tag::Compound(cp) = tag else {
                return err("patch expected");
            };
            let mut e = Vec::new();
            for (k, v) in cp.iter() {
                if let Some(n) = k.strip_prefix('!') {
                    let _ = n;
                    e.push((h_string(k), h_map(&mut Vec::new())));
                } else {
                    let Some(id) = comps::id_of(k) else {
                        return err("unknown component");
                    };
                    e.push((h_string(k), hash_component(id, v)? as u32));
                }
            }
            h_map(&mut e)
        }
        Custom::Container => {
            let items = list_items(tag)?;
            let ety = s.names.get("container_entry").copied().ok_or_else(|| crate::codec::CodecError("missing container_entry".into()))?;
            let mut v = Vec::new();
            for it in &items {
                v.push(hash_ty(s, ety, it)?);
            }
            h_list(&v)
        }
        Custom::ComponentMap => {
            let Tag::Compound(cp) = tag else {
                return err("map expected");
            };
            let mut e = Vec::new();
            for (k, v) in cp.iter() {
                let Some(id) = comps::id_of(k) else {
                    return err("unknown component");
                };
                e.push((h_string(k), hash_component(id, v)? as u32));
            }
            h_map(&mut e)
        }
        Custom::PredicateMap => hash_tag(tag),
        Custom::DebugStick => hash_tag(tag),
        Custom::Adventure => {
            let bp = s.names.get("block_predicate").copied().ok_or_else(|| crate::codec::CodecError("missing block_predicate".into()))?;
            match tag {
                Tag::Compound(_) => hash_ty(s, bp, tag)?,
                _ => {
                    let items = list_items(tag)?;
                    let mut v = Vec::new();
                    for it in &items {
                        v.push(hash_ty(s, bp, it)?);
                    }
                    h_list(&v)
                }
            }
        }
        Custom::Profile | Custom::Bounds => hash_tag(tag),
    })
}

pub fn hash_component(id: u16, tag: &Tag) -> R<i32> {
    let s = crate::schema::schemas();
    match s.comp(id) {
        Some(def) => Ok(hash_ty(s, def.ty, tag)? as i32),
        None => err(format!("no schema for component {id}")),
    }
}
