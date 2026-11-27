use crate::data::{self, MISSING};
use crate::wire::{Eof, R, Reader, Writer};
use washi_components::comps;
use washi_components::reg::{self, Remap};
use washi_nbt::Tag;

pub struct VersionRemap {
    pub protocol: i32,
}

static REMAPS: [VersionRemap; 4] = [
    VersionRemap { protocol: 774 },
    VersionRemap { protocol: 775 },
    VersionRemap { protocol: 776 },
    VersionRemap { protocol: 777 },
];

pub fn remap_for(protocol: i32) -> &'static VersionRemap {
    &REMAPS[(protocol.clamp(774, 777) - 774) as usize]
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
        if let Ok(nl) = washi_nbt::List::from_vec(kept) {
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

fn component_target_name(hop: Hop, name: &'static str) -> &'static str {
    if hop.from > hop.to && hop.to == 776 && name == "minecraft:attack_animation" {
        return "minecraft:swing_animation";
    }
    name
}

pub fn convert_stack(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let count = r.varint()?;
    if count <= 0 {
        w.varint(0);
        return Ok(());
    }
    let item = r.varint()?;
    let mapped = hop.reg("item", item).unwrap_or_else(|| {
        data::view(hop.to, "item").and_then(|v| v.id("minecraft:stone")).unwrap_or(1) as i32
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
        let id777 = comps::id_of(name).ok_or(Eof)?;
        let mut slice = &r.buf[r.pos..];
        let before = slice.len();
        let tag = match crate::compat::normalize_in(hop.from, name, slice)? {
            Some((bytes, used)) => {
                let mut norm = &bytes[..];
                let tag = reg::with_source(remap_for(hop.from), || comps::net_read(id777, &mut norm)).map_err(|_| Eof)?;
                r.pos += used;
                tag
            }
            None => {
                let tag = reg::with_source(remap_for(hop.from), || comps::net_read(id777, &mut slice)).map_err(|_| Eof)?;
                r.pos += before - slice.len();
                tag
            }
        };
        let mut tag = tag;
        let Some(to_id) = to_names.id(component_target_name(hop, name)) else { continue };
        if !component_keep(hop, name, &mut tag) {
            continue;
        }
        let mut payload = Vec::new();
        if reg::with_target(remap_for(hop.to), || comps::net_write(id777, &tag, &mut payload)).is_err() {
            continue;
        }
        let Some(payload) = crate::compat::denormalize_out(hop.to, name, payload) else { continue };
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

fn particle_substitute(name: &str) -> Option<(&'static str, Option<i32>)> {
    match name {
        "minecraft:orange_poplar_leaves" => Some(("minecraft:tinted_leaves", Some(0xFFDB7A2Au32 as i32))),
        "minecraft:yellow_poplar_leaves" => Some(("minecraft:tinted_leaves", Some(0xFFE5C13Au32 as i32))),
        "minecraft:red_poplar_leaves" => Some(("minecraft:tinted_leaves", Some(0xFFB5332Eu32 as i32))),
        _ => None,
    }
}

pub fn convert_particle(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<bool> {
    let id = r.varint()?;
    let name = particle_name(hop.from, id).ok_or(Eof)?;
    let mut data = Writer::new();
    let mut extra_color: Option<i32> = None;
    let mut target_name = name;
    if data::view(hop.to, "particle_type").and_then(|v| v.id(name)).is_none() {
        match particle_substitute(name) {
            Some((n, c)) if data::view(hop.to, "particle_type").and_then(|v| v.id(n)).is_some() => {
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
    let tid = data::view(hop.to, "particle_type").and_then(|v| v.id(target_name)).ok_or(Eof)?;
    w.varint(tid as i32);
    if let Some(c) = extra_color {
        w.i32(c);
    } else {
        w.bytes(&data.buf);
    }
    Ok(true)
}

fn particle_data(hop: Hop, name: &str, r: &mut Reader, w: &mut Writer) -> R<()> {
    match name {
        "minecraft:block" | "minecraft:block_marker" | "minecraft:falling_dust" | "minecraft:dust_pillar" | "minecraft:block_crumble"
        | "minecraft:geyser" | "minecraft:geyser_base" | "minecraft:geyser_poof" | "minecraft:geyser_plume" => {
            let s = r.varint()?;
            w.varint(hop.block_state(s));
        }
        "minecraft:dust" => {
            let c = r.i32()?;
            let s = r.f32()?;
            w.i32(c);
            w.f32(s);
        }
        "minecraft:dust_color_transition" => {
            let a = r.i32()?;
            let b = r.i32()?;
            let s = r.f32()?;
            w.i32(a);
            w.i32(b);
            w.f32(s);
        }
        "minecraft:entity_effect" | "minecraft:tinted_leaves" | "minecraft:flash" => {
            w.i32(r.i32()?);
        }
        "minecraft:effect" | "minecraft:instant_effect" => {
            let c = r.i32()?;
            let p = r.f32()?;
            w.i32(c);
            w.f32(p);
        }
        "minecraft:dragon_breath" | "minecraft:sculk_charge" => w.f32(r.f32()?),
        "minecraft:shriek" => w.varint(r.varint()?),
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
            w.varint(r.varint()?);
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
        "int" | "direction" | "pose" | "optional_unsigned_int" | "sniffer_state" | "armadillo_state" | "copper_golem_state"
        | "weathering_copper_state" | "humanoid_arm" | "dye_color" => w.varint(r.varint()?),
        "long" => w.varlong(r.varlong()?),
        "float" => w.f32(r.f32()?),
        "string" => pass_str(r, w)?,
        "component" => pass_nbt(r, w)?,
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
        "optional_living_entity_reference" => {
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
                w.varint(data::view(hop.to, "particle_type").and_then(|v| v.id("minecraft:entity_effect")).unwrap_or(0) as i32);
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
            w.varint(hop.reg_or("painting_variant", v - 1, 0) + 1);
        }
        s => {
            let Some(reg) = variant_registry(s) else { return Err(Eof) };
            let v = r.varint()?;
            w.varint(hop.reg_or(reg, v, 0));
        }
    }
    Ok(())
}

pub fn convert_entity_data(hop: Hop, entity_type: Option<&str>, r: &mut Reader, w: &mut Writer) -> R<()> {
    let plan = entity_type.map(|t| data::meta_plan(hop.from, hop.to, t.strip_prefix("minecraft:").unwrap_or(t)));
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
            None => data::serializer_id(hop.to, ser_name).map(|t| data::MetaEntry { to_index: index, from_serializer: ser as u8, to_serializer: t }),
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
