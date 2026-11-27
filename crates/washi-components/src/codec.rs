use crate::custom;
use crate::reg;
use crate::schema::{ByteNet, Custom, Field, FieldMode, Schemas, Ty, TyId};
use washi_nbt::{Compound, List, Tag};

#[derive(Debug, Clone, PartialEq)]
pub struct CodecError(pub String);

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CodecError {}

pub type R<T> = Result<T, CodecError>;

pub fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(CodecError(msg.into()))
}

#[derive(Clone, Copy)]
pub enum Num {
    I(i64),
    F(f64),
}

pub fn num_of(tag: &Tag) -> Option<Num> {
    Some(match tag {
        Tag::Byte(v) => Num::I(*v as i64),
        Tag::Short(v) => Num::I(*v as i64),
        Tag::Int(v) => Num::I(*v as i64),
        Tag::Long(v) => Num::I(*v),
        Tag::Float(v) => Num::F(*v as f64),
        Tag::Double(v) => Num::F(*v),
        _ => return None,
    })
}

fn d2i(v: f64) -> i32 {
    v as i32
}

impl Num {
    pub fn to_i32(self) -> i32 {
        match self {
            Num::I(v) => v as i32,
            Num::F(v) => d2i(v),
        }
    }
    pub fn to_i16(self) -> i16 {
        match self {
            Num::I(v) => v as i16,
            Num::F(v) => d2i(v) as i16,
        }
    }
    pub fn to_i8(self) -> i8 {
        match self {
            Num::I(v) => v as i8,
            Num::F(v) => d2i(v) as i8,
        }
    }
    pub fn to_i64(self) -> i64 {
        match self {
            Num::I(v) => v,
            Num::F(v) => v as i64,
        }
    }
    pub fn to_f32(self) -> f32 {
        match self {
            Num::I(v) => v as f32,
            Num::F(v) => v as f32,
        }
    }
    pub fn to_f64(self) -> f64 {
        match self {
            Num::I(v) => v as f64,
            Num::F(v) => v,
        }
    }
}

pub fn write_varint(out: &mut Vec<u8>, v: i32) {
    let mut v = v as u32;
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

pub fn write_varlong(out: &mut Vec<u8>, v: i64) {
    let mut v = v as u64;
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

pub fn read_varint(buf: &mut &[u8]) -> R<i32> {
    let mut v = 0u32;
    for i in 0..5 {
        let Some(&b) = buf.get(i) else {
            return err("unexpected end of input");
        };
        v |= ((b & 0x7F) as u32) << (7 * i);
        if b & 0x80 == 0 {
            *buf = &buf[i + 1..];
            return Ok(v as i32);
        }
    }
    err("VarInt too long")
}

pub fn read_varlong(buf: &mut &[u8]) -> R<i64> {
    let mut v = 0u64;
    for i in 0..10 {
        let Some(&b) = buf.get(i) else {
            return err("unexpected end of input");
        };
        v |= ((b & 0x7F) as u64) << (7 * i);
        if b & 0x80 == 0 {
            *buf = &buf[i + 1..];
            return Ok(v as i64);
        }
    }
    err("VarLong too long")
}

pub fn take<'a>(buf: &mut &'a [u8], n: usize) -> R<&'a [u8]> {
    if buf.len() < n {
        return err("unexpected end of input");
    }
    let (a, b) = buf.split_at(n);
    *buf = b;
    Ok(a)
}

pub fn write_string(out: &mut Vec<u8>, s: &str) {
    write_varint(out, s.len() as i32);
    out.extend_from_slice(s.as_bytes());
}

pub fn read_string(buf: &mut &[u8], max_chars: u32) -> R<String> {
    let n = read_varint(buf)?;
    if n < 0 || n as u64 > max_chars as u64 * 3 {
        return err("string too long");
    }
    let bytes = take(buf, n as usize)?;
    let s = String::from_utf8_lossy(bytes).into_owned();
    if s.encode_utf16().count() as u64 > max_chars as u64 {
        return err("string too long");
    }
    Ok(s)
}

pub fn tags_equal(a: &Tag, b: &Tag) -> bool {
    match (a, b) {
        (Tag::Compound(x), Tag::Compound(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| match y.get(k) {
                    Some(w) => tags_equal(v, w),
                    None => false,
                })
        }
        (Tag::List(x), Tag::List(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| tags_equal(p, q))
        }
        (Tag::Float(x), Tag::Float(y)) => x.to_bits() == y.to_bits() || x == y && !(x.is_nan()),
        (Tag::Double(x), Tag::Double(y)) => x.to_bits() == y.to_bits() || x == y && !(x.is_nan()),
        _ => a == b,
    }
}

pub fn list_of(items: Vec<Tag>) -> Tag {
    let mut l = List::new();
    let mut homogeneous = true;
    for i in items.iter() {
        if l.push(i.clone()).is_err() {
            homogeneous = false;
            break;
        }
    }
    if homogeneous {
        return Tag::List(l);
    }
    let mut wrapped = List::new();
    for i in items {
        let w = match i {
            Tag::Compound(c) if !(c.len() == 1 && c.contains_key("")) => Tag::Compound(c),
            other => {
                let mut c = Compound::new();
                c.insert("", other);
                Tag::Compound(c)
            }
        };
        let _ = wrapped.push(w);
    }
    Tag::List(wrapped)
}

fn float_in(min: f32, max: f32, v: f32) -> bool {
    v >= min && v <= max
}

pub fn num_truthy(n: Num) -> bool {
    match n {
        Num::I(v) => v != 0,
        Num::F(v) => v != 0.0,
    }
}

pub fn norm(s: &Schemas, ty: TyId, tag: &Tag) -> R<Tag> {
    match s.ty(ty) {
        Ty::Bool => match num_of(tag) {
            Some(n) => Ok(Tag::Byte(num_truthy(n) as i8)),
            None => err("expected a boolean"),
        },
        Ty::Byte { .. } => match num_of(tag) {
            Some(n) => Ok(Tag::Byte(n.to_i8())),
            None => err("expected a number"),
        },
        Ty::Short => match num_of(tag) {
            Some(n) => Ok(Tag::Short(n.to_i16())),
            None => err("expected a number"),
        },
        Ty::Int { min, max, .. } => match num_of(tag) {
            Some(n) => {
                let v = n.to_i32();
                if v < *min || v > *max {
                    return err(format!("value {v} outside of range [{min}:{max}]"));
                }
                Ok(Tag::Int(v))
            }
            None => err("expected a number"),
        },
        Ty::Long { .. } => match num_of(tag) {
            Some(n) => Ok(Tag::Long(n.to_i64())),
            None => err("expected a number"),
        },
        Ty::Float { min, max } => match num_of(tag) {
            Some(n) => {
                let v = n.to_f32();
                if !float_in(*min, *max, v) {
                    return err(format!("value {v} outside of range [{min}:{max}]"));
                }
                Ok(Tag::Float(v))
            }
            None => err("expected a number"),
        },
        Ty::Double => match num_of(tag) {
            Some(n) => Ok(Tag::Double(n.to_f64())),
            None => err("expected a number"),
        },
        Ty::Str { max } => match tag {
            Tag::String(v) => {
                if *max < 32767 && v.encode_utf16().count() > *max as usize {
                    return err(format!("String is too long: {}, expected range [0-{max}]", v.encode_utf16().count()));
                }
                Ok(Tag::String(v.clone()))
            }
            _ => err("expected a string"),
        },
        Ty::Ident => match tag {
            Tag::String(v) => match reg::parse_identifier(v) {
                Some(n) => Ok(Tag::String(n)),
                None => err(format!("not a valid identifier: {v}")),
            },
            _ => err("expected a string"),
        },
        Ty::Compound => match tag {
            Tag::Compound(_) => Ok(tag.clone()),
            _ => err("expected a compound"),
        },
        Ty::AnyTag => Ok(tag.clone()),
        Ty::Unit => match tag {
            Tag::Compound(_) => Ok(Tag::Compound(Compound::new())),
            _ => err("expected a map"),
        },
        Ty::IntList => match tag {
            Tag::IntArray(a) => {
                if a.len() == 3 || a.len() == 4 {
                    Ok(tag.clone())
                } else {
                    err("expected an int array")
                }
            }
            Tag::List(l) => {
                let mut v = Vec::with_capacity(l.len());
                for e in l.iter() {
                    match num_of(e) {
                        Some(n) => v.push(n.to_i32()),
                        None => return err("expected a number"),
                    }
                }
                if v.len() == 3 || v.len() == 4 {
                    Ok(Tag::IntArray(v))
                } else {
                    err("expected an int array")
                }
            }
            _ => err("expected an int array"),
        },
        Ty::List { elem, min, max, uniq, .. } => {
            let items = list_items(tag)?;
            let mut out: Vec<Tag> = Vec::with_capacity(items.len());
            for it in &items {
                let v = norm(s, *elem, it)?;
                if *uniq && out.iter().any(|x| tags_equal(x, &v)) {
                    continue;
                }
                out.push(v);
            }
            let n = out.len() as u64;
            if n < *min as u64 || n > *max as u64 {
                return err("list size out of range");
            }
            if *uniq {
                out.sort_by_key(|t| match t {
                    Tag::String(v) => crate::component::id_of(v).map(|i| i as i64).unwrap_or(i64::MAX),
                    _ => 0,
                });
            }
            Ok(list_of(out))
        }
        Ty::Map { key, val } => {
            let Tag::Compound(c) = tag else {
                return err("expected a map");
            };
            let mut entries: Vec<(String, Tag)> = Vec::with_capacity(c.len());
            for (k, v) in c.iter() {
                let nk = norm(s, *key, &Tag::String(k.to_owned()))?;
                let Tag::String(nk) = nk else {
                    return err("map key must be a string");
                };
                let nv = norm(s, *val, v)?;
                entries.push((nk, nv));
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out = Compound::with_capacity(entries.len());
            for (k, v) in entries {
                out.insert(k, v);
            }
            Ok(Tag::Compound(out))
        }
        Ty::Rec { fields, .. } => norm_rec(s, fields, tag),
        Ty::Enum { names, .. } => match tag {
            Tag::String(v) => {
                if names.iter().any(|n| n == v) {
                    Ok(Tag::String(v.clone()))
                } else {
                    err(format!("unknown enum value {v}"))
                }
            }
            _ => err("expected a string"),
        },
        Ty::Holder { reg: r, nz, .. } => match tag {
            Tag::String(v) => {
                let Some(id) = reg::parse_identifier(v) else {
                    return err(format!("not a valid identifier: {v}"));
                };
                if *nz && id == "minecraft:air" {
                    return err("air is not allowed");
                }
                if reg::id_of(r, &id).is_none() {
                    return err(format!("unknown registry entry {id} in {r}"));
                }
                Ok(Tag::String(id))
            }
            _ => err("expected a string"),
        },
        Ty::HolderSet { reg: r } => norm_holder_set(r, tag),
        Ty::HolderInl { reg: r, inline } => match tag {
            Tag::String(v) => {
                let Some(id) = reg::parse_identifier(v) else {
                    return err(format!("not a valid identifier: {v}"));
                };
                if reg::id_of(r, &id).is_none() {
                    return err(format!("unknown registry entry {id} in {r}"));
                }
                Ok(Tag::String(id))
            }
            _ => norm(s, *inline, tag),
        },
        Ty::Either { a, b } => match norm(s, *a, tag) {
            Ok(v) => Ok(v),
            Err(ea) => match norm(s, *b, tag) {
                Ok(v) => Ok(v),
                Err(eb) => err(format!("{ea}; {eb}")),
            },
        },
        Ty::Alt { a, b, lower } => match norm(s, *a, tag) {
            Ok(v) => Ok(v),
            Err(ea) => match norm(s, *b, tag) {
                Ok(v) => {
                    let low = custom::lower(lower, v)?;
                    norm(s, *a, &low)
                }
                Err(eb) => err(format!("{ea}; {eb}")),
            },
        },
        Ty::Dispatch { key, reg: dreg, variants } => {
            let Tag::Compound(c) = tag else {
                return err("expected a compound");
            };
            let Some(Tag::String(k)) = c.get(key) else {
                return err("missing dispatch type");
            };
            let is_enum = dreg.starts_with("enum:");
            let kid = if is_enum {
                k.clone()
            } else {
                match reg::parse_identifier(k) {
                    Some(v) => v,
                    None => return err("invalid dispatch type"),
                }
            };
            let Some((_, vt)) = variants.iter().find(|(n, _)| if is_enum { *n == kid } else { format!("minecraft:{n}") == kid }) else {
                return err(format!("unknown dispatch type {kid}"));
            };
            let inner = norm(s, *vt, tag)?;
            let Tag::Compound(ic) = inner else {
                return err("dispatch body must be a record");
            };
            let mut out = Compound::new();
            out.insert(key.clone(), Tag::String(kid));
            for (k, v) in ic.iter() {
                out.insert(k.to_owned(), v.clone());
            }
            Ok(Tag::Compound(out))
        }
        Ty::Custom(c) => custom::norm(s, *c, tag),
        Ty::Forward(n) => err(format!("unresolved type {n}")),
    }
}

pub fn list_items(tag: &Tag) -> R<Vec<Tag>> {
    match tag {
        Tag::List(l) => {
            if l.element_type() == washi_nbt::TagType::Compound {
                let mut out = Vec::with_capacity(l.len());
                for e in l.iter() {
                    match e {
                        Tag::Compound(c) if c.len() == 1 && c.contains_key("") => out.push(c.get("").cloned().unwrap_or(Tag::Compound(Compound::new()))),
                        other => out.push(other.clone()),
                    }
                }
                Ok(out)
            } else {
                Ok(l.iter().cloned().collect())
            }
        }
        Tag::ByteArray(a) => Ok(a.iter().map(|v| Tag::Byte(*v)).collect()),
        Tag::IntArray(a) => Ok(a.iter().map(|v| Tag::Int(*v)).collect()),
        Tag::LongArray(a) => Ok(a.iter().map(|v| Tag::Long(*v)).collect()),
        _ => err("expected a list"),
    }
}

fn norm_rec(s: &Schemas, fields: &[Field], tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut out = Compound::with_capacity(fields.len());
    let mut resolved: Vec<Option<Tag>> = Vec::with_capacity(fields.len());
    for f in fields {
        match c.get(&f.name) {
            None => {
                match f.mode {
                    FieldMode::Required => return err(format!("missing field {}", f.name)),
                    FieldMode::Always => {
                        let v = match f.mirror {
                            Some(i) => resolved[i].clone().or_else(|| fields[i].default.clone()),
                            None => f.default.clone(),
                        };
                        match v {
                            Some(v) => {
                                out.insert(f.name.clone(), v.clone());
                                resolved.push(Some(v));
                            }
                            None => return err(format!("missing field {}", f.name)),
                        }
                        continue;
                    }
                    _ => {}
                }
                resolved.push(None);
            }
            Some(v) if f.net_only => {
                norm(s, f.ty, v)?;
                resolved.push(None);
            }
            Some(v) => {
                let n = match norm(s, f.ty, v) {
                    Ok(n) => n,
                    Err(_) if f.lenient => {
                        resolved.push(None);
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                if let Some(di) = f.drop_eq {
                    if let Some(other) = &resolved[di] {
                        if tags_equal(other, &n) {
                            resolved.push(None);
                            continue;
                        }
                    }
                }
                resolved.push(Some(n.clone()));
                if f.mode == FieldMode::Default {
                    if let Some(d) = &f.default {
                        if tags_equal(&n, d) {
                            continue;
                        }
                    }
                }
                out.insert(f.name.clone(), n);
            }
        }
    }
    Ok(Tag::Compound(out))
}

fn field_value<'a>(fields: &'a [Field], c: &'a Compound, idx: usize) -> Option<&'a Tag> {
    let f = &fields[idx];
    if let Some(v) = c.get(&f.name) {
        return Some(v);
    }
    match f.mode {
        FieldMode::Default => f.default.as_ref(),
        FieldMode::Always => match f.mirror {
            Some(i) => field_value(fields, c, i),
            None => f.default.as_ref(),
        },
        _ => None,
    }
}

fn norm_holder_set(r: &str, tag: &Tag) -> R<Tag> {
    match tag {
        Tag::String(v) => {
            if let Some(t) = v.strip_prefix('#') {
                let Some(id) = reg::parse_identifier(t) else {
                    return err("invalid tag");
                };
                if !reg::tag_exists(r, &id) {
                    return err(format!("Missing tag: '{id}' in '{r}'"));
                }
                return Ok(Tag::String(format!("#{id}")));
            }
            let Some(id) = reg::parse_identifier(v) else {
                return err("invalid identifier");
            };
            if reg::id_of(r, &id).is_none() {
                return err(format!("unknown registry entry {id}"));
            }
            Ok(Tag::String(id))
        }
        _ => {
            let items = list_items(tag)?;
            let mut ids = Vec::with_capacity(items.len());
            for it in &items {
                let Tag::String(v) = it else {
                    return err("expected a string");
                };
                let Some(id) = reg::parse_identifier(v) else {
                    return err("invalid identifier");
                };
                if reg::id_of(r, &id).is_none() {
                    return err(format!("unknown registry entry {id}"));
                }
                ids.push(id);
            }
            if ids.len() == 1 {
                return Ok(Tag::String(ids.pop().unwrap()));
            }
            Ok(list_of(ids.into_iter().map(Tag::String).collect()))
        }
    }
}

fn net_order_of(fields: &[Field], order: &Option<Vec<usize>>) -> Vec<usize> {
    match order {
        Some(o) => o.clone(),
        None => (0..fields.len()).collect(),
    }
}

pub fn net_write(s: &Schemas, ty: TyId, tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    match s.ty(ty) {
        Ty::Bool => {
            let v = match tag {
                Tag::Byte(v) => *v,
                _ => return err("bool expected"),
            };
            out.push((v != 0) as u8);
        }
        Ty::Byte { net } => match tag {
            Tag::Byte(v) => match net {
                ByteNet::Raw => out.push(*v as u8),
                ByteNet::Var => write_varint(out, *v as i32),
                ByteNet::Unsigned => write_varint(out, (*v as u8) as i32),
            },
            _ => return err("byte expected"),
        },
        Ty::Short => match tag {
            Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
            _ => return err("short expected"),
        },
        Ty::Int { fixed, .. } => match tag {
            Tag::Int(v) => {
                if *fixed {
                    out.extend_from_slice(&v.to_be_bytes());
                } else {
                    write_varint(out, *v);
                }
            }
            _ => return err("int expected"),
        },
        Ty::Long { var } => match tag {
            Tag::Long(v) => {
                if *var {
                    write_varlong(out, *v);
                } else {
                    out.extend_from_slice(&v.to_be_bytes());
                }
            }
            _ => return err("long expected"),
        },
        Ty::Float { .. } => match tag {
            Tag::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
            _ => return err("float expected"),
        },
        Ty::Double => match tag {
            Tag::Double(v) => out.extend_from_slice(&v.to_be_bytes()),
            _ => return err("double expected"),
        },
        Ty::Str { .. } | Ty::Ident => match tag {
            Tag::String(v) => write_string(out, v),
            _ => return err("string expected"),
        },
        Ty::Compound | Ty::AnyTag => {
            washi_nbt::write_network(out, tag).map_err(|e| CodecError(e.to_string()))?;
        }
        Ty::Unit => {}
        Ty::IntList => match tag {
            Tag::IntArray(a) => {
                for v in a {
                    out.extend_from_slice(&v.to_be_bytes());
                }
            }
            _ => return err("int array expected"),
        },
        Ty::List { elem, fixed, .. } => {
            let items = list_items(tag)?;
            if !*fixed {
                write_varint(out, items.len() as i32);
            }
            for it in &items {
                net_write(s, *elem, it, out)?;
            }
        }
        Ty::Map { key, val } => {
            let Tag::Compound(c) = tag else {
                return err("map expected");
            };
            write_varint(out, c.len() as i32);
            for (k, v) in c.iter() {
                net_write(s, *key, &Tag::String(k.to_owned()), out)?;
                net_write(s, *val, v, out)?;
            }
        }
        Ty::Rec { fields, net_order } => {
            let Tag::Compound(c) = tag else {
                return err("record expected");
            };
            for idx in net_order_of(fields, net_order) {
                let f = &fields[idx];
                let v = c.get(&f.name);
                match f.mode {
                    FieldMode::Required => match v {
                        Some(v) => net_write(s, f.ty, v, out)?,
                        None => return err(format!("missing field {}", f.name)),
                    },
                    FieldMode::Optional => match v {
                        Some(v) if !f.net_only => {
                            out.push(1);
                            net_write(s, f.ty, v, out)?;
                        }
                        _ => out.push(0),
                    },
                    FieldMode::Default | FieldMode::Always => match field_value(fields, c, idx) {
                        Some(v) => net_write(s, f.ty, v, out)?,
                        None => return err("default missing"),
                    },
                }
            }
        }
        Ty::Enum { names, ids, .. } => match tag {
            Tag::String(v) => match names.iter().position(|n| n == v) {
                Some(i) => write_varint(out, ids[i]),
                None => return err("unknown enum value"),
            },
            _ => return err("string expected"),
        },
        Ty::Holder { reg: r, plus, .. } => match tag {
            Tag::String(v) => match reg::id_of(r, v) {
                Some(id) => write_varint(out, id as i32 + *plus as i32),
                None => return err(format!("unknown registry entry {v}")),
            },
            _ => return err("string expected"),
        },
        Ty::HolderSet { reg: r } => match tag {
            Tag::String(v) => {
                if let Some(t) = v.strip_prefix('#') {
                    write_varint(out, 0);
                    write_string(out, t);
                } else {
                    write_varint(out, 2);
                    match reg::id_of(r, v) {
                        Some(id) => write_varint(out, id as i32),
                        None => return err("unknown registry entry"),
                    }
                }
            }
            _ => {
                let items = list_items(tag)?;
                write_varint(out, items.len() as i32 + 1);
                for it in &items {
                    let Tag::String(v) = it else {
                        return err("string expected");
                    };
                    match reg::id_of(r, v) {
                        Some(id) => write_varint(out, id as i32),
                        None => return err("unknown registry entry"),
                    }
                }
            }
        },
        Ty::HolderInl { reg: r, inline } => match tag {
            Tag::String(v) => match reg::id_of(r, v) {
                Some(id) => write_varint(out, id as i32 + 1),
                None => return err(format!("unknown registry entry {v}")),
            },
            _ => {
                write_varint(out, 0);
                net_write(s, *inline, tag, out)?;
            }
        },
        Ty::Alt { a, .. } => net_write(s, *a, tag, out)?,
        Ty::Either { a, b } => {
            if norm(s, *a, tag).is_ok() {
                out.push(1);
                net_write(s, *a, tag, out)?;
            } else {
                out.push(0);
                net_write(s, *b, tag, out)?;
            }
        }
        Ty::Dispatch { key, reg: r, variants } => {
            let Tag::Compound(c) = tag else {
                return err("record expected");
            };
            let Some(Tag::String(k)) = c.get(key) else {
                return err("missing dispatch type");
            };
            let is_enum = r.starts_with("enum:");
            let id = if is_enum {
                r[5..].split(',').position(|n| n == k).map(|i| i as u32)
            } else {
                reg::id_of(r, k)
            };
            let Some(id) = id else {
                return err("unknown dispatch type");
            };
            write_varint(out, id as i32);
            let Some((_, vt)) = variants.iter().find(|(n, _)| if is_enum { n == k } else { format!("minecraft:{n}") == *k }) else {
                return err("unknown dispatch type");
            };
            net_write(s, *vt, tag, out)?;
        }
        Ty::Custom(c) => custom::net_write(s, *c, tag, out)?,
        Ty::Forward(n) => return err(format!("unresolved type {n}")),
    }
    Ok(())
}

pub fn net_read(s: &Schemas, ty: TyId, buf: &mut &[u8]) -> R<Tag> {
    match s.ty(ty) {
        Ty::Bool => Ok(Tag::Byte((take(buf, 1)?[0] != 0) as i8)),
        Ty::Byte { net } => match net {
            ByteNet::Raw => Ok(Tag::Byte(take(buf, 1)?[0] as i8)),
            ByteNet::Var => Ok(Tag::Byte(read_varint(buf)? as i8)),
            ByteNet::Unsigned => Ok(Tag::Byte(read_varint(buf)? as u8 as i8)),
        },
        Ty::Short => Ok(Tag::Short(i16::from_be_bytes(take(buf, 2)?.try_into().unwrap()))),
        Ty::Int { fixed, check, net_min, net_max: max, .. } => {
            let v = if *fixed {
                i32::from_be_bytes(take(buf, 4)?.try_into().unwrap())
            } else {
                read_varint(buf)?
            };
            if *check && (v < *net_min || v > *max) {
                return err(format!("value {v} outside of range [{net_min}:{max}]"));
            }
            Ok(Tag::Int(v))
        }
        Ty::Long { var } => {
            if *var {
                Ok(Tag::Long(read_varlong(buf)?))
            } else {
                Ok(Tag::Long(i64::from_be_bytes(take(buf, 8)?.try_into().unwrap())))
            }
        }
        Ty::Float { .. } => Ok(Tag::Float(f32::from_be_bytes(take(buf, 4)?.try_into().unwrap()))),
        Ty::Double => Ok(Tag::Double(f64::from_be_bytes(take(buf, 8)?.try_into().unwrap()))),
        Ty::Str { max } => Ok(Tag::String(read_string(buf, *max)?)),
        Ty::Ident => {
            let v = read_string(buf, 32767)?;
            match reg::parse_identifier(&v) {
                Some(n) => Ok(Tag::String(n)),
                None => err("invalid identifier"),
            }
        }
        Ty::Compound => {
            let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
            match t {
                Tag::Compound(_) => Ok(t),
                _ => err("expected a compound"),
            }
        }
        Ty::AnyTag => washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string())),
        Ty::Unit => Ok(Tag::Compound(Compound::new())),
        Ty::IntList => {
            let mut v = Vec::new();
            for _ in 0..4 {
                if buf.len() < 4 {
                    break;
                }
                v.push(i32::from_be_bytes(take(buf, 4)?.try_into().unwrap()));
            }
            Ok(Tag::IntArray(v))
        }
        Ty::List { elem, min, max, uniq, fixed } => {
            let n = if *fixed { *min as i32 } else { read_varint(buf)? };
            if n < 0 || (n as u64) < *min as u64 || n as u64 > *max as u64 {
                return err("list size out of range");
            }
            let mut v: Vec<Tag> = Vec::with_capacity((n as usize).min(1024));
            for _ in 0..n {
                let e = net_read(s, *elem, buf)?;
                if *uniq && v.iter().any(|x| tags_equal(x, &e)) {
                    continue;
                }
                v.push(e);
            }
            if *uniq {
                v.sort_by_key(|t| match t {
                    Tag::String(x) => crate::component::id_of(x).map(|i| i as i64).unwrap_or(i64::MAX),
                    _ => 0,
                });
            }
            Ok(list_of(v))
        }
        Ty::Map { key, val } => {
            let n = read_varint(buf)?;
            if n < 0 {
                return err("negative size");
            }
            let mut entries: Vec<(String, Tag)> = Vec::new();
            for _ in 0..n {
                let k = net_read(s, *key, buf)?;
                let v = net_read(s, *val, buf)?;
                let Tag::String(k) = k else {
                    return err("map key must be a string");
                };
                if let Some(e) = entries.iter_mut().find(|e| e.0 == k) {
                    e.1 = v;
                } else {
                    entries.push((k, v));
                }
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut out = Compound::with_capacity(entries.len());
            for (k, v) in entries {
                out.insert(k, v);
            }
            Ok(Tag::Compound(out))
        }
        Ty::Rec { fields, net_order } => {
            let mut vals: Vec<Option<Tag>> = vec![None; fields.len()];
            for idx in net_order_of(fields, net_order) {
                let f = &fields[idx];
                match f.mode {
                    FieldMode::Required | FieldMode::Always => vals[idx] = Some(net_read(s, f.ty, buf)?),
                    FieldMode::Optional => {
                        if take(buf, 1)?[0] != 0 {
                            let v = net_read(s, f.ty, buf)?;
                            if !f.net_only {
                                vals[idx] = Some(v);
                            }
                        }
                    }
                    FieldMode::Default => {
                        let v = net_read(s, f.ty, buf)?;
                        let is_default = f.default.as_ref().is_some_and(|d| tags_equal(&v, d));
                        if !is_default {
                            vals[idx] = Some(v);
                        }
                    }
                }
            }
            let mut out = Compound::with_capacity(fields.len());
            for (i, f) in fields.iter().enumerate() {
                if let Some(v) = vals[i].take() {
                    out.insert(f.name.clone(), v);
                }
            }
            Ok(Tag::Compound(out))
        }
        Ty::Enum { names, ids, clamp } => {
            let i = read_varint(buf)?;
            let fallback = match *clamp {
                1 if i > 0 => names.len() - 1,
                2 => (i.rem_euclid(names.len() as i32)) as usize,
                _ => ids.iter().position(|x| *x == 0).unwrap_or(0),
            };
            let k = ids.iter().position(|x| *x == i).unwrap_or(fallback);
            Ok(Tag::String(names[k].clone()))
        }
        Ty::Holder { reg: r, plus, nz } => {
            let id = read_varint(buf)? - *plus as i32;
            match reg::name_of(r, id as u32) {
                Some(n) if id >= 0 => {
                    if *nz && n == "minecraft:air" {
                        return err("air is not allowed");
                    }
                    Ok(Tag::String(n.to_owned()))
                }
                _ => err("unknown registry id"),
            }
        }
        Ty::HolderSet { reg: r } => {
            let n = read_varint(buf)?;
            if n < 0 {
                return err("negative size");
            }
            if n == 0 {
                let t = read_string(buf, 32767)?;
                let Some(id) = reg::parse_identifier(&t) else {
                    return err("invalid tag");
                };
                if !reg::tag_exists(r, &id) {
                    return err(format!("Missing tag: '{id}' in '{r}'"));
                }
                return Ok(Tag::String(format!("#{id}")));
            }
            let mut ids = Vec::new();
            for _ in 0..n - 1 {
                let id = read_varint(buf)?;
                match reg::name_of(r, id as u32) {
                    Some(nm) if id >= 0 => ids.push(nm.to_owned()),
                    _ => return err("unknown registry id"),
                }
            }
            if ids.len() == 1 {
                return Ok(Tag::String(ids.pop().unwrap()));
            }
            Ok(list_of(ids.into_iter().map(Tag::String).collect()))
        }
        Ty::HolderInl { reg: r, inline } => {
            let id = read_varint(buf)?;
            if id < 0 {
                return err("negative id");
            }
            if id == 0 {
                return net_read(s, *inline, buf);
            }
            match reg::name_of(r, (id - 1) as u32) {
                Some(n) => Ok(Tag::String(n.to_owned())),
                None => err("unknown registry id"),
            }
        }
        Ty::Alt { a, .. } => net_read(s, *a, buf),
        Ty::Either { a, b } => {
            if take(buf, 1)?[0] != 0 {
                net_read(s, *a, buf)
            } else {
                net_read(s, *b, buf)
            }
        }
        Ty::Dispatch { key, reg: r, variants } => {
            let id = read_varint(buf)?;
            let is_enum = r.starts_with("enum:");
            let name: Option<&str> = if id < 0 {
                None
            } else if is_enum {
                r[5..].split(',').nth(id as usize)
            } else {
                reg::name_of(r, id as u32)
            };
            let Some(name) = name else {
                return err("unknown dispatch id");
            };
            let Some((_, vt)) = variants.iter().find(|(n, _)| if is_enum { n == name } else { format!("minecraft:{n}") == name }) else {
                return err("unknown dispatch type");
            };
            let inner = net_read(s, *vt, buf)?;
            let Tag::Compound(ic) = inner else {
                return err("dispatch body must be a record");
            };
            let mut out = Compound::new();
            out.insert(key.clone(), Tag::String(name.to_owned()));
            for (k, v) in ic.iter() {
                out.insert(k.to_owned(), v.clone());
            }
            Ok(Tag::Compound(out))
        }
        Ty::Custom(c) => custom::net_read(s, *c, buf),
        Ty::Forward(n) => err(format!("unresolved type {n}")),
    }
}

pub fn custom_kind(s: &Schemas, ty: TyId) -> Option<Custom> {
    match s.ty(ty) {
        Ty::Custom(c) => Some(*c),
        _ => None,
    }
}
