use crate::data;
use crate::wire::{Eof, R, Reader, Writer};
use rzmc_components::{comps, reg};
use rzmc_nbt::Tag;

fn either_registry(protocol: i32, name: &str) -> Option<&'static str> {
    match name {
        "minecraft:instrument" if (770..=774).contains(&protocol) => Some("instrument"),
        "minecraft:jukebox_playable" if protocol <= 774 => Some("jukebox_song"),
        "minecraft:provides_trim_material" if protocol <= 774 => Some("trim_material"),
        "minecraft:chicken/variant" if protocol <= 774 => Some("chicken_variant"),
        "minecraft:zombie_nautilus/variant" if protocol == 774 => Some("zombie_nautilus_variant"),
        _ => None,
    }
}

const TAG_KEY_774: &[&str] = &[
    "minecraft:provides_banner_patterns",
    "minecraft:damage_resistant",
];

fn plain_id_variant(name: &str) -> bool {
    matches!(
        name,
        "minecraft:chicken/variant" | "minecraft:zombie_nautilus/variant"
    )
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

const SILENT_SOUND: &str = "minecraft:intentionally_empty";

fn require_sound(r: &mut Reader, w: &mut Writer) -> R<()> {
    if r.bool()? {
        return copy_sound(r, w);
    }
    w.varint(0);
    w.str(SILENT_SOUND);
    w.bool(false);
    Ok(())
}

fn offer_sound(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.bool(true);
    copy_sound(r, w)
}

fn copy_consumable_start(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.f32(r.f32()?);
    w.varint(r.varint()?);
    Ok(())
}

fn rewrite_equippable(
    r: &mut Reader,
    w: &mut Writer,
    sound: fn(&mut Reader, &mut Writer) -> R<()>,
) -> R<()> {
    w.varint(r.varint()?);
    sound(r, w)?;
    for _ in 0..2 {
        let has = r.bool()?;
        w.bool(has);
        if has {
            w.str(r.str()?);
        }
    }
    let has = r.bool()?;
    w.bool(has);
    if has {
        copy_holder_set(r, w)?;
    }
    for _ in 0..5 {
        w.bool(r.bool()?);
    }
    sound(r, w)
}

pub fn latest_head(from: i32, name: &str, payload: &[u8]) -> R<Option<(Vec<u8>, usize)>> {
    if from < 779 {
        return Ok(None);
    }
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    match name {
        "minecraft:tooltip_display" => {
            r.bool()?;
        }
        "minecraft:consumable" => {
            copy_consumable_start(&mut r, &mut w)?;
            require_sound(&mut r, &mut w)?;
        }
        "minecraft:equippable" => rewrite_equippable(&mut r, &mut w, require_sound)?,
        _ => return Ok(None),
    }
    Ok(Some((w.into_vec(), r.pos)))
}

fn to_latest(name: &str, payload: Vec<u8>) -> R<Vec<u8>> {
    let mut r = Reader::new(&payload);
    let mut w = Writer::new();
    match name {
        "minecraft:tooltip_display" => w.bool(true),
        "minecraft:consumable" => {
            copy_consumable_start(&mut r, &mut w)?;
            offer_sound(&mut r, &mut w)?;
        }
        "minecraft:equippable" => rewrite_equippable(&mut r, &mut w, offer_sound)?,
        _ => return Ok(payload),
    }
    w.bytes(r.rest());
    Ok(w.into_vec())
}

pub const OLD_UNIT_COMPONENTS: &[&str] = &[
    "minecraft:hide_tooltip",
    "minecraft:hide_additional_tooltip",
    "minecraft:fire_resistant",
];

pub type Normalized = Option<(Option<Vec<u8>>, usize)>;

fn copy_bool(r: &mut Reader, w: &mut Writer) -> R<bool> {
    let v = r.bool()?;
    w.bool(v);
    Ok(v)
}

fn copy_varint(r: &mut Reader, w: &mut Writer) -> R<i32> {
    let v = r.varint()?;
    w.varint(v);
    Ok(v)
}

fn copy_f32(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.f32(r.f32()?);
    Ok(())
}

fn copy_str(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.str(r.str()?);
    Ok(())
}

fn copy_nbt(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.bytes(r.nbt_raw()?);
    Ok(())
}

fn count(r: &mut Reader) -> R<usize> {
    let n = r.varint()?;
    if !(0..=4096).contains(&n) {
        return Err(Eof);
    }
    Ok(n as usize)
}

fn effect_details(r: &mut Reader, w: &mut Writer, depth: u8) -> R<()> {
    copy_varint(r, w)?;
    copy_varint(r, w)?;
    for _ in 0..3 {
        copy_bool(r, w)?;
    }
    if copy_bool(r, w)? {
        if depth > 8 {
            return Err(Eof);
        }
        effect_details(r, w, depth + 1)?;
    }
    Ok(())
}

fn canonical_len(from: i32, id777: u16, payload: &[u8]) -> R<usize> {
    let mut slice = payload;
    reg::with_source(crate::rw::remap_for(from), || {
        comps::net_read(id777, &mut slice)
    })
    .map_err(|_| Eof)?;
    Ok(payload.len() - slice.len())
}

fn old_stack_in(from: i32, r: &mut Reader, n: i32, w: &mut Writer) -> R<()> {
    let item = r.varint()?;
    let added = count(r)?;
    let removed = count(r)?;
    let names = data::view(from, "data_component_type").ok_or(Eof)?;
    let mut kept = Writer::new();
    let mut kept_n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let name = names.name(cid.max(0) as u32).ok_or(Eof)?;
        if OLD_UNIT_COMPONENTS.contains(&name) {
            continue;
        }
        let id777 = comps::id_of(name).ok_or(Eof)?;
        let slice = &r.buf[r.pos..];
        let (bytes, used) = match normalize_in(from, name, slice)? {
            Some(done) => done,
            None => {
                let used = canonical_len(from, id777, slice)?;
                (Some(slice[..used].to_vec()), used)
            }
        };
        r.take(used)?;
        if let Some(b) = bytes {
            kept.varint(cid);
            kept.bytes(&b);
            kept_n += 1;
        }
    }
    let mut gone = Writer::new();
    for _ in 0..removed {
        copy_varint(r, &mut gone)?;
    }
    w.varint(item);
    w.varint(n);
    w.varint(kept_n);
    w.varint(removed as i32);
    w.bytes(&kept.buf);
    w.bytes(&gone.buf);
    Ok(())
}

fn old_stack_out(to: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let item = r.varint()?;
    let n = r.varint()?;
    let added = count(r)?;
    let removed = count(r)?;
    let names = data::view(to, "data_component_type").ok_or(Eof)?;
    let mut kept = Writer::new();
    let mut kept_n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let name = names.name(cid.max(0) as u32).ok_or(Eof)?;
        let id777 = comps::id_of(name).ok_or(Eof)?;
        let used = canonical_len(to, id777, &r.buf[r.pos..])?;
        let payload = r.take(used)?.to_vec();
        if let Some(b) = denormalize_out(to, name, payload) {
            kept.varint(cid);
            kept.bytes(&b);
            kept_n += 1;
        }
    }
    let mut gone = Writer::new();
    for _ in 0..removed {
        copy_varint(r, &mut gone)?;
    }
    w.varint(n);
    w.varint(item);
    w.varint(kept_n);
    w.varint(removed as i32);
    w.bytes(&kept.buf);
    w.bytes(&gone.buf);
    Ok(())
}

fn optional_old_stack_in(from: i32, r: &mut Reader, w: &mut Writer) -> R<bool> {
    let n = r.varint()?;
    if n <= 0 {
        return Ok(false);
    }
    old_stack_in(from, r, n, w)?;
    Ok(true)
}

fn old_instrument_in(from: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let marker = copy_varint(r, w)?;
    if marker != 0 {
        return Ok(());
    }
    copy_sound(r, w)?;
    let duration = if from <= 767 {
        r.varint()? as f32 / 20.0
    } else {
        r.f32()?
    };
    w.f32(duration);
    copy_f32(r, w)?;
    w.varint(0);
    copy_nbt(r, w)
}

fn old_instrument_out(to: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let marker = copy_varint(r, w)?;
    if marker != 0 {
        return Ok(());
    }
    copy_sound(r, w)?;
    let duration = r.f32()?;
    if to <= 767 {
        w.varint((duration * 20.0).round() as i32);
    } else {
        w.f32(duration);
    }
    copy_f32(r, w)?;
    r.varint()?;
    if to > 767 {
        copy_nbt(r, w)?;
    }
    Ok(())
}

fn predicate_prefix(r: &mut Reader, w: &mut Writer) -> R<()> {
    if copy_bool(r, w)? {
        copy_holder_set(r, w)?;
    }
    if copy_bool(r, w)? {
        let n = count(r)?;
        w.varint(n as i32);
        for _ in 0..n {
            copy_str(r, w)?;
            if copy_bool(r, w)? {
                copy_str(r, w)?;
            } else {
                for _ in 0..2 {
                    if copy_bool(r, w)? {
                        copy_str(r, w)?;
                    }
                }
            }
        }
    }
    if copy_bool(r, w)? {
        copy_nbt(r, w)?;
    }
    Ok(())
}

fn predicates_in(r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = count(r)?;
    w.varint(n as i32);
    for _ in 0..n {
        predicate_prefix(r, w)?;
        w.varint(0);
        w.varint(0);
    }
    Ok(())
}

fn predicates_out(r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = count(r)?;
    w.varint(n as i32);
    for _ in 0..n {
        predicate_prefix(r, w)?;
        if r.varint()? != 0 || r.varint()? != 0 {
            return Err(Eof);
        }
    }
    Ok(())
}

fn legacy_uuid(id: &str) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (half, seed) in [
        (0usize, 0xcbf2_9ce4_8422_2325u64),
        (1, 0x8422_2325_cbf2_9ce4),
    ] {
        let mut h = seed;
        for b in id.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        out[half * 8..half * 8 + 8].copy_from_slice(&h.to_be_bytes());
    }
    out
}

pub fn write_modifier_id(to: i32, id: &str, w: &mut Writer) {
    if to <= 766 {
        w.bytes(&legacy_uuid(id));
    } else {
        w.str(id);
    }
}

fn attributes_in(from: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = count(r)?;
    w.varint(n as i32);
    for _ in 0..n {
        copy_varint(r, w)?;
        if from <= 766 {
            let uuid = r.uuid()?;
            r.str()?;
            let hex: String = uuid.iter().map(|b| format!("{b:02x}")).collect();
            w.str(&format!("minecraft:{hex}"));
        } else {
            copy_str(r, w)?;
        }
        w.f64(r.f64()?);
        copy_varint(r, w)?;
        copy_varint(r, w)?;
        if from >= 771 {
            if copy_varint(r, w)? == 2 {
                copy_nbt(r, w)?;
            }
        } else {
            w.varint(0);
        }
    }
    if from <= 769 {
        r.bool()?;
    }
    Ok(())
}

fn attributes_out(to: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = count(r)?;
    w.varint(n as i32);
    for _ in 0..n {
        copy_varint(r, w)?;
        let id = r.str()?;
        write_modifier_id(to, id, w);
        if to <= 766 {
            w.str(id);
        }
        w.f64(r.f64()?);
        copy_varint(r, w)?;
        let slot = r.varint()?;
        w.varint(if to <= 769 && slot == 10 { 9 } else { slot });
        let display = r.varint()?;
        let text = if display == 2 {
            Some(r.nbt_raw()?)
        } else {
            None
        };
        if to >= 771 {
            w.varint(display);
            if let Some(t) = text {
                w.bytes(t);
            }
        }
    }
    if to <= 769 {
        w.bool(true);
    }
    Ok(())
}

fn old_properties(r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = count(r)?;
    w.varint(n as i32);
    for _ in 0..n {
        copy_str(r, w)?;
        copy_str(r, w)?;
        if copy_bool(r, w)? {
            copy_str(r, w)?;
        }
    }
    Ok(())
}

fn profile_in(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.bool(false);
    if copy_bool(r, w)? {
        copy_str(r, w)?;
    }
    if copy_bool(r, w)? {
        w.bytes(r.take(16)?);
    }
    old_properties(r, w)?;
    w.bytes(&[0; 4]);
    Ok(())
}

fn profile_out(r: &mut Reader, w: &mut Writer) -> R<()> {
    if r.bool()? {
        let id = r.take(16)?;
        let name = r.str()?;
        w.bool(true);
        w.str(name);
        w.bool(true);
        w.bytes(id);
    } else {
        if copy_bool(r, w)? {
            copy_str(r, w)?;
        }
        if copy_bool(r, w)? {
            w.bytes(r.take(16)?);
        }
    }
    old_properties(r, w)
}

fn typed_in(protocol: i32, registry: &str, r: &mut Reader, w: &mut Writer) -> R<bool> {
    let Tag::Compound(mut c) = r.nbt()? else {
        return Err(Eof);
    };
    let Some(Tag::String(id)) = c.remove("id") else {
        return Ok(false);
    };
    let full = if id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    };
    let Some(n) = data::view(protocol, registry).and_then(|v| v.id(&full)) else {
        return Ok(false);
    };
    w.varint(n as i32);
    w.nbt(&Tag::Compound(c));
    Ok(true)
}

fn typed_out(protocol: i32, registry: &str, r: &mut Reader, w: &mut Writer) -> R<bool> {
    let n = r.varint()?;
    let Tag::Compound(mut c) = r.nbt()? else {
        return Err(Eof);
    };
    let Some(name) = data::view(protocol, registry).and_then(|v| v.name(n.max(0) as u32)) else {
        return Ok(false);
    };
    c.insert("id", Tag::String(name.to_owned()));
    w.nbt(&Tag::Compound(c));
    Ok(true)
}

fn either_in(from: i32, reg_name: &str, name: &str, payload: &[u8]) -> R<(Vec<u8>, usize)> {
    let mut r = Reader::new(payload);
    let flag = r.bool()?;
    let mut w = Writer::new();
    if flag {
        if name == "minecraft:instrument" {
            old_instrument_in(from, &mut r, &mut w)?;
        } else if plain_id_variant(name) {
            copy_varint(&mut r, &mut w)?;
        } else if copy_varint(&mut r, &mut w)? == 0 {
            return Err(Eof);
        }
    } else {
        let key = r.str()?;
        let id = data::view(from, reg_name)
            .and_then(|v| v.id(key))
            .ok_or(Eof)?;
        w.varint(if plain_id_variant(name) {
            id as i32
        } else {
            id as i32 + 1
        });
    }
    Ok((w.into_vec(), r.pos))
}

fn old_layout_in(from: i32, name: &str, payload: &[u8]) -> R<Normalized> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    let mut keep = true;
    match name {
        "minecraft:use_remainder" if from <= 774 => {
            keep = optional_old_stack_in(from, &mut r, &mut w)?
        }
        "minecraft:charged_projectiles" | "minecraft:bundle_contents" if from <= 774 => {
            let n = count(&mut r)?;
            let mut body = Writer::new();
            let mut kept = 0;
            for _ in 0..n {
                kept += i32::from(optional_old_stack_in(from, &mut r, &mut body)?);
            }
            w.varint(kept);
            w.bytes(&body.buf);
        }
        "minecraft:container" if from <= 774 => {
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                let mut body = Writer::new();
                let present = optional_old_stack_in(from, &mut r, &mut body)?;
                w.bool(present);
                w.bytes(&body.buf);
            }
        }
        "minecraft:entity_data" if from <= 772 => {
            keep = typed_in(from, "entity_type", &mut r, &mut w)?
        }
        "minecraft:block_entity_data" if from <= 772 => {
            keep = typed_in(from, "block_entity_type", &mut r, &mut w)?
        }
        "minecraft:bees" if from <= 772 => {
            let n = count(&mut r)?;
            let mut body = Writer::new();
            let mut kept = 0;
            for _ in 0..n {
                let mut entry = Writer::new();
                let ok = typed_in(from, "entity_type", &mut r, &mut entry)?;
                copy_varint(&mut r, &mut entry)?;
                copy_varint(&mut r, &mut entry)?;
                if ok {
                    body.bytes(&entry.buf);
                    kept += 1;
                }
            }
            w.varint(kept);
            w.bytes(&body.buf);
        }
        "minecraft:profile" if from <= 772 => profile_in(&mut r, &mut w)?,
        "minecraft:unbreakable" if from <= 769 => {
            r.bool()?;
        }
        "minecraft:enchantments" | "minecraft:stored_enchantments" if from <= 769 => {
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                copy_varint(&mut r, &mut w)?;
                copy_varint(&mut r, &mut w)?;
            }
            r.bool()?;
        }
        "minecraft:dyed_color" if from <= 769 => {
            w.i32(r.i32()?);
            r.bool()?;
        }
        "minecraft:can_place_on" | "minecraft:can_break" if from <= 769 => {
            predicates_in(&mut r, &mut w)?;
            r.bool()?;
        }
        "minecraft:attribute_modifiers" if from <= 770 => attributes_in(from, &mut r, &mut w)?,
        "minecraft:custom_model_data" if from <= 768 => {
            let v = r.varint()?;
            w.varint(1);
            w.f32(v as f32);
            w.bytes(&[0; 3]);
        }
        "minecraft:food" if from <= 767 => {
            copy_varint(&mut r, &mut w)?;
            copy_f32(&mut r, &mut w)?;
            copy_bool(&mut r, &mut w)?;
            r.f32()?;
            if from == 767 && r.bool()? {
                optional_old_stack_in(from, &mut r, &mut Writer::new())?;
            }
            for _ in 0..count(&mut r)? {
                let mut skip = Writer::new();
                copy_varint(&mut r, &mut skip)?;
                effect_details(&mut r, &mut skip, 0)?;
                r.f32()?;
            }
        }
        "minecraft:trim" if from <= 769 => {
            for _ in 0..2 {
                if copy_varint(&mut r, &mut w)? == 0 {
                    return Err(Eof);
                }
            }
            r.bool()?;
        }
        "minecraft:jukebox_playable" if from <= 769 => {
            let (bytes, used) = either_in(from, "jukebox_song", name, payload)?;
            r.take(used)?;
            r.bool()?;
            w.bytes(&bytes);
        }
        "minecraft:potion_contents" if from <= 767 => {
            if copy_bool(&mut r, &mut w)? {
                copy_varint(&mut r, &mut w)?;
            }
            if copy_bool(&mut r, &mut w)? {
                w.i32(r.i32()?);
            }
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                copy_varint(&mut r, &mut w)?;
                effect_details(&mut r, &mut w, 0)?;
            }
            w.bool(false);
        }
        "minecraft:tool" if from <= 769 => {
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                copy_holder_set(&mut r, &mut w)?;
                if copy_bool(&mut r, &mut w)? {
                    copy_f32(&mut r, &mut w)?;
                }
                if copy_bool(&mut r, &mut w)? {
                    copy_bool(&mut r, &mut w)?;
                }
            }
            copy_f32(&mut r, &mut w)?;
            copy_varint(&mut r, &mut w)?;
            w.bool(true);
        }
        "minecraft:equippable" if from <= 770 => equippable_in(from, &mut r, &mut w)?,
        _ => return Ok(None),
    }
    Ok(Some((keep.then(|| w.into_vec()), r.pos)))
}

fn equippable_head(r: &mut Reader, w: &mut Writer) -> R<()> {
    copy_sound(r, w)?;
    for _ in 0..2 {
        if copy_bool(r, w)? {
            copy_str(r, w)?;
        }
    }
    if copy_bool(r, w)? {
        copy_holder_set(r, w)?;
    }
    for _ in 0..3 {
        copy_bool(r, w)?;
    }
    Ok(())
}

fn equippable_in(from: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    copy_varint(r, w)?;
    equippable_head(r, w)?;
    if from >= 770 {
        copy_bool(r, w)?;
    } else {
        w.bool(false);
    }
    w.bool(false);
    w.varint(0);
    w.str("minecraft:item.shears.snip");
    w.bool(false);
    Ok(())
}

fn equippable_out(to: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
    let slot = r.varint()?;
    w.varint(if to <= 769 && slot == 7 { 6 } else { slot });
    equippable_head(r, w)?;
    let interact = r.bool()?;
    if to >= 770 {
        w.bool(interact);
    }
    r.rest();
    Ok(())
}

fn old_layout_out(to: i32, name: &str, payload: &[u8]) -> R<Option<Option<Vec<u8>>>> {
    let mut r = Reader::new(payload);
    let mut w = Writer::new();
    let mut keep = true;
    match name {
        "minecraft:use_remainder" if to <= 774 => old_stack_out(to, &mut r, &mut w)?,
        "minecraft:charged_projectiles" | "minecraft:bundle_contents" if to <= 774 => {
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                old_stack_out(to, &mut r, &mut w)?;
            }
        }
        "minecraft:container" if to <= 774 => {
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                if r.bool()? {
                    old_stack_out(to, &mut r, &mut w)?;
                } else {
                    w.varint(0);
                }
            }
        }
        "minecraft:entity_data" if to <= 772 => {
            keep = typed_out(to, "entity_type", &mut r, &mut w)?
        }
        "minecraft:block_entity_data" if to <= 772 => {
            keep = typed_out(to, "block_entity_type", &mut r, &mut w)?
        }
        "minecraft:bees" if to <= 772 => {
            let n = count(&mut r)?;
            let mut body = Writer::new();
            let mut kept = 0;
            for _ in 0..n {
                let mut entry = Writer::new();
                let ok = typed_out(to, "entity_type", &mut r, &mut entry)?;
                copy_varint(&mut r, &mut entry)?;
                copy_varint(&mut r, &mut entry)?;
                if ok {
                    body.bytes(&entry.buf);
                    kept += 1;
                }
            }
            w.varint(kept);
            w.bytes(&body.buf);
        }
        "minecraft:profile" if to <= 772 => profile_out(&mut r, &mut w)?,
        "minecraft:unbreakable" if to <= 769 => w.bool(true),
        "minecraft:enchantments" | "minecraft:stored_enchantments" | "minecraft:dyed_color"
            if to <= 769 =>
        {
            w.bytes(payload);
            w.bool(true);
        }
        "minecraft:can_place_on" | "minecraft:can_break" if to <= 769 => {
            predicates_out(&mut r, &mut w)?;
            w.bool(true);
        }
        "minecraft:attribute_modifiers" if to <= 770 => attributes_out(to, &mut r, &mut w)?,
        "minecraft:custom_model_data" if to <= 768 => {
            if count(&mut r)? == 0 {
                keep = false;
            } else {
                w.varint(r.f32()? as i32);
            }
        }
        "minecraft:food" if to <= 767 => {
            w.bytes(payload);
            w.f32(1.6);
            if to == 767 {
                w.bool(false);
            }
            w.varint(0);
        }
        "minecraft:trim" if to <= 769 => {
            for _ in 0..2 {
                if copy_varint(&mut r, &mut w)? == 0 {
                    return Err(Eof);
                }
            }
            w.bool(true);
        }
        "minecraft:jukebox_playable" if to <= 769 => {
            w.bool(true);
            w.bytes(payload);
            w.bool(true);
        }
        "minecraft:potion_contents" if to <= 767 => {
            if copy_bool(&mut r, &mut w)? {
                copy_varint(&mut r, &mut w)?;
            }
            if copy_bool(&mut r, &mut w)? {
                w.i32(r.i32()?);
            }
            let n = count(&mut r)?;
            w.varint(n as i32);
            for _ in 0..n {
                copy_varint(&mut r, &mut w)?;
                effect_details(&mut r, &mut w, 0)?;
            }
        }
        "minecraft:tool" if to <= 769 => {
            w.bytes(&payload[..payload.len().checked_sub(1).ok_or(Eof)?])
        }
        "minecraft:equippable" if to <= 770 => equippable_out(to, &mut r, &mut w)?,
        "minecraft:consumable" if to <= 773 => {
            copy_f32(&mut r, &mut w)?;
            let anim = r.varint()?;
            w.varint(match anim {
                11 => 5,
                10 if to <= 768 => 0,
                a => a,
            });
            w.bytes(r.rest());
        }
        _ => return Ok(None),
    }
    Ok(Some(keep.then(|| w.into_vec())))
}

pub fn normalize_in(from: i32, name: &str, payload: &[u8]) -> R<Normalized> {
    if from >= 777 {
        return Ok(None);
    }
    if let Some(done) = old_layout_in(from, name, payload)? {
        return Ok(Some(done));
    }
    if let Some(reg_name) = either_registry(from, name) {
        let (bytes, used) = either_in(from, reg_name, name, payload)?;
        return Ok(Some((Some(bytes), used)));
    }
    if from <= 774 && from >= 768 && TAG_KEY_774.contains(&name) {
        let mut r = Reader::new(payload);
        let key = r.str()?;
        let mut w = Writer::new();
        w.varint(0);
        w.str(key);
        return Ok(Some((Some(w.into_vec()), r.pos)));
    }
    if from <= 774 && name == "minecraft:blocks_attacks" {
        return blocks_attacks_from_774(payload).map(|(b, u)| Some((Some(b), u)));
    }
    if name == "minecraft:instrument" {
        if from >= 775 {
            return insert_inline_durability(payload).map(|(b, u)| Some((Some(b), u)));
        }
        let mut r = Reader::new(payload);
        let mut w = Writer::new();
        old_instrument_in(from, &mut r, &mut w)?;
        return Ok(Some((Some(w.into_vec()), r.pos)));
    }
    Ok(None)
}

pub fn denormalize_out(to: i32, name: &str, payload: Vec<u8>) -> Option<Vec<u8>> {
    if to >= 779 {
        return to_latest(name, payload).ok();
    }
    if to >= 777 {
        return Some(payload);
    }
    if let Some(done) = old_layout_out(to, name, &payload).ok()? {
        return done;
    }
    let mut payload = payload;
    if name == "minecraft:instrument" {
        if to >= 775 {
            return strip_inline_durability(&payload).ok();
        }
        let mut r = Reader::new(&payload);
        let mut w = Writer::new();
        old_instrument_out(to, &mut r, &mut w).ok()?;
        payload = w.into_vec();
    }
    if either_registry(to, name).is_some() {
        let mut w = Writer::with_capacity(payload.len() + 1);
        w.bool(true);
        w.bytes(&payload);
        return Some(w.into_vec());
    }
    if to <= 774 && TAG_KEY_774.contains(&name) {
        let mut r = Reader::new(&payload);
        if r.varint().ok()? != 0 {
            return None;
        }
        return Some(r.rest().to_vec());
    }
    if to <= 774 && name == "minecraft:blocks_attacks" {
        return blocks_attacks_to_774(&payload).ok();
    }
    Some(payload)
}
