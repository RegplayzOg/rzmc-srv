use super::{HopTranslator, Pkt, silent_sound};
use crate::data::{self, Phase};
use crate::rw::{self, Hop, pass_bytes, pass_varint};
use crate::wire::{Eof, R, Reader, Writer};
use bytes::Bytes;
use rzmc_protocol::{Decode, LpVec3};

const SNEAK: u8 = 32;

fn map_type(hop: Hop, registry: &'static str, id: i32) -> R<i32> {
    hop.reg(registry, id).ok_or(Eof)
}

fn read_velocity(r: &mut Reader, lp: bool) -> R<[i16; 3]> {
    if !lp {
        return Ok([r.i16()?, r.i16()?, r.i16()?]);
    }
    let mut slice = &r.buf[r.pos..];
    let before = slice.len();
    let v = LpVec3::decode(&mut slice).map_err(|_| Eof)?.0;
    r.pos += before - slice.len();
    Ok([v.x, v.y, v.z].map(|c| (c.clamp(-3.9, 3.9) * 8000.0) as i16))
}

fn angle(degrees: f32) -> u8 {
    (degrees * 256.0 / 360.0).floor() as i32 as u8
}

fn pass_optional_vec(r: &mut Reader) -> R<Option<[f64; 3]>> {
    if r.bool()? {
        Ok(Some([r.f64()?, r.f64()?, r.f64()?]))
    } else {
        Ok(None)
    }
}

fn slot_packet(window: i8, slot: i16, stack: &[u8]) -> Pkt {
    let mut w = Writer::new();
    w.i8(window);
    w.varint(0);
    w.i16(slot);
    w.bytes(stack);
    Pkt::new("container_set_slot", w.into_vec())
}

fn boat_type(name: &str) -> Option<i32> {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    let wood = n
        .strip_suffix("_chest_boat")
        .or_else(|| n.strip_suffix("_chest_raft"))
        .or_else(|| n.strip_suffix("_boat"))
        .or_else(|| n.strip_suffix("_raft"))?;
    [
        "oak", "spruce", "birch", "jungle", "acacia", "cherry", "dark_oak", "mangrove", "bamboo",
    ]
    .iter()
    .position(|x| *x == wood)
    .map(|i| i as i32)
}

fn delimited_stack(
    hop: Hop,
    r: &mut Reader,
    w: &mut Writer,
    delimited_in: bool,
    delimited_out: bool,
) -> R<()> {
    if !delimited_in && !delimited_out {
        return rw::convert_stack(hop, r, w);
    }
    let count = r.varint()?;
    if count <= 0 {
        w.varint(0);
        return Ok(());
    }
    let item = r.varint()?;
    let added = r.varint()?;
    let removed = r.varint()?;
    if !(0..=4096).contains(&added) || !(0..=4096).contains(&removed) {
        return Err(Eof);
    }
    let single = |parts: &[u8], added: i32, removed: i32| -> R<Vec<u8>> {
        let mut s = Writer::new();
        s.varint(count);
        s.varint(item);
        s.varint(added);
        s.varint(removed);
        s.bytes(parts);
        rw::convert_stack_vec(hop, &s.buf)
    };
    let head = single(&[], 0, 0)?;
    let mut head = Reader::new(&head);
    head.varint()?;
    let mapped = head.varint()?;
    let mut kept = Writer::new();
    let mut kept_n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let mut part = Writer::new();
        part.varint(cid);
        if delimited_in {
            let len = r.len()?;
            part.bytes(r.take(len)?);
        } else {
            let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
            let name = from_names.name(cid.max(0) as u32).ok_or(Eof)?;
            let start = r.pos;
            rw::read_component(hop.from, name, r)?;
            part.bytes(&r.buf[start..r.pos]);
        }
        let out = single(&part.buf, 1, 0)?;
        let mut o = Reader::new(&out);
        o.varint()?;
        o.varint()?;
        if o.varint()? != 1 {
            continue;
        }
        o.varint()?;
        kept.varint(o.varint()?);
        let payload = o.rest();
        if delimited_out {
            kept.varint(payload.len() as i32);
        }
        kept.bytes(payload);
        kept_n += 1;
    }
    let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
    let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
    let mut gone = Writer::new();
    let mut gone_n = 0;
    for _ in 0..removed {
        let cid = r.varint()?;
        if let Some(t) = from_names
            .name(cid.max(0) as u32)
            .and_then(|n| to_names.id(n))
        {
            gone.varint(t as i32);
            gone_n += 1;
        }
    }
    w.varint(count);
    w.varint(mapped);
    w.varint(kept_n);
    w.varint(gone_n);
    w.bytes(&kept.buf);
    w.bytes(&gone.buf);
    Ok(())
}

fn hashed_from_stack(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let count = r.varint()?;
    if count <= 0 {
        w.bool(false);
        return Ok(());
    }
    let item = r.varint()?;
    let added = r.varint()?;
    let removed = r.varint()?;
    if !(0..=4096).contains(&added) || !(0..=4096).contains(&removed) {
        return Err(Eof);
    }
    let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
    let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
    let mut kept = Writer::new();
    let mut kept_n = 0;
    for _ in 0..added {
        let cid = r.varint()?;
        let name = from_names.name(cid.max(0) as u32).ok_or(Eof)?;
        let Some((id, tag)) = rw::read_component(hop.from, name, r)? else {
            continue;
        };
        if let Some(t) = to_names.id(name) {
            kept.varint(t as i32);
            kept.i32(rzmc_components::hashed::hash_of_component(id, &tag));
            kept_n += 1;
        }
    }
    let mut gone = Writer::new();
    let mut gone_n = 0;
    for _ in 0..removed {
        let cid = r.varint()?;
        if let Some(t) = from_names
            .name(cid.max(0) as u32)
            .and_then(|n| to_names.id(n))
        {
            gone.varint(t as i32);
            gone_n += 1;
        }
    }
    w.bool(true);
    w.varint(hop.reg("item", item).unwrap_or(item).max(0));
    w.varint(count);
    w.varint(kept_n);
    w.bytes(&kept.buf);
    w.varint(gone_n);
    w.bytes(&gone.buf);
    Ok(())
}

impl HopTranslator {
    pub(super) fn creative_slot(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_bytes(r, w, 2)?;
        delimited_stack(hop, r, w, hop.from >= 770, hop.to >= 770)
    }

    pub(super) fn old_down(
        &mut self,
        hop: Hop,
        name: &'static str,
        body: &Bytes,
        out: &mut Vec<Pkt>,
    ) -> R<bool> {
        let mut r = Reader::new(body);
        let mut w = Writer::with_capacity(body.len() + 16);
        let mut target = name;
        match name {
            "mount_screen_open" if hop.to <= 773 => {
                target = "horse_screen_open";
                if hop.to <= 767 {
                    w.u8(r.varint()? as u8);
                }
                w.bytes(r.rest());
            }
            "horse_screen_open" if hop.to <= 767 => {
                if hop.from >= 768 {
                    w.u8(r.varint()? as u8);
                }
                w.bytes(r.rest());
            }
            "add_entity" if hop.to <= 772 => {
                self.old_add_entity(hop, &mut r, out)?;
                return Ok(true);
            }
            "set_entity_motion" if hop.to <= 772 => {
                pass_varint(&mut r, &mut w)?;
                for v in read_velocity(&mut r, hop.from >= 773)? {
                    w.i16(v);
                }
            }
            "explode" if hop.to <= 772 => self.old_explode(hop, &mut r, &mut w)?,
            "set_default_spawn_position" if hop.to <= 772 && hop.from >= 773 => {
                r.str()?;
                pass_bytes(&mut r, &mut w, 8)?;
                pass_bytes(&mut r, &mut w, 4)?;
                r.f32()?;
            }
            "player_rotation" if hop.to <= 772 && hop.from >= 773 => {
                pass_bytes(&mut r, &mut w, 4)?;
                r.bool()?;
                pass_bytes(&mut r, &mut w, 4)?;
                r.bool()?;
            }
            "level_particles" if hop.to <= 772 => {
                w.bool(r.bool()?);
                if hop.from >= 769 {
                    let always = r.bool()?;
                    if hop.to >= 769 {
                        w.bool(always);
                    }
                }
                pass_bytes(&mut r, &mut w, 24 + 16 + 4)?;
                if !rw::convert_particle(hop, &mut r, &mut w)? {
                    return Ok(true);
                }
            }
            "player_chat" if hop.to <= 769 && hop.from >= 770 => {
                r.varint()?;
                w.bytes(r.rest());
            }
            "set_player_team" if hop.to <= 769 && hop.from >= 770 => {
                w.str(r.str()?);
                let mode = r.i8()?;
                w.i8(mode);
                if mode == 0 || mode == 2 {
                    w.bytes(r.nbt_raw()?);
                    pass_bytes(&mut r, &mut w, 1)?;
                    let visibility = r.varint()?;
                    let collision = r.varint()?;
                    w.str(match visibility {
                        1 => "never",
                        2 => "hideForOtherTeams",
                        3 => "hideForOwnTeam",
                        _ => "always",
                    });
                    w.str(match collision {
                        1 => "never",
                        2 => "pushOtherTeams",
                        3 => "pushOwnTeam",
                        _ => "always",
                    });
                }
                w.bytes(r.rest());
            }
            "player_info_update" if hop.to <= 768 => self.old_player_info(hop, &mut r, &mut w)?,
            "set_time" if hop.to == 767 && hop.from == 768 => {
                w.i64(r.i64()?);
                let day = r.i64()?;
                w.i64(if r.bool()? {
                    day
                } else if day == 0 {
                    -1
                } else {
                    -day
                });
            }
            "player_position" if hop.to <= 767 && hop.from >= 768 => {
                let id = r.varint()?;
                pass_bytes(&mut r, &mut w, 24)?;
                r.take(24)?;
                pass_bytes(&mut r, &mut w, 8)?;
                let flags = r.i32()?;
                w.u8((flags & 0x1F) as u8);
                w.varint(id);
            }
            "teleport_entity" | "entity_position_sync" if hop.to <= 767 && hop.from >= 768 => {
                target = "teleport_entity";
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 24)?;
                r.take(24)?;
                w.u8(angle(r.f32()?));
                w.u8(angle(r.f32()?));
                if name == "teleport_entity" && r.i32()? & 0x1F != 0 {
                    return Ok(true);
                }
                w.bool(r.bool()?);
            }
            "set_player_inventory" if hop.to <= 767 => {
                let slot = r.varint()?;
                let mut stack = Writer::new();
                rw::convert_stack(hop, &mut r, &mut stack)?;
                out.push(slot_packet(-2, slot as i16, &stack.buf));
                return Ok(true);
            }
            "set_cursor_item" if hop.to <= 767 => {
                let mut stack = Writer::new();
                rw::convert_stack(hop, &mut r, &mut stack)?;
                out.push(slot_packet(-1, -1, &stack.buf));
                return Ok(true);
            }
            "set_held_slot" if hop.to <= 767 => {
                target = "set_carried_item";
                w.u8(r.varint()? as u8);
            }
            "recipe_book_add"
            | "recipe_book_remove"
            | "recipe_book_settings"
            | "place_ghost_recipe"
                if hop.to <= 767 =>
            {
                return Ok(true);
            }
            "update_recipes" if hop.to <= 767 => w.varint(0),
            "projectile_power" if hop.to <= 766 => return Ok(true),
            "container_set_content" if hop.to <= 767 => {
                if hop.from >= 768 {
                    w.u8(r.varint()? as u8);
                } else {
                    w.u8(r.u8()?);
                }
                pass_varint(&mut r, &mut w)?;
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    rw::convert_stack(hop, &mut r, &mut w)?;
                }
                rw::convert_stack(hop, &mut r, &mut w)?;
            }
            "container_set_slot" if hop.to <= 767 => {
                if hop.from >= 768 {
                    w.u8(r.varint()? as u8);
                } else {
                    w.u8(r.u8()?);
                }
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 2)?;
                rw::convert_stack(hop, &mut r, &mut w)?;
            }
            "container_set_data" | "container_close" if hop.to <= 767 => {
                if hop.from >= 768 {
                    w.u8(r.varint()? as u8);
                }
                w.bytes(r.rest());
            }
            "cooldown" if hop.to <= 767 => {
                let item = if hop.from >= 768 {
                    let group = r.str()?;
                    data::view(hop.to, "item")
                        .and_then(|v| v.id(group))
                        .map(|i| i as i32)
                } else {
                    let id = r.varint()?;
                    hop.reg("item", id)
                };
                let Some(item) = item else { return Ok(true) };
                w.varint(item);
                pass_varint(&mut r, &mut w)?;
            }
            "update_attributes" if hop.to <= 766 => {
                pass_varint(&mut r, &mut w)?;
                let n = r.len()?;
                let mut kept = Writer::new();
                let mut count = 0;
                for _ in 0..n {
                    let id = r.varint()?;
                    let value = r.f64()?;
                    let mods = r.len()?;
                    let mut mw = Writer::new();
                    for _ in 0..mods {
                        let modifier = r.str()?;
                        crate::compat::write_modifier_id(hop.to, modifier, &mut mw);
                        pass_bytes(&mut r, &mut mw, 9)?;
                    }
                    if let Some(m) = hop.reg("attribute", id) {
                        kept.varint(m);
                        kept.f64(value);
                        kept.varint(mods as i32);
                        kept.bytes(&mw.buf);
                        count += 1;
                    }
                }
                w.varint(count);
                w.bytes(&kept.buf);
            }
            _ => return Ok(false),
        }
        out.push(Pkt::new(target, w.into_vec()));
        Ok(true)
    }

    fn old_add_entity(&mut self, hop: Hop, r: &mut Reader, out: &mut Vec<Pkt>) -> R<()> {
        let id = r.varint()?;
        let uuid = r.take(16)?;
        let ty = r.varint()?;
        let pos = r.take(24)?;
        let lp = hop.from >= 773;
        let (velocity, angles, extra) = if lp {
            let v = read_velocity(r, true)?;
            let angles = r.take(3)?;
            (v, angles, r.varint()?)
        } else {
            let angles = r.take(3)?;
            let extra = r.varint()?;
            (read_velocity(r, false)?, angles, extra)
        };
        let from_name = data::view(hop.from, "entity_type").and_then(|v| v.name(ty.max(0) as u32));
        let mapped = map_type(hop, "entity_type", ty)?;
        if let Some(n) = from_name {
            self.entities.insert(id, n);
        }
        if hop.to <= 769 && from_name == Some("minecraft:experience_orb") {
            let mut w = Writer::new();
            w.varint(id);
            w.bytes(pos);
            w.i16(1);
            out.push(Pkt::new("add_experience_orb", w.into_vec()));
            return Ok(());
        }
        let extra = if from_name == Some("minecraft:falling_block") {
            hop.block_state(extra)
        } else {
            extra
        };
        let mut w = Writer::new();
        w.varint(id);
        w.bytes(uuid);
        w.varint(mapped);
        w.bytes(pos);
        w.bytes(angles);
        w.varint(extra);
        for v in velocity {
            w.i16(v);
        }
        out.push(Pkt::new("add_entity", w.into_vec()));
        if hop.to <= 767
            && let Some(wood) = from_name.and_then(boat_type)
            && let Some(boat) =
                data::version(hop.to).and_then(|v| v.entities.iter().find(|e| e.0 == "boat"))
            && let Some((_, index, _)) = boat.1.iter().find(|f| f.0 == "DATA_ID_TYPE")
            && let Some(serializer) = data::serializer_id(hop.to, "int")
        {
            let mut m = Writer::new();
            m.varint(id);
            m.u8(*index);
            m.varint(i32::from(serializer));
            m.varint(wood);
            m.u8(0xFF);
            out.push(Pkt::new("set_entity_data", m.into_vec()));
        }
        Ok(())
    }

    fn legacy_explode(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_bytes(r, w, 28)?;
        let records = r.len()?;
        w.varint(records as i32);
        pass_bytes(r, w, records * 3)?;
        pass_bytes(r, w, 12)?;
        pass_varint(r, w)?;
        for _ in 0..2 {
            if !rw::convert_particle(hop, r, w)? {
                w.varint(
                    data::view(hop.to, "particle_type")
                        .and_then(|v| v.id("minecraft:poof"))
                        .unwrap_or(0) as i32,
                );
            }
        }
        self.sound_holder(hop, r, w)
    }

    fn old_explode(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        if hop.from <= 767 {
            return self.legacy_explode(hop, r, w);
        }
        let center = r.take(24)?;
        if hop.from >= 773 {
            r.take(8)?;
        }
        let knockback = pass_optional_vec(r)?;
        let mut particle = Writer::new();
        if !rw::convert_particle(hop, r, &mut particle)? {
            particle.varint(
                data::view(hop.to, "particle_type")
                    .and_then(|v| v.id("minecraft:poof"))
                    .unwrap_or(0) as i32,
            );
        }
        let mut sound = Writer::new();
        if self.sound_holder(hop, r, &mut sound).is_err() {
            silent_sound(&mut sound);
        }
        w.bytes(center);
        if hop.to >= 768 {
            w.bool(knockback.is_some());
            if let Some(k) = knockback {
                k.iter().for_each(|v| w.f64(*v));
            }
            w.bytes(&particle.buf);
        } else {
            w.f32(4.0);
            w.varint(0);
            knockback
                .unwrap_or_default()
                .iter()
                .for_each(|v| w.f32(*v as f32));
            w.varint(0);
            w.bytes(&particle.buf);
            w.bytes(&particle.buf);
        }
        w.bytes(&sound.buf);
        Ok(())
    }

    fn old_player_info(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let actions = r.u8()?;
        let mask = if hop.to <= 767 { 0x3F } else { 0x7F };
        w.u8(actions & mask);
        let n = r.len()?;
        w.varint(n as i32);
        for _ in 0..n {
            pass_bytes(r, w, 16)?;
            if actions & 0x01 != 0 {
                w.str(r.str()?);
                let props = r.len()?;
                w.varint(props as i32);
                for _ in 0..props {
                    w.str(r.str()?);
                    w.str(r.str()?);
                    let signed = r.bool()?;
                    w.bool(signed);
                    if signed {
                        w.str(r.str()?);
                    }
                }
            }
            if actions & 0x02 != 0 {
                let session = r.bool()?;
                w.bool(session);
                if session {
                    pass_bytes(r, w, 24)?;
                    for _ in 0..2 {
                        let len = r.len()?;
                        w.varint(len as i32);
                        pass_bytes(r, w, len)?;
                    }
                }
            }
            if actions & 0x04 != 0 {
                pass_varint(r, w)?;
            }
            if actions & 0x08 != 0 {
                pass_bytes(r, w, 1)?;
            }
            if actions & 0x10 != 0 {
                pass_varint(r, w)?;
            }
            if actions & 0x20 != 0 {
                let named = r.bool()?;
                w.bool(named);
                if named {
                    w.bytes(r.nbt_raw()?);
                }
            }
            if actions & 0x40 != 0 {
                let priority = r.varint()?;
                if mask & 0x40 != 0 {
                    w.varint(priority);
                }
            }
            if actions & 0x80 != 0 {
                r.bool()?;
            }
        }
        Ok(())
    }

    pub(super) fn old_up(
        &mut self,
        hop: Hop,
        phase: Phase,
        name: &'static str,
        body: &Bytes,
        out: &mut Vec<Pkt>,
    ) -> R<bool> {
        let mut r = Reader::new(body);
        let mut w = Writer::with_capacity(body.len() + 16);
        match name {
            "client_information" if hop.from == 767 => {
                w.bytes(r.rest());
                w.varint(0);
            }
            _ if phase != Phase::Play => return Ok(false),
            "move_vehicle" if hop.from == 768 => {
                w.bytes(r.rest());
                w.bool(false);
            }
            "chat" | "chat_command_signed" if hop.from == 769 => {
                w.bytes(r.rest());
                w.u8(0);
            }
            "container_click" if hop.from <= 769 => {
                let window = if hop.from <= 767 {
                    i32::from(r.u8()?)
                } else {
                    r.varint()?
                };
                if hop.to <= 767 {
                    w.u8(window as u8);
                } else {
                    w.varint(window);
                }
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 3)?;
                pass_varint(&mut r, &mut w)?;
                let convert: fn(Hop, &mut Reader, &mut Writer) -> R<()> = if hop.to >= 770 {
                    hashed_from_stack
                } else {
                    rw::convert_stack
                };
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    pass_bytes(&mut r, &mut w, 2)?;
                    convert(hop, &mut r, &mut w)?;
                }
                convert(hop, &mut r, &mut w)?;
            }
            "container_close" | "container_button_click" if hop.from == 767 => {
                w.varint(i32::from(r.u8()?));
                if name == "container_button_click" {
                    w.varint(i32::from(r.u8()?));
                }
            }
            "player_command" if hop.from == 767 => {
                let entity = r.varint()?;
                let action = r.varint()?;
                if action > 1 {
                    w.varint(entity);
                    w.varint(action);
                    w.bytes(r.rest());
                } else {
                    self.sneaking = action == 0;
                    out.push(Pkt::new(
                        "player_input",
                        vec![if self.sneaking { SNEAK } else { 0 }],
                    ));
                    return Ok(true);
                }
            }
            "player_command" if hop.from == 770 => {
                let entity = r.varint()?;
                let action = r.varint()?;
                if action < 2 {
                    return Ok(true);
                }
                w.varint(entity);
                w.varint(action - 2);
                w.bytes(r.rest());
            }
            "player_input" if hop.from == 767 => {
                let sideways = r.f32()?;
                let forward = r.f32()?;
                let old = r.u8()?;
                let mut flags = 0u8;
                for (bit, on) in [
                    (1, forward > 0.0),
                    (2, forward < 0.0),
                    (4, sideways > 0.0),
                    (8, sideways < 0.0),
                    (16, old & 1 != 0),
                    (SNEAK, old & 2 != 0 || self.sneaking),
                ] {
                    if on {
                        flags |= bit;
                    }
                }
                w.u8(flags);
            }
            "use_item_on" if hop.from == 767 => {
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 8)?;
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 13)?;
                w.bool(false);
                w.bytes(r.rest());
            }
            "use_item" if hop.from == 766 => {
                w.bytes(r.rest());
                w.f32(self.rotation.0);
                w.f32(self.rotation.1);
            }
            "move_player_rot" | "move_player_pos_rot" if hop.from == 766 => {
                if name == "move_player_pos_rot" {
                    r.take(24)?;
                }
                self.rotation = (r.f32()?, r.f32()?);
                return Ok(false);
            }
            "place_recipe" | "recipe_book_seen_recipe" if hop.from == 767 => return Ok(true),
            _ => return Ok(false),
        }
        out.push(Pkt::new(name, w.into_vec()));
        Ok(true)
    }
}
