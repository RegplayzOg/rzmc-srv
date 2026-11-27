use crate::data;
use crate::wire::{R, Reader, Writer};

const EITHER_774: &[(&str, &str)] = &[
    ("minecraft:instrument", "instrument"),
    ("minecraft:jukebox_playable", "jukebox_song"),
    ("minecraft:provides_trim_material", "trim_material"),
    ("minecraft:chicken/variant", "chicken_variant"),
    ("minecraft:zombie_nautilus/variant", "zombie_nautilus_variant"),
];

const TAG_KEY_774: &[&str] = &["minecraft:provides_banner_patterns", "minecraft:damage_resistant"];

fn either_registry(name: &str) -> Option<&'static str> {
    EITHER_774.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
}

fn plain_id_variant(name: &str) -> bool {
    matches!(name, "minecraft:chicken/variant" | "minecraft:zombie_nautilus/variant")
}

fn copy_sound(r: &mut Reader, w: &mut Writer) -> R<()> {
    let s = r.varint()?;
    w.varint(s);
    if s == 0 {
        let id = r.str()?;
        w.str(id);
        let has = r.bool()?;
        w.bool(has);
        if has {
            w.f32(r.f32()?);
        }
    }
    Ok(())
}

fn copy_holder_set(r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = r.varint()?;
    w.varint(n);
    if n == 0 {
        let t = r.str()?;
        w.str(t);
    } else {
        for _ in 0..n - 1 {
            w.varint(r.varint()?);
        }
    }
    Ok(())
}

fn copy_optional_sound(r: &mut Reader, w: &mut Writer) -> R<()> {
    let has = r.bool()?;
    w.bool(has);
    if has {
        copy_sound(r, w)?;
    }
    Ok(())
}

fn holder_set_to_tag_key(r: &mut Reader, w: &mut Writer) -> R<bool> {
    let n = r.varint()?;
    if n == 0 {
        let t = r.str()?;
        w.str(t);
        return Ok(true);
    }
    for _ in 0..n - 1 {
        r.varint()?;
    }
    Ok(false)
}

fn blocks_attacks_to_774(payload: &[u8]) -> R<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.f32(r.f32()?);
    w.f32(r.f32()?);
    let n = r.varint()?;
    w.varint(n);
    for _ in 0..n {
        w.f32(r.f32()?);
        let has = r.bool()?;
        w.bool(has);
        if has {
            copy_holder_set(&mut r, &mut w)?;
        }
        w.f32(r.f32()?);
        w.f32(r.f32()?);
    }
    for _ in 0..3 {
        w.f32(r.f32()?);
    }
    let bypass = r.bool()?;
    if bypass {
        let mut tag = Writer::new();
        if holder_set_to_tag_key(&mut r, &mut tag)? {
            w.bool(true);
            w.bytes(&tag.buf);
        } else {
            w.bool(false);
        }
    } else {
        w.bool(false);
    }
    copy_optional_sound(&mut r, &mut w)?;
    copy_optional_sound(&mut r, &mut w)?;
    w.bytes(r.rest());
    Ok(w.into_vec())
}

fn blocks_attacks_from_774(payload: &[u8]) -> R<(Vec<u8>, usize)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    w.f32(r.f32()?);
    w.f32(r.f32()?);
    let n = r.varint()?;
    w.varint(n);
    for _ in 0..n {
        w.f32(r.f32()?);
        let has = r.bool()?;
        w.bool(has);
        if has {
            copy_holder_set(&mut r, &mut w)?;
        }
        w.f32(r.f32()?);
        w.f32(r.f32()?);
    }
    for _ in 0..3 {
        w.f32(r.f32()?);
    }
    let bypass = r.bool()?;
    w.bool(bypass);
    if bypass {
        w.varint(0);
        let t = r.str()?;
        w.str(t);
    }
    copy_optional_sound(&mut r, &mut w)?;
    copy_optional_sound(&mut r, &mut w)?;
    Ok((w.into_vec(), r.pos))
}

fn strip_inline_durability(payload: &[u8]) -> R<Vec<u8>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    let marker = r.varint()?;
    w.varint(marker);
    if marker != 0 {
        w.bytes(r.rest());
        return Ok(w.into_vec());
    }
    copy_sound(&mut r, &mut w)?;
    w.f32(r.f32()?);
    w.f32(r.f32()?);
    r.varint()?;
    w.bytes(r.rest());
    Ok(w.into_vec())
}

fn insert_inline_durability(payload: &[u8]) -> R<(Vec<u8>, usize)> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    let marker = r.varint()?;
    w.varint(marker);
    if marker != 0 {
        return Ok((w.into_vec(), r.pos));
    }
    copy_sound(&mut r, &mut w)?;
    w.f32(r.f32()?);
    w.f32(r.f32()?);
    w.varint(0);
    w.bytes(r.nbt_raw()?);
    Ok((w.into_vec(), r.pos))
}

pub fn normalize_in(from: i32, name: &str, payload: &[u8]) -> R<Option<(Vec<u8>, usize)>> {
    if from == 774 {
        if let Some(reg) = either_registry(name) {
            let mut r = Reader::new(payload);
            let flag = r.bool()?;
            let mut w = Writer::new();
            if flag {
                if name == "minecraft:instrument" {
                    let (bytes, used) = insert_inline_durability(&payload[1..])?;
                    return Ok(Some((bytes, used + 1)));
                }
                if plain_id_variant(name) {
                    w.varint(r.varint()?);
                    return Ok(Some((w.into_vec(), r.pos)));
                }
                let v = r.varint()?;
                if v == 0 {
                    return Err(crate::wire::Eof);
                }
                w.varint(v);
                return Ok(Some((w.into_vec(), r.pos)));
            }
            let key = r.str()?;
            let id = data::view(from, reg).and_then(|v| v.id(key)).ok_or(crate::wire::Eof)?;
            w.varint(if plain_id_variant(name) { id as i32 } else { id as i32 + 1 });
            return Ok(Some((w.into_vec(), r.pos)));
        }
        if TAG_KEY_774.contains(&name) {
            let mut r = Reader::new(payload);
            let key = r.str()?;
            let mut w = Writer::new();
            w.varint(0);
            w.str(key);
            return Ok(Some((w.into_vec(), r.pos)));
        }
        if name == "minecraft:blocks_attacks" {
            return blocks_attacks_from_774(payload).map(Some);
        }
        return Ok(None);
    }
    if from <= 776 && name == "minecraft:instrument" {
        return insert_inline_durability(payload).map(Some);
    }
    Ok(None)
}

pub fn denormalize_out(to: i32, name: &str, payload: Vec<u8>) -> Option<Vec<u8>> {
    let mut payload = payload;
    if to < 777 && name == "minecraft:instrument" {
        payload = strip_inline_durability(&payload).ok()?;
    }
    if to == 774 {
        if either_registry(name).is_some() {
            let mut w = Writer::with_capacity(payload.len() + 1);
            w.bool(true);
            w.bytes(&payload);
            return Some(w.into_vec());
        }
        if TAG_KEY_774.contains(&name) {
            let mut r = Reader::new(&payload);
            if r.varint().ok()? != 0 {
                return None;
            }
            return Some(r.rest().to_vec());
        }
        if name == "minecraft:blocks_attacks" {
            return blocks_attacks_to_774(&payload).ok();
        }
    }
    Some(payload)
}
