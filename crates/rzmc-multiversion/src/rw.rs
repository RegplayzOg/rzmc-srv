use crate::data::{self, MISSING};
use crate::wire::{Eof, R, Reader, Writer};
use rzmc_components::comps;
use rzmc_components::reg::{self, Remap};
use rzmc_nbt::Tag;

pub struct VersionRemap {
    pub protocol: i32,
}

static REMAPS: [VersionRemap; 13] = [
    VersionRemap { protocol: 766 },
    VersionRemap { protocol: 767 },
    VersionRemap { protocol: 768 },
    VersionRemap { protocol: 769 },
    VersionRemap { protocol: 770 },
    VersionRemap { protocol: 771 },
    VersionRemap { protocol: 772 },
    VersionRemap { protocol: 773 },
    VersionRemap { protocol: 774 },
    VersionRemap { protocol: 775 },
    VersionRemap { protocol: 776 },
    VersionRemap { protocol: 777 },
    VersionRemap { protocol: 779 },
];

pub fn remap_for(protocol: i32) -> &'static VersionRemap {
    REMAPS
        .iter()
        .find(|remap| remap.protocol == protocol)
        .unwrap_or(&REMAPS[REMAPS.len() - 1])
}

impl Remap for VersionRemap {
    fn id_of(&self, registry: &str, name: &str) -> Option<u32> {
        let v = data::view(self.protocol, registry)?;
        v.id(name).or_else(|| {
            let short = registry.strip_prefix("minecraft:").unwrap_or(registry);
            data::substitute(short, name).and_then(|s| v.id(s))
        })
    }

    fn name_of(&self, registry: &str, id: u32) -> Option<&'static str> {
        data::view(self.protocol, registry)?.name(id)
    }
}

#[derive(Clone, Copy)]
pub struct Hop {
    pub from: i32,
    pub to: i32,
}

impl Hop {
    pub fn reg(&self, registry: &'static str, id: i32) -> Option<i32> {
        if id < 0 {
            return None;
        }
        data::map_id(self.from, self.to, registry, id as u32).map(|v| v as i32)
    }

    pub fn reg_or(&self, registry: &'static str, id: i32, default: i32) -> i32 {
        self.reg(registry, id).unwrap_or(default)
    }

    pub fn block_state(&self, id: i32) -> i32 {
        data::map_block_state(self.from, self.to, id.max(0) as u32) as i32
    }

    pub fn block_state_up(&self, id: i32) -> i32 {
        data::map_block_state(self.to, self.from, id.max(0) as u32) as i32
    }
}

pub fn pass_lpvec3(r: &mut Reader, w: &mut Writer) -> R<()> {
    let first = r.u8()?;
    w.u8(first);
    if first == 0 {
        return Ok(());
    }
    pass_bytes(r, w, 5)?;
    if first & 4 != 0 {
        pass_varint(r, w)?;
    }
    Ok(())
}

pub fn pass_varint(r: &mut Reader, w: &mut Writer) -> R<i32> {
    let v = r.varint()?;
    w.varint(v);
    Ok(v)
}

pub fn pass_bytes(r: &mut Reader, w: &mut Writer, n: usize) -> R<()> {
    w.bytes(r.take(n)?);
    Ok(())
}

pub fn pass_str(r: &mut Reader, w: &mut Writer) -> R<()> {
    let s = r.str()?;
    w.str(s);
    Ok(())
}

pub fn pass_nbt(r: &mut Reader, w: &mut Writer) -> R<()> {
    w.bytes(r.nbt_raw()?);
    Ok(())
}

pub fn pass_rest(r: &mut Reader, w: &mut Writer) {
    w.bytes(r.rest());
}

const DROP_776: &[&str] = &[
    "minecraft:interact_animation",
    "minecraft:pot_decorations",
    "minecraft:block_transformer",
    "minecraft:compostable",
    "minecraft:brewing_fuel",
    "minecraft:cooking_fuel",
    "minecraft:cushion/color",
    "minecraft:villager_food",
    "minecraft:provides_pottery_pattern",
    "minecraft:mob_visibility",
    "minecraft:sign_text_front",
    "minecraft:sign_text_back",
    "minecraft:waxed",
];

fn strip_teleport(tag: &mut Tag, key: &str) {
    if let Tag::Compound(c) = tag
        && let Some(Tag::List(l)) = c.get_mut(key)
    {
        let kept: Vec<Tag> = l
            .iter()
            .filter(|e| {
                if let Tag::Compound(ec) = e
                    && let Some(Tag::String(t)) = ec.get("type")
                {
                    return t != "minecraft:teleport_randomly" && t != "teleport_randomly";
                }
                true
            })
            .cloned()
            .collect();
        if let Ok(nl) = rzmc_nbt::List::from_vec(kept) {
            *l = nl;
        }
    }
}

fn component_keep(hop: Hop, name: &str, tag: &mut Tag) -> bool {
    let down = hop.from > hop.to;
    if down && hop.to == 776 && DROP_776.contains(&name) {
        return false;
    }
    if down && hop.to == 776 {
        if name == "minecraft:consumable" {
            strip_teleport(tag, "on_consume_effects");
        } else if name == "minecraft:death_protection" {
            strip_teleport(tag, "death_effects");
        }
    }
    true
}

fn old_unit_name(hop: Hop, name: &str, tag: &Tag) -> Option<&'static str> {
    if name == "minecraft:damage_resistant" && hop.to <= 767 {
        return Some("minecraft:fire_resistant");
    }
    if name == "minecraft:tooltip_display"
        && hop.to <= 769
        && let Tag::Compound(c) = tag
        && matches!(c.get("hide_tooltip"), Some(Tag::Byte(1)))
    {
        return Some("minecraft:hide_tooltip");
    }
    None
}

fn component_target_name(hop: Hop, name: &'static str) -> &'static str {
    if hop.from > hop.to && hop.to == 776 && name == "minecraft:attack_animation" {
        return "minecraft:swing_animation";
    }
    name
}

fn decode_component(from: i32, id777: u16, buf: &mut &[u8]) -> R<Tag> {
    reg::with_source(remap_for(from), || comps::net_read(id777, buf)).map_err(|_| Eof)
}

pub fn read_component(from: i32, name: &str, r: &mut Reader) -> R<Option<(u16, Tag)>> {
    if crate::compat::OLD_UNIT_COMPONENTS.contains(&name) {
        return Ok(None);
    }
    let Some(id777) = comps::id_of(name) else {
        if name == "minecraft:dispense_behavior" {
            r.nbt_raw()?;
            return Ok(None);
        }
        return Err(Eof);
    };
    let mut slice = &r.buf[r.pos..];
    let before = slice.len();
    let tag = if let Some((bytes, used)) = crate::compat::normalize_in(from, name, slice)? {
        let Some(bytes) = bytes else {
            r.take(used)?;
            return Ok(None);
        };
        let tag = decode_component(from, id777, &mut &bytes[..])?;
        r.pos += used;
        tag
    } else if let Some((head, used)) = crate::compat::latest_head(from, name, slice)? {
        let joined = [&head[..], &slice[used..]].concat();
        let mut rest = &joined[..];
        let tag = decode_component(from, id777, &mut rest)?;
        r.pos += (joined.len() - rest.len() + used)
            .checked_sub(head.len())
            .ok_or(Eof)?;
        tag
    } else {
        let tag = decode_component(from, id777, &mut slice)?;
        r.pos += before - slice.len();
        tag
    };
    Ok(Some((id777, tag)))
}

pub fn write_component(to: i32, name: &str, id777: u16, tag: &Tag) -> Option<Vec<u8>> {
    let mut payload = Vec::new();
    reg::with_target(remap_for(to), || comps::net_write(id777, tag, &mut payload)).ok()?;
    crate::compat::denormalize_out(to, name, payload)
}

pub fn convert_stack(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let count = r.varint()?;
    if count <= 0 {
        w.varint(0);
        return Ok(());
    }
    let item = r.varint()?;
    let mapped = hop.reg("item", item).unwrap_or_else(|| {
        data::view(hop.to, "item")
            .and_then(|v| v.id("minecraft:stone"))
            .unwrap_or(1) as i32
    });
    let added = r.varint()?;
    let removed = r.varint()?;
    if !(0..=4096).contains(&added) || !(0..=4096).contains(&removed) {
        return Err(Eof);
    }
    let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
    let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
    let mut kept: Vec<u8> = Vec::new();
    let mut kept_n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let name = from_names.name(cid.max(0) as u32).ok_or(Eof)?;
        if crate::compat::OLD_UNIT_COMPONENTS.contains(&name) {
            if let Some(to_id) = to_names.id(name) {
                let mut hdr = Writer::new();
                hdr.varint(to_id as i32);
                kept.extend_from_slice(&hdr.buf);
                kept_n += 1;
            }
            continue;
        }
        let Some((id777, mut tag)) = read_component(hop.from, name, r)? else {
            continue;
        };
        if let Some(unit) = old_unit_name(hop, name, &tag)
            && let Some(to_id) = to_names.id(unit)
        {
            let mut hdr = Writer::new();
            hdr.varint(to_id as i32);
            kept.extend_from_slice(&hdr.buf);
            kept_n += 1;
            continue;
        }
        let Some(to_id) = to_names.id(component_target_name(hop, name)) else {
            continue;
        };
        if !component_keep(hop, name, &mut tag) {
            continue;
        }
        let Some(payload) = write_component(hop.to, name, id777, &tag) else {
            continue;
        };
        let mut hdr = Writer::new();
        hdr.varint(to_id as i32);
        kept.extend_from_slice(&hdr.buf);
        kept.extend_from_slice(&payload);
        kept_n += 1;
    }
    let mut removed_ids = Vec::new();
    for _ in 0..removed {
        let cid = r.varint()?;
        if let Some(name) = from_names.name(cid.max(0) as u32)
            && let Some(t) = to_names.id(name)
        {
            removed_ids.push(t as i32);
        }
    }
    w.varint(count);
    w.varint(mapped);
    w.varint(kept_n);
    w.varint(removed_ids.len() as i32);
    w.bytes(&kept);
    for id in removed_ids {
        w.varint(id);
    }
    Ok(())
}

pub fn convert_stack_vec(hop: Hop, bytes: &[u8]) -> R<Vec<u8>> {
    let mut r = Reader::new(bytes);
    let mut w = Writer::new();
    convert_stack(hop, &mut r, &mut w)?;
    Ok(w.into_vec())
}

pub fn convert_hashed_stack(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let present = r.bool()?;
    w.bool(present);
    if !present {
        return Ok(());
    }
    let item = r.varint()?;
    w.varint(hop.reg("item", item).unwrap_or(item).max(0));
    pass_varint(r, w)?;
    let added = r.varint()?;
    if !(0..=4096).contains(&added) {
        return Err(Eof);
    }
    let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
    let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
    let mut kept = Writer::new();
    let mut n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let hash = r.i32()?;
        if let Some(name) = from_names.name(cid.max(0) as u32)
            && let Some(t) = to_names.id(name)
        {
            kept.varint(t as i32);
            kept.i32(hash);
            n += 1;
        }
    }
    let removed = r.varint()?;
    if !(0..=4096).contains(&removed) {
        return Err(Eof);
    }
    let mut rem = Writer::new();
    let mut rn = 0;
    for _ in 0..removed {
        let cid = r.varint()?;
        if let Some(name) = from_names.name(cid.max(0) as u32)
            && let Some(t) = to_names.id(name)
        {
            rem.varint(t as i32);
            rn += 1;
        }
    }
    w.varint(n);
    w.bytes(&kept.buf);
    w.varint(rn);
    w.bytes(&rem.buf);
    Ok(())
}

fn particle_name(protocol: i32, id: i32) -> Option<&'static str> {
    data::view(protocol, "particle_type")?.name(id.max(0) as u32)
}

fn particle_substitute(to: i32, name: &str) -> Option<(&'static str, Option<i32>)> {
    match name {
        "minecraft:copper_fire_flame" => Some(("minecraft:flame", None)),
        "minecraft:firefly" => Some(("minecraft:end_rod", None)),
        "minecraft:block_crumble" => Some(("minecraft:block", None)),
        "minecraft:tinted_leaves" => Some(("minecraft:cherry_leaves", None)),
        "minecraft:pale_oak_leaves" if to >= 770 => {
            Some(("minecraft:tinted_leaves", Some(0xFF80_8C80u32 as i32)))
        }
        "minecraft:pale_oak_leaves" => Some(("minecraft:cherry_leaves", None)),
        "minecraft:orange_poplar_leaves"
        | "minecraft:yellow_poplar_leaves"
        | "minecraft:red_poplar_leaves"
            if to <= 769 =>
        {
            Some(("minecraft:cherry_leaves", None))
        }
        "minecraft:orange_poplar_leaves" => {
            Some(("minecraft:tinted_leaves", Some(0xFFDB7A2Au32 as i32)))
        }
        "minecraft:yellow_poplar_leaves" => {
            Some(("minecraft:tinted_leaves", Some(0xFFE5C13Au32 as i32)))
        }
        "minecraft:red_poplar_leaves" => {
            Some(("minecraft:tinted_leaves", Some(0xFFB5332Eu32 as i32)))
        }
        "minecraft:freezing" => Some(("minecraft:snowflake", None)),
        _ => None,
    }
}

pub fn convert_particle(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<bool> {
    let id = r.varint()?;
    let name = particle_name(hop.from, id).ok_or(Eof)?;
    let mut data = Writer::new();
    let mut extra_color: Option<i32> = None;
    let mut target_name = name;
    if data::view(hop.to, "particle_type")
        .and_then(|v| v.id(name))
        .is_none()
    {
        match particle_substitute(hop.to, name) {
            Some((n, c))
                if data::view(hop.to, "particle_type")
                    .and_then(|v| v.id(n))
                    .is_some() =>
            {
                target_name = n;
                extra_color = c;
            }
            _ => {
                particle_data(hop, name, r, &mut data)?;
                return Ok(false);
            }
        }
    }
    particle_data(hop, name, r, &mut data)?;
    let tid = data::view(hop.to, "particle_type")
        .and_then(|v| v.id(target_name))
        .ok_or(Eof)?;
    w.varint(tid as i32);
    if let Some(c) = extra_color {
        w.i32(c);
    } else if target_name == name || target_name == "minecraft:block" {
        w.bytes(&data.buf);
    }
    Ok(true)
}

fn read_dust_color(from: i32, r: &mut Reader) -> R<i32> {
    if from >= 768 {
        return r.i32();
    }
    let mut c = 0i32;
    for _ in 0..3 {
        c = (c << 8) | (r.f32()?.clamp(0.0, 1.0) * 255.0).round() as i32;
    }
    Ok(c)
}

fn write_dust_color(to: i32, c: i32, w: &mut Writer) {
    if to >= 768 {
        w.i32(c);
        return;
    }
    for shift in [16, 8, 0] {
        w.f32(((c >> shift) & 0xFF) as f32 / 255.0);
    }
}

fn particle_data(hop: Hop, name: &str, r: &mut Reader, w: &mut Writer) -> R<()> {
    match name {
        "minecraft:block"
        | "minecraft:block_marker"
        | "minecraft:falling_dust"
        | "minecraft:dust_pillar"
        | "minecraft:block_crumble"
        | "minecraft:geyser"
        | "minecraft:geyser_base"
        | "minecraft:geyser_poof"
        | "minecraft:geyser_plume" => {
            let s = r.varint()?;
            w.varint(hop.block_state(s));
        }
        "minecraft:dust" => {
            let c = read_dust_color(hop.from, r)?;
            let scale = r.f32()?;
            write_dust_color(hop.to, c, w);
            w.f32(scale);
        }
        "minecraft:dust_color_transition" => {
            let a = read_dust_color(hop.from, r)?;
            let b = read_dust_color(hop.from, r)?;
            let scale = r.f32()?;
            write_dust_color(hop.to, a, w);
            write_dust_color(hop.to, b, w);
            w.f32(scale);
        }
        "minecraft:entity_effect" | "minecraft:tinted_leaves" => {
            w.i32(r.i32()?);
        }
        "minecraft:flash" if hop.from >= 773 => {
            let c = r.i32()?;
            if hop.to >= 773 {
                w.i32(c);
            }
        }
        "minecraft:effect" | "minecraft:instant_effect" if hop.from >= 773 => {
            let c = r.i32()?;
            let p = r.f32()?;
            if hop.to >= 773 {
                w.i32(c);
                w.f32(p);
            }
        }
        "minecraft:dragon_breath" if hop.from >= 773 => {
            let p = r.f32()?;
            if hop.to >= 773 {
                w.f32(p);
            }
        }
        "minecraft:sculk_charge" => w.f32(r.f32()?),
        "minecraft:shriek" => w.varint(r.varint()?),
        "minecraft:current_down" | "minecraft:bubble_column_up" if hop.from >= 779 => {
            r.f32()?;
        }
        "minecraft:item" => convert_stack(hop, r, w)?,
        "minecraft:vibration" => {
            let kind = pass_varint(r, w)?;
            if kind == 0 {
                w.i64(r.i64()?);
            } else {
                w.varint(r.varint()?);
                w.f32(r.f32()?);
            }
            w.varint(r.varint()?);
        }
        "minecraft:trail" => {
            for _ in 0..3 {
                w.f64(r.f64()?);
            }
            w.i32(r.i32()?);
            if hop.from >= 769 {
                let duration = r.varint()?;
                if hop.to >= 769 {
                    w.varint(duration);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn convert_particle_vec(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = r.len()?;
    let mut tmp = Writer::new();
    let mut kept = 0;
    for _ in 0..n {
        if convert_particle(hop, r, &mut tmp)? {
            kept += 1;
        }
    }
    w.varint(kept);
    w.bytes(&tmp.buf);
    Ok(())
}

fn variant_registry(serializer: &str) -> Option<&'static str> {
    Some(match serializer {
        "cat_variant" => "cat_variant",
        "cat_sound_variant" => "cat_sound_variant",
        "cow_variant" => "cow_variant",
        "cow_sound_variant" => "cow_sound_variant",
        "wolf_variant" => "wolf_variant",
        "wolf_sound_variant" => "wolf_sound_variant",
        "frog_variant" => "frog_variant",
        "pig_variant" => "pig_variant",
        "pig_sound_variant" => "pig_sound_variant",
        "chicken_variant" => "chicken_variant",
        "chicken_sound_variant" => "chicken_sound_variant",
        "zombie_nautilus_variant" => "zombie_nautilus_variant",
        _ => return None,
    })
}

pub fn convert_meta_value(hop: Hop, serializer: &str, r: &mut Reader, w: &mut Writer) -> R<()> {
    match serializer {
        "byte" | "boolean" => w.u8(r.u8()?),
        "int"
        | "direction"
        | "pose"
        | "optional_unsigned_int"
        | "sniffer_state"
        | "armadillo_state"
        | "copper_golem_state"
        | "weathering_copper_state"
        | "humanoid_arm"
        | "dye_color" => w.varint(r.varint()?),
        "long" => w.varlong(r.varlong()?),
        "float" => w.f32(r.f32()?),
        "string" => pass_str(r, w)?,
        "component" | "compound_tag" => pass_nbt(r, w)?,
        "resolvable_profile" => {
            let id = comps::id_of("minecraft:profile").ok_or(Eof)?;
            let mut slice = &r.buf[r.pos..];
            let before = slice.len();
            comps::net_read(id, &mut slice).map_err(|_| Eof)?;
            w.bytes(r.take(before - slice.len())?);
        }
        "optional_component" => {
            let p = r.bool()?;
            w.bool(p);
            if p {
                pass_nbt(r, w)?;
            }
        }
        "item_stack" => convert_stack(hop, r, w)?,
        "rotations" | "vector3" => pass_bytes(r, w, 12)?,
        "quaternion" => pass_bytes(r, w, 16)?,
        "block_pos" => pass_bytes(r, w, 8)?,
        "optional_block_pos" => {
            let p = r.bool()?;
            w.bool(p);
            if p {
                pass_bytes(r, w, 8)?;
            }
        }
        "optional_living_entity_reference" | "optional_uuid" => {
            let p = r.bool()?;
            w.bool(p);
            if p {
                pass_bytes(r, w, 16)?;
            }
        }
        "block_state" => {
            let s = r.varint()?;
            w.varint(hop.block_state(s));
        }
        "optional_block_state" => {
            let s = r.varint()?;
            w.varint(if s == 0 { 0 } else { hop.block_state(s) });
        }
        "particle" => {
            if !convert_particle(hop, r, w)? {
                w.varint(
                    data::view(hop.to, "particle_type")
                        .and_then(|v| v.id("minecraft:entity_effect"))
                        .unwrap_or(0) as i32,
                );
                w.i32(0);
            }
        }
        "particles" => convert_particle_vec(hop, r, w)?,
        "villager_data" => {
            let t = r.varint()?;
            let p = r.varint()?;
            let l = r.varint()?;
            w.varint(hop.reg_or("villager_type", t, 0));
            w.varint(hop.reg_or("villager_profession", p, 0));
            w.varint(l);
        }
        "optional_global_pos" => {
            let p = r.bool()?;
            w.bool(p);
            if p {
                pass_str(r, w)?;
                pass_bytes(r, w, 8)?;
            }
        }
        "painting_variant" => {
            let v = r.varint()?;
            if v == 0 {
                return Err(Eof);
            }
            let mapped = hop.reg_or("painting_variant", v - 1, 0);
            w.varint(if hop.to <= 766 { mapped } else { mapped + 1 });
        }
        s => {
            let Some(reg) = variant_registry(s) else {
                return Err(Eof);
            };
            let mut v = r.varint()?;
            let holder = reg == "wolf_variant";
            if holder && hop.from <= 769 {
                if v == 0 {
                    return Err(Eof);
                }
                v -= 1;
            }
            let mapped = hop.reg_or(reg, v, 0);
            w.varint(if holder && hop.to <= 769 {
                mapped + 1
            } else {
                mapped
            });
        }
    }
    Ok(())
}

pub fn convert_entity_data(
    hop: Hop,
    entity_type: Option<&str>,
    r: &mut Reader,
    w: &mut Writer,
) -> R<()> {
    let plan = entity_type
        .map(|t| data::meta_plan(hop.from, hop.to, t.strip_prefix("minecraft:").unwrap_or(t)));
    loop {
        let index = r.u8()?;
        if index == 0xFF {
            w.u8(0xFF);
            return Ok(());
        }
        let ser = r.varint()?;
        let ser_name = data::serializer_name(hop.from, ser.clamp(0, 255) as u8).ok_or(Eof)?;
        let mut value = Writer::new();
        convert_meta_value(hop, ser_name, r, &mut value)?;
        let entry = match plan {
            Some(p) => p.entries.get(&index).copied(),
            None => data::serializer_id(hop.to, ser_name).map(|t| data::MetaEntry {
                to_index: index,
                from_serializer: ser as u8,
                to_serializer: t,
            }),
        };
        if let Some(e) = entry
            && e.from_serializer == ser as u8
        {
            w.u8(e.to_index);
            w.varint(i32::from(e.to_serializer));
            w.bytes(&value.buf);
        }
    }
}

pub fn map_missing(v: u32) -> Option<u32> {
    if v == MISSING { None } else { Some(v) }
}
