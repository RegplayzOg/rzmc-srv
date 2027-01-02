use crate::chunk::{self, ChunkCtx};
use crate::data::{self, Dir, Phase};
use crate::rw::{self, Hop, pass_bytes, pass_lpvec3, pass_nbt, pass_str, pass_varint};
use crate::wire::{Eof, R, Reader, Writer};
use bytes::Bytes;
use std::collections::HashMap;

#[path = "old.rs"]
mod old;

pub struct Pkt {
    pub name: &'static str,
    pub body: Bytes,
}

impl Pkt {
    pub fn new(name: &'static str, body: Vec<u8>) -> Self {
        Self {
            name,
            body: Bytes::from(body),
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.next().max(1e-12);
        let u2 = self.next();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

pub struct HopTranslator {
    pub hi: i32,
    pub lo: i32,
    entities: HashMap<i32, &'static str>,
    min_y: i32,
    gamemode: i32,
    brewing_window: Option<i32>,
    pending_teleport: Option<i32>,
    game_time: i64,
    day_time: i64,
    advance_time: bool,
    sneaking: bool,
    rotation: (f32, f32),
    rng: Rng,
}

static MALFORMED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
static MALFORMED_SAMPLES: std::sync::Mutex<Vec<(String, Vec<u8>)>> =
    std::sync::Mutex::new(Vec::new());

fn note_malformed(hi: i32, lo: i32, dir: &str, name: &str, body: &[u8]) {
    if let Ok(mut v) = MALFORMED.lock()
        && v.len() < 100_000
    {
        v.push(format!("{hi}->{lo} {dir} {name}"));
    }
    if let Ok(mut m) = MALFORMED_SAMPLES.lock()
        && m.len() < 64
    {
        m.push((format!("{hi}->{lo} {dir} {name}"), body.to_vec()));
    }
}

pub fn take_malformed_samples() -> Vec<(String, Vec<u8>)> {
    MALFORMED_SAMPLES
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

pub fn take_malformed() -> Vec<String> {
    MALFORMED
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

fn new777(hop: Hop) -> bool {
    hop.from == 777 && crate::vanilla_26_3_layouts()
}

fn vanilla_replacement(
    hop: Hop,
    registry: &str,
    tag: &str,
    names: &[&'static str],
) -> Option<&'static [&'static str]> {
    let from = data::vanilla_tag(hop.from, registry, tag)?;
    let to = data::vanilla_tag(hop.to, registry, tag)?;
    if from.len() != names.len() {
        return None;
    }
    let mut sorted: Vec<&str> = names.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() == from.len() && sorted.iter().zip(from.iter()).all(|(a, b)| a == b) {
        Some(to)
    } else {
        None
    }
}

fn silent_sound(w: &mut Writer) {
    w.varint(0);
    w.str("minecraft:intentionally_empty");
    w.bool(false);
}

fn explosion_particles(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let n = r.len()?;
    let mut tmp = Writer::new();
    let mut kept = 0;
    for _ in 0..n {
        let ok = rw::convert_particle(hop, r, &mut tmp)?;
        let scaling = r.f32()?;
        let speed = r.f32()?;
        let weight = r.varint()?;
        if ok {
            tmp.f32(scaling);
            tmp.f32(speed);
            tmp.varint(weight);
            kept += 1;
        }
    }
    w.varint(kept);
    w.bytes(&tmp.buf);
    Ok(())
}

fn position_sync_from_latest(r: &mut Reader, w: &mut Writer) -> R<()> {
    pass_varint(r, w)?;
    let path = pass_varint(r, w)?;
    if path == 0 {
        pass_bytes(r, w, 24)?;
    } else {
        let steps = r.len()?;
        w.varint(steps as i32);
        for _ in 0..steps {
            pass_bytes(r, w, 24)?;
            pass_varint(r, w)?;
        }
        r.bool()?;
    }
    pass_bytes(r, w, 8)?;
    r.f32()?;
    pass_bytes(r, w, 1)?;
    Ok(())
}

fn pass_bounds(r: &mut Reader, w: &mut Writer, width: usize) -> R<()> {
    let flags = r.u8()?;
    w.u8(flags);
    for bit in [1, 2] {
        if flags & bit != 0 {
            pass_bytes(r, w, width)?;
        }
    }
    Ok(())
}

fn latest_parser(name: &'static str, r: &mut Reader, w: &mut Writer) -> R<&'static str> {
    Ok(match name {
        "minecraft:bool" => "brigadier:bool",
        "minecraft:double" => {
            pass_bounds(r, w, 8)?;
            "brigadier:double"
        }
        "minecraft:long" => {
            pass_bounds(r, w, 8)?;
            "brigadier:long"
        }
        "minecraft:float" => {
            pass_bounds(r, w, 4)?;
            "brigadier:float"
        }
        "minecraft:integer" => {
            pass_bounds(r, w, 4)?;
            "brigadier:integer"
        }
        "minecraft:word" => {
            w.varint(0);
            "brigadier:string"
        }
        "minecraft:quoted_string" => {
            w.varint(1);
            "brigadier:string"
        }
        "minecraft:greedy_string" => {
            w.varint(2);
            "brigadier:string"
        }
        "minecraft:pattern" => {
            r.str()?;
            if r.bool()? {
                r.nbt_raw()?;
            }
            w.varint(1);
            "brigadier:string"
        }
        "minecraft:time" => {
            let flags = r.u8()?;
            let min = if flags & 1 != 0 { r.i32()? } else { i32::MIN };
            if flags & 2 != 0 {
                r.i32()?;
            }
            w.i32(min);
            name
        }
        "minecraft:entity" | "minecraft:score_holder" => {
            pass_bytes(r, w, 1)?;
            name
        }
        "minecraft:vec2" | "minecraft:vec3" => {
            r.bool()?;
            name
        }
        "minecraft:loot_table"
        | "minecraft:loot_predicate"
        | "minecraft:loot_modifier"
        | "minecraft:context_float_provider"
        | "minecraft:context_int_provider"
        | "minecraft:slot_source" => {
            r.varint()?;
            name
        }
        "minecraft:resource" | "minecraft:resource_or_tag" | "minecraft:resource_selector" => {
            pass_str(r, w)?;
            name
        }
        _ => name,
    })
}

fn name_min_y(name: &str) -> i32 {
    match name {
        "minecraft:overworld" | "minecraft:overworld_caves" => -64,
        _ => 0,
    }
}

impl HopTranslator {
    pub fn new(hi: i32, lo: i32) -> Self {
        Self {
            hi,
            lo,
            entities: HashMap::new(),
            min_y: -64,
            gamemode: 0,
            brewing_window: None,
            pending_teleport: None,
            game_time: 0,
            day_time: 0,
            advance_time: true,
            sneaking: false,
            rotation: (0.0, 0.0),
            rng: Rng(0x9E3779B97F4A7C15),
        }
    }

    fn down_hop(&self) -> Hop {
        Hop {
            from: self.hi,
            to: self.lo,
        }
    }

    fn up_hop(&self) -> Hop {
        Hop {
            from: self.lo,
            to: self.hi,
        }
    }

    pub fn down(&mut self, phase: Phase, name: &'static str, body: Bytes, out: &mut Vec<Pkt>) {
        let hop = self.down_hop();
        let result = self.down_inner(hop, phase, name, &body, out);
        if result.is_err() {
            tracing::debug!(
                "multiversion {}->{} dropped malformed clientbound {name}",
                self.hi,
                self.lo
            );
            note_malformed(self.hi, self.lo, "clientbound", name, &body);
        }
    }

    pub fn up(&mut self, phase: Phase, name: &'static str, body: Bytes, out: &mut Vec<Pkt>) {
        let hop = self.up_hop();
        let result = self.up_inner(hop, phase, name, &body, out);
        if result.is_err() {
            tracing::debug!(
                "multiversion {}->{} dropped malformed serverbound {name}",
                self.lo,
                self.hi
            );
            note_malformed(self.hi, self.lo, "serverbound", name, &body);
        }
    }

    fn exists_down(&self, phase: Phase, name: &str) -> bool {
        data::packet_id(self.lo, phase, Dir::Clientbound, name).is_some()
    }

    fn down_inner(
        &mut self,
        hop: Hop,
        phase: Phase,
        name: &'static str,
        body: &Bytes,
        out: &mut Vec<Pkt>,
    ) -> R<()> {
        let mut r = Reader::new(body);
        let mut w = Writer::with_capacity(body.len() + 16);
        let to_has = self.exists_down(phase, name);
        if crate::text::handles(phase, name) {
            if to_has {
                out.push(Pkt {
                    name,
                    body: crate::text::rewrite(hop.to, phase, name, body),
                });
            }
            return Ok(());
        }
        match (phase, name) {
            (Phase::Login, "login_finished") if hop.from >= 776 && hop.to == 775 => {
                if body.len() < 16 {
                    return Err(Eof);
                }
                out.push(Pkt {
                    name,
                    body: body.slice(..body.len() - 16),
                });
            }
            (Phase::Login, "login_finished") if hop.from >= 779 && hop.to <= 777 => {
                if body.is_empty() {
                    return Err(Eof);
                }
                out.push(Pkt {
                    name,
                    body: body.slice(..body.len() - 1),
                });
            }
            (Phase::Login, "login_finished") if hop.from >= 768 && hop.to <= 767 => {
                let mut b = body.to_vec();
                b.push(0);
                out.push(Pkt::new("game_profile", b));
            }
            (Phase::Login, "key") if hop.from >= 779 => out.push(Pkt {
                name: "hello",
                body: body.clone(),
            }),
            (Phase::Login, "setup_compression") if hop.from >= 779 => out.push(Pkt {
                name: "login_compression",
                body: body.clone(),
            }),
            (Phase::Configuration | Phase::Play, "transfer") if hop.from >= 779 => {
                pass_str(&mut r, &mut w)?;
                pass_varint(&mut r, &mut w)?;
                if to_has {
                    out.push(Pkt::new(name, w.into_vec()));
                }
            }
            (Phase::Configuration, "registry_data") => {
                let reg = r.str()?;
                let short = reg.strip_prefix("minecraft:").unwrap_or(reg);
                if !data::is_synced(hop.to, short) {
                    return Ok(());
                }
                let Some(view) = data::view(hop.to, short) else {
                    return Ok(());
                };
                w.str(reg);
                let n = r.len()?;
                let mut kept = Writer::new();
                let mut count = 0;
                for _ in 0..n {
                    let id = r.str()?;
                    let has = r.bool()?;
                    let nbt = if has { Some(r.nbt_raw()?) } else { None };
                    let full: String = if id.contains(':') {
                        id.to_owned()
                    } else {
                        format!("minecraft:{id}")
                    };
                    if view.id(&full).is_none()
                        && (!has || matches!(short, "test_environment" | "test_instance"))
                    {
                        continue;
                    }
                    kept.str(id);
                    kept.bool(has);
                    if let Some(b) = nbt {
                        kept.bytes(b);
                    }
                    count += 1;
                }
                w.varint(count);
                w.bytes(&kept.buf);
                out.push(Pkt::new(name, w.into_vec()));
            }
            (Phase::Configuration, "update_tags") | (Phase::Play, "update_tags") => {
                self.tags(hop, &mut r, &mut w)?;
                out.push(Pkt::new(name, w.into_vec()));
            }
            (Phase::Play, _) => {
                if hop.to > 773 || !self.old_down(hop, name, body, out)? {
                    self.play_down(hop, name, to_has, body, &mut r, &mut w, out)?;
                }
            }
            _ => {
                if to_has {
                    out.push(Pkt {
                        name,
                        body: body.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn tags(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let n = r.len()?;
        let mut kept = Writer::new();
        let mut kept_n = 0;
        let mut seen_regs: Vec<String> = Vec::new();
        for _ in 0..n {
            let reg = r.str()?;
            let short = reg.strip_prefix("minecraft:").unwrap_or(reg);
            let tags = r.len()?;
            let from_view = data::view(hop.from, short);
            let to_view = data::view(hop.to, short);
            let mut body = Writer::new();
            let mut tag_n = 0;
            let mut seen_tags: Vec<String> = Vec::new();
            for _ in 0..tags {
                let tag = r.str()?;
                let ids = r.len()?;
                let mut names: Vec<&'static str> = Vec::with_capacity(ids);
                let mut raw_ids = Vec::with_capacity(ids);
                for _ in 0..ids {
                    raw_ids.push(r.varint()?);
                }
                if to_view.is_none() {
                    continue;
                }
                seen_tags.push(tag.to_owned());
                if let Some(f) = from_view {
                    for id in &raw_ids {
                        if let Some(name) = f.name((*id).max(0) as u32) {
                            names.push(name);
                        }
                    }
                }
                let to = to_view.unwrap();
                let replacement = vanilla_replacement(hop, short, tag, &names);
                let mut mapped: Vec<i32> = Vec::with_capacity(names.len());
                match replacement {
                    Some(list) => {
                        for name in list {
                            if let Some(tid) = to.id(name) {
                                mapped.push(tid as i32);
                            }
                        }
                    }
                    None => {
                        for name in &names {
                            if let Some(tid) = to
                                .id(name)
                                .or_else(|| data::substitute(short, name).and_then(|s| to.id(s)))
                            {
                                mapped.push(tid as i32);
                            }
                        }
                    }
                }
                body.str(tag);
                body.varint(mapped.len() as i32);
                for m in mapped {
                    body.varint(m);
                }
                tag_n += 1;
            }
            if let Some(to) = to_view {
                if let Some(extra) = data::vanilla_tag_registry(hop.to, short) {
                    for (tag, list) in extra {
                        if seen_tags.iter().any(|t| t == tag)
                            || data::vanilla_tag(hop.from, short, tag).is_some()
                        {
                            continue;
                        }
                        body.str(tag);
                        let ids: Vec<i32> = list
                            .iter()
                            .filter_map(|n| to.id(n))
                            .map(|i| i as i32)
                            .collect();
                        body.varint(ids.len() as i32);
                        for i in ids {
                            body.varint(i);
                        }
                        tag_n += 1;
                    }
                }
                kept.str(reg);
                kept.varint(tag_n);
                kept.bytes(&body.buf);
                kept_n += 1;
                seen_regs.push(short.to_owned());
            }
        }
        if data::version(hop.from).is_some_and(|v| !v.tags.is_empty()) {
            if let Some(v) = data::version(hop.to) {
                for (reg, list) in v.tags {
                    if seen_regs.iter().any(|s| s == reg)
                        || data::vanilla_tag_registry(hop.from, reg).is_some()
                    {
                        continue;
                    }
                    let Some(to) = data::view(hop.to, reg) else {
                        continue;
                    };
                    kept.str(&format!("minecraft:{reg}"));
                    kept.varint(list.len() as i32);
                    for (tag, names) in list.iter() {
                        kept.str(tag);
                        let ids: Vec<i32> = names
                            .iter()
                            .filter_map(|n| to.id(n))
                            .map(|i| i as i32)
                            .collect();
                        kept.varint(ids.len() as i32);
                        for i in ids {
                            kept.varint(i);
                        }
                    }
                    kept_n += 1;
                }
            }
        }
        w.varint(kept_n);
        w.bytes(&kept.buf);
        Ok(())
    }

    fn spawn_info(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let dim = r.varint()?;
        if let Some(name) =
            data::view(hop.from, "dimension_type").and_then(|v| v.name(dim.max(0) as u32))
        {
            self.min_y = name_min_y(name);
        }
        w.varint(hop.reg_or("dimension_type", dim, dim));
        pass_str(r, w)?;
        if hop.from >= 779 {
            w.i64(0);
        } else {
            pass_bytes(r, w, 8)?;
        }
        if hop.from >= 777 && hop.to <= 776 {
            let gm = r.varint()?;
            self.gamemode = gm;
            w.u8(gm as u8);
            let prev = r.varint()?;
            w.i8(if prev == 0 { -1 } else { (prev - 1) as i8 });
        } else if hop.from >= 777 {
            self.gamemode = r.varint()?;
            w.varint(self.gamemode);
            pass_varint(r, w)?;
        } else {
            self.gamemode = i32::from(r.u8()?);
            w.u8(self.gamemode as u8);
            pass_bytes(r, w, 1)?;
        }
        if hop.from >= 779 {
            w.bool(false);
            pass_bytes(r, w, 1)?;
        } else {
            pass_bytes(r, w, 2)?;
        }
        let death = r.bool()?;
        w.bool(death);
        if death {
            pass_str(r, w)?;
            pass_bytes(r, w, 8)?;
        }
        pass_varint(r, w)?;
        if hop.from >= 768 {
            let sea_level = r.varint()?;
            if hop.to >= 768 {
                w.varint(sea_level);
            }
        }
        Ok(())
    }

    fn sound_holder(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let v = r.varint()?;
        if v == 0 {
            pass_str(r, w)?;
            let has = r.bool()?;
            w.bool(has);
            if has {
                pass_bytes(r, w, 4)?;
            }
            return Ok(());
        }
        let name = data::view(hop.from, "sound_event").and_then(|x| x.name((v - 1) as u32));
        let mapped = name.and_then(|n| data::view(hop.to, "sound_event").and_then(|t| t.id(n)));
        match (mapped, name) {
            (Some(id), _) => w.varint(id as i32 + 1),
            (None, Some(n)) => {
                w.varint(0);
                w.str(n);
                w.bool(false);
            }
            (None, None) => return Err(Eof),
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn play_down(
        &mut self,
        hop: Hop,
        name: &'static str,
        to_has: bool,
        body: &Bytes,
        r: &mut Reader,
        w: &mut Writer,
        out: &mut Vec<Pkt>,
    ) -> R<()> {
        match name {
            "explode" if hop.from >= 779 => self.explode_from_latest(hop, r, w)?,
            "entity_position_sync" if hop.from >= 779 => position_sync_from_latest(r, w)?,
            "move_entity_pos" | "move_entity_pos_rot" if hop.from >= 779 => {
                pass_varint(r, w)?;
                let props = pass_varint(r, w)?;
                if props as u32 >> 1 != 0 {
                    r.bool()?;
                }
                rw::pass_rest(r, w);
            }
            "level_particles" if hop.from >= 779 => {
                if !rw::convert_particle(hop, r, w)? {
                    return Ok(());
                }
                rw::pass_rest(r, w);
            }
            "login" => {
                let id = r.i32()?;
                w.i32(id);
                self.entities.insert(id, "minecraft:player");
                w.bool(r.bool()?);
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    pass_str(r, w)?;
                }
                for _ in 0..3 {
                    pass_varint(r, w)?;
                }
                pass_bytes(r, w, 3)?;
                self.spawn_info(hop, r, w)?;
                if hop.from >= 776 && hop.to == 775 {
                    r.bool()?;
                }
                pass_bytes(r, w, r.remaining())?;
            }
            "respawn" => {
                self.spawn_info(hop, r, w)?;
                pass_bytes(r, w, r.remaining())?;
            }
            "game_event" => {
                let ev = r.u8()?;
                let v = r.f32()?;
                if ev == 3 {
                    self.gamemode = (v + 0.5).floor() as i32;
                }
                w.u8(ev);
                w.f32(v);
            }
            "add_entity" => return self.add_entity(hop, r, w, out),
            "set_entity_data" => {
                let id = pass_varint(r, w)?;
                let ty = self.entities.get(&id).copied();
                rw::convert_entity_data(hop, ty, r, w)?;
            }
            "remove_entities" => {
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    let id = pass_varint(r, w)?;
                    self.entities.remove(&id);
                }
            }
            "level_chunk_with_light" => {
                let ctx = ChunkCtx { min_y: self.min_y };
                chunk::convert_chunk_body(hop, &ctx, r, w, hop.from == 776 && hop.to == 775)?;
            }
            "light_update" => {
                pass_varint(r, w)?;
                pass_varint(r, w)?;
                chunk::convert_light(hop, r, w)?;
                rw::pass_rest(r, w);
            }
            "block_update" => {
                pass_bytes(r, w, 8)?;
                let s = r.varint()?;
                w.varint(hop.block_state(s));
            }
            "section_blocks_update" => {
                pass_bytes(r, w, 8)?;
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    let v = r.varlong()?;
                    let state = (v >> 12) as i32;
                    let pos = v & 0xFFF;
                    w.varlong(((hop.block_state(state) as i64) << 12) | pos);
                }
            }
            "block_event" => {
                pass_bytes(r, w, 10)?;
                let b = r.varint()?;
                w.varint(hop.reg_or("block", b, 0));
            }
            "block_entity_data" => {
                pass_bytes(r, w, 8)?;
                let ty = r.varint()?;
                let Some(m) = hop.reg("block_entity_type", ty) else {
                    return Ok(());
                };
                w.varint(m);
                let nbt = r.nbt_opt()?;
                w.nbt_opt(nbt.map(|t| chunk::downgrade_block_entity(hop, t)).as_ref());
            }
            "level_event" => {
                let id = r.i32()?;
                let pos = r.i64()?;
                let data = r.i32()?;
                let global = r.bool()?;
                let data = match id {
                    2001 => hop.block_state(data),
                    1010 => hop.reg_or("item", data, data),
                    _ => data,
                };
                w.i32(id);
                w.i64(pos);
                w.i32(data);
                w.bool(global);
            }
            "level_particles" => return self.level_particles(hop, r, out),
            "sound" => {
                self.sound_holder(hop, r, w)?;
                pass_varint(r, w)?;
                pass_bytes(r, w, 12 + 8 + 8)?;
            }
            "sound_entity" => {
                self.sound_holder(hop, r, w)?;
                pass_varint(r, w)?;
                pass_varint(r, w)?;
                pass_bytes(r, w, 8 + 8)?;
            }
            "explode" => {
                pass_bytes(r, w, 32)?;
                let kb = r.bool()?;
                w.bool(kb);
                if kb {
                    pass_bytes(r, w, 24)?;
                }
                if !rw::convert_particle(hop, r, w)? {
                    w.varint(
                        data::view(hop.to, "particle_type")
                            .and_then(|v| v.id("minecraft:poof"))
                            .unwrap_or(0) as i32,
                    );
                }
                let mut sound = Writer::new();
                self.sound_holder(hop, r, &mut sound)?;
                let mut particles = Writer::new();
                explosion_particles(hop, r, &mut particles)?;
                if new777(hop) && !r.bool()? {
                    sound = Writer::new();
                    silent_sound(&mut sound);
                }
                w.bytes(&sound.buf);
                w.bytes(&particles.buf);
            }
            "open_screen" => {
                let window = pass_varint(r, w)?;
                let menu = r.varint()?;
                let Some(m) = hop.reg("menu", menu) else {
                    return Ok(());
                };
                w.varint(m);
                if hop.from == 777 {
                    let is_brewing = data::view(hop.from, "menu").and_then(|v| v.name(menu as u32))
                        == Some("minecraft:brewing_stand");
                    self.brewing_window = if is_brewing { Some(window) } else { None };
                }
                pass_bytes(r, w, r.remaining())?;
            }
            "container_set_data" => {
                let window = pass_varint(r, w)?;
                let slot = r.i16()?;
                w.i16(slot);
                if hop.from == 777 && slot >= 2 && self.brewing_window == Some(window) {
                    return Ok(());
                }
                pass_bytes(r, w, 2)?;
            }
            "open_sign_editor" if new777(hop) => {
                pass_bytes(r, w, 8)?;
                let slot = r.varint()?;
                w.bool(slot == 1);
            }
            "container_set_content" => {
                pass_varint(r, w)?;
                pass_varint(r, w)?;
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    rw::convert_stack(hop, r, w)?;
                }
                rw::convert_stack(hop, r, w)?;
            }
            "container_set_slot" => {
                pass_varint(r, w)?;
                pass_varint(r, w)?;
                pass_bytes(r, w, 2)?;
                rw::convert_stack(hop, r, w)?;
            }
            "set_cursor_item" => rw::convert_stack(hop, r, w)?,
            "set_player_inventory" => {
                pass_varint(r, w)?;
                rw::convert_stack(hop, r, w)?;
            }
            "set_equipment" => {
                pass_varint(r, w)?;
                loop {
                    let slot = r.u8()?;
                    w.u8(slot);
                    rw::convert_stack(hop, r, w)?;
                    if slot & 0x80 == 0 {
                        break;
                    }
                }
            }
            "merchant_offers" => self.merchant_offers(hop, r, w)?,
            "update_recipes" => self.update_recipes(hop, r, w)?,
            "recipe_book_add" => {
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    self.recipe_display_entry(hop, r, w)?;
                    pass_bytes(r, w, 1)?;
                }
                pass_bytes(r, w, 1)?;
            }
            "place_ghost_recipe" => {
                pass_varint(r, w)?;
                self.recipe_display(hop, r, w)?;
            }
            "update_attributes" => {
                pass_varint(r, w)?;
                let n = r.len()?;
                let mut tmp = Writer::new();
                let mut kept = 0;
                for _ in 0..n {
                    let id = r.varint()?;
                    let value = r.f64()?;
                    let mods = r.len()?;
                    let mut mw = Writer::new();
                    for _ in 0..mods {
                        pass_str(r, &mut mw)?;
                        pass_bytes(r, &mut mw, 9)?;
                    }
                    if let Some(m) = hop.reg("attribute", id) {
                        tmp.varint(m);
                        tmp.f64(value);
                        tmp.varint(mods as i32);
                        tmp.bytes(&mw.buf);
                        kept += 1;
                    }
                }
                w.varint(kept);
                w.bytes(&tmp.buf);
            }
            "update_mob_effect" => {
                pass_varint(r, w)?;
                let id = r.varint()?;
                let Some(m) = hop.reg("mob_effect", id) else {
                    return Ok(());
                };
                w.varint(m);
                pass_bytes(r, w, r.remaining())?;
            }
            "remove_mob_effect" => {
                pass_varint(r, w)?;
                let id = r.varint()?;
                let Some(m) = hop.reg("mob_effect", id) else {
                    return Ok(());
                };
                w.varint(m);
            }
            "award_stats" => {
                let n = r.len()?;
                let mut tmp = Writer::new();
                let mut kept = 0;
                for _ in 0..n {
                    let cat = r.varint()?;
                    let stat = r.varint()?;
                    let value = r.varint()?;
                    let cname =
                        data::view(hop.from, "stat_type").and_then(|v| v.name(cat.max(0) as u32));
                    let (Some(cname), Some(ncat)) = (cname, hop.reg("stat_type", cat)) else {
                        continue;
                    };
                    let registry: &'static str = match cname {
                        "minecraft:mined" => "block",
                        "minecraft:killed" | "minecraft:killed_by" => "entity_type",
                        "minecraft:custom" => "custom_stat",
                        _ => "item",
                    };
                    if let Some(ns) = hop.reg(registry, stat) {
                        tmp.varint(ncat);
                        tmp.varint(ns);
                        tmp.varint(value);
                        kept += 1;
                    }
                }
                w.varint(kept);
                w.bytes(&tmp.buf);
            }
            "damage_event" => {
                pass_varint(r, w)?;
                let t = r.varint()?;
                w.varint(hop.reg_or("damage_type", t, t));
                pass_bytes(r, w, r.remaining())?;
            }
            "commands" => self.commands(hop, r, w)?,
            "map_item_data" if hop.from == 777 => {
                pass_varint(r, w)?;
                pass_bytes(r, w, 2)?;
                let has = r.bool()?;
                w.bool(has);
                if has {
                    let n = r.len()?;
                    w.varint(n as i32);
                    for _ in 0..n {
                        let t = r.varint()?;
                        w.varint(if t > 34 { 4 } else { t });
                        pass_bytes(r, w, 3)?;
                        let named = r.bool()?;
                        w.bool(named);
                        if named {
                            pass_nbt(r, w)?;
                        }
                    }
                }
                pass_bytes(r, w, r.remaining())?;
            }
            "update_advancements" => self.advancements(hop, r, w)?,
            "move_entity_pos" if new777(hop) => {
                pass_varint(r, w)?;
                let props = r.varint()?;
                let on_ground = props & 1 != 0;
                self.move_deltas(props, r, w)?;
                w.bool(on_ground);
            }
            "move_entity_pos_rot" if new777(hop) => {
                pass_varint(r, w)?;
                let props = r.varint()?;
                let on_ground = props & 1 != 0;
                self.move_deltas(props, r, w)?;
                pass_bytes(r, w, 2)?;
                w.bool(on_ground);
            }
            "move_entity_rot" if new777(hop) => {
                pass_varint(r, w)?;
                let g = r.bool()?;
                pass_bytes(r, w, 2)?;
                w.bool(g);
            }
            "entity_position_sync" if new777(hop) => self.position_sync(r, w)?,
            "swing_animation" if hop.from == 777 => {
                let id = r.varint()?;
                let hand = r.varint()?;
                let anim_type = r.varint()?;
                if anim_type == 0 {
                    return Ok(());
                }
                w.varint(id);
                w.u8(if hand == 0 { 0 } else { 3 });
                out.push(Pkt::new("animate", std::mem::take(&mut w.buf)));
                return Ok(());
            }
            "animate" if hop.from == 777 => {
                pass_varint(r, w)?;
                let a = r.u8()?;
                w.u8(match a {
                    0 => 2,
                    1 => 4,
                    2 => 5,
                    o => o,
                });
            }
            "set_player_team" if hop.from == 776 && hop.to == 775 => {
                pass_str(r, w)?;
                let mode = r.i8()?;
                w.i8(mode);
                if mode == 0 || mode == 2 {
                    pass_nbt(r, w)?;
                    let prefix = r.nbt_raw()?;
                    let suffix = r.nbt_raw()?;
                    let vis = r.varint()?;
                    let coll = r.varint()?;
                    let has_color = r.bool()?;
                    let color = if has_color { r.varint()? } else { 15 };
                    let color = if color >= 16 { 15 } else { color };
                    let flags = r.u8()?;
                    w.u8(flags);
                    w.varint(vis);
                    w.varint(coll);
                    w.varint(color);
                    w.bytes(prefix);
                    w.bytes(suffix);
                }
                pass_bytes(r, w, r.remaining())?;
            }
            "set_time" if hop.from == 775 && hop.to == 774 => {
                let game_time = r.i64()?;
                let n = r.len()?;
                let overworld =
                    data::view(hop.from, "world_clock").and_then(|v| v.id("minecraft:overworld"));
                let mut found: Option<(i64, bool)> = None;
                for _ in 0..n {
                    let clock = r.varint()?;
                    let total = r.varlong()?;
                    let _partial = r.f32()?;
                    let rate = r.f32()?;
                    if Some(clock as u32) == overworld {
                        found = Some((total, rate != 0.0));
                    }
                }
                let day = match found {
                    Some((t, adv)) => {
                        self.day_time = t;
                        self.advance_time = adv;
                        t
                    }
                    None => {
                        if self.advance_time {
                            self.day_time += game_time - self.game_time;
                        }
                        self.day_time
                    }
                };
                self.game_time = game_time;
                w.i64(game_time);
                w.i64(day);
                w.bool(self.advance_time);
            }
            _ => {
                if to_has {
                    out.push(Pkt {
                        name,
                        body: body.clone(),
                    });
                }
                return Ok(());
            }
        }
        if to_has {
            out.push(Pkt::new(name, std::mem::take(&mut w.buf)));
        }
        Ok(())
    }

    fn move_deltas(&mut self, props: i32, r: &mut Reader, w: &mut Writer) -> R<()> {
        let steps = (props as u32 >> 1) as i32;
        if steps == 0 {
            pass_bytes(r, w, 6)?;
            return Ok(());
        }
        let (mut dx, mut dy, mut dz) = (0i32, 0i32, 0i32);
        for _ in 0..steps {
            r.varint()?;
            dx += i32::from(r.i16()?);
            dy += i32::from(r.i16()?);
            dz += i32::from(r.i16()?);
        }
        w.i16(dx as i16);
        w.i16(dy as i16);
        w.i16(dz as i16);
        Ok(())
    }

    fn position_sync(&mut self, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_varint(r, w)?;
        let path = r.varint()?;
        if path == 0 {
            pass_bytes(r, w, 24)?;
            w.f64(0.0);
            w.f64(0.0);
            w.f64(0.0);
        } else {
            let steps = r.len()?;
            let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
            let (mut px, mut py, mut pz) = (0.0, 0.0, 0.0);
            let mut tick = 0;
            for _ in 0..steps {
                (px, py, pz) = (x, y, z);
                x = r.f64()?;
                y = r.f64()?;
                z = r.f64()?;
                tick = r.varint()?;
            }
            w.f64(x);
            w.f64(y);
            w.f64(z);
            if steps > 1 && tick > 0 {
                let t = f64::from(tick);
                w.f64((x - px) / t);
                w.f64((y - py) / t);
                w.f64((z - pz) / t);
            } else {
                w.f64(0.0);
                w.f64(0.0);
                w.f64(0.0);
            }
        }
        pass_bytes(r, w, 9)?;
        Ok(())
    }

    fn add_entity(
        &mut self,
        hop: Hop,
        r: &mut Reader,
        w: &mut Writer,
        out: &mut Vec<Pkt>,
    ) -> R<()> {
        let id = pass_varint(r, w)?;
        pass_bytes(r, w, 16)?;
        let ty = r.varint()?;
        let from_name = data::view(hop.from, "entity_type").and_then(|v| v.name(ty.max(0) as u32));
        let mapped = hop.reg("entity_type", ty).ok_or(Eof)?;
        w.varint(mapped);
        pass_bytes(r, w, 24)?;
        pass_lpvec3(r, w)?;
        pass_bytes(r, w, 3)?;
        let data_v = r.varint()?;
        let cushion = hop.from == 777 && hop.to == 776 && from_name == Some("minecraft:cushion");
        let data_out = if cushion {
            data::state_range(hop.to, "white_carpet")
                .map(|(s, _)| s as i32)
                .unwrap_or(0)
        } else if from_name == Some("minecraft:falling_block") {
            hop.block_state(data_v)
        } else {
            data_v
        };
        w.varint(data_out);
        if let Some(n) = from_name {
            self.entities.insert(id, n);
        }
        out.push(Pkt::new("add_entity", std::mem::take(&mut w.buf)));
        if cushion {
            let mut m = Writer::new();
            m.varint(id);
            m.u8(5);
            m.varint(i32::from(
                data::serializer_id(hop.to, "boolean").unwrap_or(8),
            ));
            m.u8(1);
            m.u8(0xFF);
            out.push(Pkt::new("set_entity_data", m.into_vec()));
        }
        Ok(())
    }

    fn level_particles(&mut self, hop: Hop, r: &mut Reader, out: &mut Vec<Pkt>) -> R<()> {
        let mut pw = Writer::new();
        if new777(hop) {
            let ok = rw::convert_particle(hop, r, &mut pw)?;
            let limiter = r.bool()?;
            let always = r.bool()?;
            let (x, y, z) = (r.f64()?, r.f64()?, r.f64()?);
            let (ox, oy, oz) = (r.f32()?, r.f32()?, r.f32()?);
            let (sx, sy, sz) = (r.f32()?, r.f32()?, r.f32()?);
            let count = r.varint()?;
            let randomization = r.varint()?;
            if !ok {
                return Ok(());
            }
            let single = sx == sy && sy == sz;
            let emit = |out: &mut Vec<Pkt>,
                        x: f64,
                        y: f64,
                        z: f64,
                        ox: f32,
                        oy: f32,
                        oz: f32,
                        speed: f32,
                        count: i32| {
                let mut w = Writer::new();
                w.bool(limiter);
                w.bool(always);
                w.f64(x);
                w.f64(y);
                w.f64(z);
                w.f32(ox);
                w.f32(oy);
                w.f32(oz);
                w.f32(speed);
                w.i32(count);
                w.bytes(&pw.buf);
                out.push(Pkt::new("level_particles", w.into_vec()));
            };
            if count <= 0 {
                if single {
                    emit(out, x, y, z, ox, oy, oz, sx, count);
                } else {
                    emit(
                        out,
                        x,
                        y,
                        z,
                        (f64::from(sx) * f64::from(ox)) as f32,
                        (f64::from(sy) * f64::from(oy)) as f32,
                        (f64::from(sz) * f64::from(oz)) as f32,
                        1.0,
                        count,
                    );
                }
                return Ok(());
            }
            if randomization == 0 && single {
                emit(out, x, y, z, ox, oy, oz, sx, count);
                return Ok(());
            }
            if count > 3 {
                let speed = sx.max(sy).max(sz);
                if randomization == 0 {
                    emit(out, x, y, z, ox, oy, oz, speed, count);
                } else {
                    emit(
                        out,
                        x + f64::from(ox) / 2.0,
                        y + f64::from(oy) / 2.0,
                        z + f64::from(oz) / 2.0,
                        ox / 2.0,
                        oy / 2.0,
                        oz / 2.0,
                        speed,
                        count,
                    );
                }
                return Ok(());
            }
            for _ in 0..count {
                let (vx, vy, vz, spx, spy, spz);
                if randomization == 0 {
                    vx = self.rng.gaussian() * f64::from(ox);
                    vy = self.rng.gaussian() * f64::from(oy);
                    vz = self.rng.gaussian() * f64::from(oz);
                    spx = self.rng.gaussian() * f64::from(sx);
                    spy = self.rng.gaussian() * f64::from(sy);
                    spz = self.rng.gaussian() * f64::from(sz);
                } else {
                    vx = self.rng.next() * f64::from(ox);
                    vy = self.rng.next() * f64::from(oy);
                    vz = self.rng.next() * f64::from(oz);
                    let rs = randomization == 2;
                    spx = if rs {
                        f64::from(sx) * self.rng.next()
                    } else {
                        f64::from(sx)
                    };
                    spy = if rs {
                        f64::from(sy) * self.rng.next()
                    } else {
                        f64::from(sy)
                    };
                    spz = if rs {
                        f64::from(sz) * self.rng.next()
                    } else {
                        f64::from(sz)
                    };
                }
                emit(
                    out,
                    x + vx,
                    y + vy,
                    z + vz,
                    spx as f32,
                    spy as f32,
                    spz as f32,
                    1.0,
                    0,
                );
            }
            return Ok(());
        }
        let limiter = r.bool()?;
        let always = r.bool()?;
        let mut w = Writer::new();
        w.bool(limiter);
        w.bool(always);
        pass_bytes(r, &mut w, 24 + 16 + 4)?;
        if !rw::convert_particle(hop, r, &mut w)? {
            return Ok(());
        }
        out.push(Pkt::new("level_particles", w.into_vec()));
        Ok(())
    }

    fn merchant_offers(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_varint(r, w)?;
        let n = r.len()?;
        w.varint(n as i32);
        for _ in 0..n {
            self.item_cost(hop, r, w)?;
            rw::convert_stack(hop, r, w)?;
            let has = r.bool()?;
            w.bool(has);
            if has {
                self.item_cost(hop, r, w)?;
            }
            pass_bytes(r, w, 1 + 16 + 4 + 4)?;
        }
        pass_bytes(r, w, r.remaining())?;
        Ok(())
    }

    fn item_cost(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let item = r.varint()?;
        w.varint(hop.reg_or("item", item, item));
        pass_varint(r, w)?;
        let n = r.len()?;
        let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
        let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
        let mut tmp = Writer::new();
        let mut kept = 0;
        for _ in 0..n {
            let cid = r.varint()?;
            let name = from_names.name(cid.max(0) as u32).ok_or(Eof)?;
            let Some((id777, tag)) = rw::read_component(hop.from, name, r)? else {
                continue;
            };
            if let Some(t) = to_names.id(name)
                && let Some(payload) = rw::write_component(hop.to, name, id777, &tag)
            {
                tmp.varint(t as i32);
                tmp.bytes(&payload);
                kept += 1;
            }
        }
        w.varint(kept);
        w.bytes(&tmp.buf);
        Ok(())
    }

    fn update_recipes(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let n = r.len()?;
        let mut tmp = Writer::new();
        let mut kept = 0;
        for _ in 0..n {
            let key = r.str()?;
            let m = r.len()?;
            let mut ids = Vec::with_capacity(m);
            for _ in 0..m {
                let id = r.varint()?;
                if let Some(x) = hop.reg("item", id) {
                    ids.push(x);
                }
            }
            if hop.from == 777
                && hop.to == 776
                && (key == "minecraft:brewing_input" || key == "minecraft:brewing_reagent")
            {
                continue;
            }
            tmp.str(key);
            tmp.varint(ids.len() as i32);
            for i in ids {
                tmp.varint(i);
            }
            kept += 1;
        }
        w.varint(kept);
        w.bytes(&tmp.buf);
        let m = r.len()?;
        w.varint(m as i32);
        for _ in 0..m {
            self.holder_set(hop, r, w, "item")?;
            self.slot_display(hop, r, w)?;
        }
        Ok(())
    }

    fn holder_set(
        &mut self,
        hop: Hop,
        r: &mut Reader,
        w: &mut Writer,
        registry: &'static str,
    ) -> R<()> {
        let v = r.varint()?;
        if v == 0 {
            w.varint(0);
            pass_str(r, w)?;
            return Ok(());
        }
        let n = (v - 1) as usize;
        let mut ids = Vec::new();
        for _ in 0..n {
            let id = r.varint()?;
            if let Some(m) = hop.reg(registry, id) {
                ids.push(m);
            }
        }
        w.varint(ids.len() as i32 + 1);
        for i in ids {
            w.varint(i);
        }
        Ok(())
    }

    fn stack_template(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let first = r.varint()?;
        let second = r.varint()?;
        let (item, count) = if hop.from <= 774 {
            (second, first)
        } else {
            (first, second)
        };
        if count <= 0 {
            return Err(Eof);
        }
        let mut tmp = Writer::new();
        tmp.varint(count);
        tmp.varint(item);
        let head = tmp.buf.len();
        tmp.bytes(&r.buf[r.pos..]);
        let mut inner = Reader::new(&tmp.buf);
        let mut converted = Writer::new();
        rw::convert_stack(hop, &mut inner, &mut converted)?;
        r.pos += inner.pos - head;
        if hop.to >= 775 {
            let mut c = Reader::new(&converted.buf);
            let count = c.varint()?;
            let item = c.varint()?;
            w.varint(item);
            w.varint(count);
            w.bytes(&converted.buf[c.pos..]);
        } else {
            w.bytes(&converted.buf);
        }
        Ok(())
    }

    fn slot_display(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let t = r.varint()?;
        let name = data::view(hop.from, "slot_display")
            .and_then(|v| v.name(t.max(0) as u32))
            .ok_or(Eof)?;
        let Some(nt) = data::view(hop.to, "slot_display").and_then(|v| v.id(name)) else {
            match name {
                "minecraft:with_any_potion" => return self.slot_display(hop, r, w),
                "minecraft:only_with_component" => {
                    self.slot_display(hop, r, w)?;
                    r.varint()?;
                    return Ok(());
                }
                "minecraft:dyed" => {
                    self.slot_display(hop, r, &mut Writer::new())?;
                    return self.slot_display(hop, r, w);
                }
                _ => return Err(Eof),
            }
        };
        match name {
            "minecraft:empty" | "minecraft:any_fuel" => w.varint(nt as i32),
            "minecraft:item" => {
                w.varint(nt as i32);
                let id = r.varint()?;
                w.varint(hop.reg_or("item", id, id));
            }
            "minecraft:item_stack" => {
                w.varint(nt as i32);
                self.stack_template(hop, r, w)?;
            }
            "minecraft:tag" => {
                if hop.from == 777 && hop.to == 776 {
                    let v = r.varint()?;
                    if v == 0 {
                        w.varint(nt as i32);
                        pass_str(r, w)?;
                    } else {
                        let comp = data::view(hop.to, "slot_display")
                            .and_then(|x| x.id("minecraft:composite"))
                            .ok_or(Eof)?;
                        let item = data::view(hop.to, "slot_display")
                            .and_then(|x| x.id("minecraft:item"))
                            .ok_or(Eof)?;
                        let n = (v - 1) as usize;
                        w.varint(comp as i32);
                        let mut ids = Vec::new();
                        for _ in 0..n {
                            let id = r.varint()?;
                            if let Some(m) = hop.reg("item", id) {
                                ids.push(m);
                            }
                        }
                        w.varint(ids.len() as i32);
                        for i in ids {
                            w.varint(item as i32);
                            w.varint(i);
                        }
                    }
                } else {
                    w.varint(nt as i32);
                    pass_str(r, w)?;
                }
            }
            "minecraft:smithing_trim" => {
                w.varint(nt as i32);
                for _ in 0..2 {
                    self.slot_display(hop, r, w)?;
                }
                if hop.from <= 769 {
                    self.slot_display(hop, r, w)?;
                } else {
                    let pattern = r.varint()?;
                    if pattern == 0 {
                        return Err(Eof);
                    }
                    if hop.to <= 769 {
                        w.varint(
                            data::view(hop.to, "slot_display")
                                .and_then(|v| v.id("minecraft:empty"))
                                .ok_or(Eof)? as i32,
                        );
                    } else {
                        w.varint(pattern);
                    }
                }
            }
            "minecraft:with_remainder" => {
                w.varint(nt as i32);
                for _ in 0..2 {
                    self.slot_display(hop, r, w)?;
                }
            }
            "minecraft:composite" => {
                w.varint(nt as i32);
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    self.slot_display(hop, r, w)?;
                }
            }
            "minecraft:with_any_potion" => {
                w.varint(nt as i32);
                self.slot_display(hop, r, w)?;
            }
            "minecraft:dyed" => {
                w.varint(nt as i32);
                for _ in 0..2 {
                    self.slot_display(hop, r, w)?;
                }
            }
            "minecraft:only_with_component" => {
                w.varint(nt as i32);
                self.slot_display(hop, r, w)?;
                let cid = r.varint()?;
                let comp = data::view(hop.from, "data_component_type")
                    .and_then(|v| v.name(cid.max(0) as u32))
                    .ok_or(Eof)?;
                let mapped = data::view(hop.to, "data_component_type")
                    .and_then(|v| v.id(comp))
                    .ok_or(Eof)?;
                w.varint(mapped as i32);
            }
            _ => return Err(Eof),
        }
        Ok(())
    }

    fn recipe_display(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let t = r.varint()?;
        let name = data::view(hop.from, "recipe_display")
            .and_then(|v| v.name(t.max(0) as u32))
            .ok_or(Eof)?;
        let nt = data::view(hop.to, "recipe_display")
            .and_then(|v| v.id(name))
            .ok_or(Eof)?;
        w.varint(nt as i32);
        match name {
            "minecraft:crafting_shapeless" => {
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    self.slot_display(hop, r, w)?;
                }
                self.slot_display(hop, r, w)?;
                self.slot_display(hop, r, w)?;
            }
            "minecraft:crafting_shaped" => {
                pass_varint(r, w)?;
                pass_varint(r, w)?;
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    self.slot_display(hop, r, w)?;
                }
                self.slot_display(hop, r, w)?;
                self.slot_display(hop, r, w)?;
            }
            "minecraft:furnace" => {
                for _ in 0..4 {
                    self.slot_display(hop, r, w)?;
                }
                pass_varint(r, w)?;
                pass_bytes(r, w, 4)?;
            }
            "minecraft:stonecutter" => {
                for _ in 0..3 {
                    self.slot_display(hop, r, w)?;
                }
            }
            "minecraft:smithing" => {
                for _ in 0..5 {
                    self.slot_display(hop, r, w)?;
                }
            }
            _ => return Err(Eof),
        }
        Ok(())
    }

    fn recipe_display_entry(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_varint(r, w)?;
        self.recipe_display(hop, r, w)?;
        pass_varint(r, w)?;
        let cat = r.varint()?;
        w.varint(hop.reg_or("recipe_book_category", cat, 0));
        let has = r.bool()?;
        w.bool(has);
        if has {
            let n = r.len()?;
            w.varint(n as i32);
            for _ in 0..n {
                self.holder_set(hop, r, w, "item")?;
            }
        }
        Ok(())
    }

    fn advancements(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_bytes(r, w, 1)?;
        let n = r.len()?;
        w.varint(n as i32);
        let mut positions: Vec<usize> = Vec::new();
        for _ in 0..n {
            pass_str(r, w)?;
            let parent = r.bool()?;
            w.bool(parent);
            if parent {
                pass_str(r, w)?;
            }
            let display = r.bool()?;
            w.bool(display);
            if display {
                pass_nbt(r, w)?;
                pass_nbt(r, w)?;
                let first = r.varint()?;
                let second = r.varint()?;
                let (item, count) = if hop.from <= 774 {
                    (second, first)
                } else {
                    (first, second)
                };
                let mapped = hop.reg_or("item", item, item);
                let (a, b) = if hop.to <= 774 {
                    (count, mapped)
                } else {
                    (mapped, count)
                };
                w.varint(a);
                w.varint(b);
                let np = r.varint()?;
                let nr = r.varint()?;
                let from_names = data::view(hop.from, "data_component_type").ok_or(Eof)?;
                let to_names = data::view(hop.to, "data_component_type").ok_or(Eof)?;
                let mut tmp = Writer::new();
                let mut kept = 0;
                for _ in 0..np {
                    let cid = r.varint()?;
                    let name = from_names.name(cid.max(0) as u32).ok_or(Eof)?;
                    let Some((id777, tag)) = rw::read_component(hop.from, name, r)? else {
                        continue;
                    };
                    if let Some(t) = to_names.id(name)
                        && let Some(payload) = rw::write_component(hop.to, name, id777, &tag)
                    {
                        tmp.varint(t as i32);
                        tmp.bytes(&payload);
                        kept += 1;
                    }
                }
                let mut rem = Writer::new();
                let mut rn = 0;
                for _ in 0..nr {
                    let cid = r.varint()?;
                    if let Some(name) = from_names.name(cid.max(0) as u32)
                        && let Some(t) = to_names.id(name)
                    {
                        rem.varint(t as i32);
                        rn += 1;
                    }
                }
                w.varint(kept);
                w.varint(rn);
                w.bytes(&tmp.buf);
                w.bytes(&rem.buf);
                pass_varint(r, w)?;
                let flags = r.i32()?;
                w.i32(flags);
                if flags & 1 != 0 {
                    pass_str(r, w)?;
                }
                if hop.from <= 776 {
                    pass_bytes(r, w, 8)?;
                } else if hop.to <= 776 {
                    positions.push(w.buf.len());
                    w.f32(0.0);
                    w.f32(0.0);
                }
            }
            let reqs = r.len()?;
            w.varint(reqs as i32);
            for _ in 0..reqs {
                let m = r.len()?;
                w.varint(m as i32);
                for _ in 0..m {
                    pass_str(r, w)?;
                }
            }
            pass_bytes(r, w, 1)?;
            if hop.from <= 776 {
                continue;
            }
            if hop.to >= 777 {
                pass_bytes(r, w, 8)?;
                continue;
            }
            let x = r.f32()?;
            let y = r.f32()?;
            if display {
                let at = positions.pop().ok_or(Eof)?;
                w.buf[at..at + 4].copy_from_slice(&x.to_be_bytes());
                w.buf[at + 4..at + 8].copy_from_slice(&y.to_be_bytes());
            }
        }
        let trailing = usize::from(hop.from >= 770 && hop.to <= 769);
        pass_bytes(r, w, r.remaining().checked_sub(trailing).ok_or(Eof)?)?;
        r.rest();
        Ok(())
    }

    fn explode_from_latest(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        pass_bytes(r, w, 32)?;
        w.bool(false);
        if !(r.bool()? && rw::convert_particle(hop, r, w)?) {
            w.varint(
                data::view(hop.to, "particle_type")
                    .and_then(|v| v.id("minecraft:poof"))
                    .unwrap_or(0) as i32,
            );
        }
        let audible = r.bool()?;
        if audible {
            self.sound_holder(hop, r, w)?;
        } else {
            silent_sound(w);
        }
        explosion_particles(hop, r, w)?;
        w.bool(audible);
        Ok(())
    }

    fn commands(&mut self, hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
        let n = r.len()?;
        w.varint(n as i32);
        let string_parser = data::view(hop.to, "command_argument_type")
            .and_then(|v| v.id("brigadier:string"))
            .unwrap_or(5);
        for _ in 0..n {
            let flags = r.u8()?;
            w.u8(if hop.to <= 770 { flags & !0x20 } else { flags });
            let kids = r.len()?;
            w.varint(kids as i32);
            for _ in 0..kids {
                pass_varint(r, w)?;
            }
            if flags & 8 != 0 {
                pass_varint(r, w)?;
            }
            if flags & 3 == 1 || flags & 3 == 2 {
                pass_str(r, w)?;
            }
            if flags & 3 == 2 {
                let p = r.varint()?;
                let source_name = data::view(hop.from, "command_argument_type")
                    .and_then(|v| v.name(p.max(0) as u32))
                    .ok_or(Eof)?;
                let mut props = Writer::new();
                let pname = if hop.from >= 779 {
                    latest_parser(source_name, r, &mut props)?
                } else {
                    self.parser_props(source_name, r, &mut props)?;
                    source_name
                };
                let target = data::view(hop.to, "command_argument_type");
                let tid = target.and_then(|v| v.id(pname)).or_else(|| {
                    let alias = match pname {
                        "minecraft:team_color" => "minecraft:color",
                        "minecraft:color" => "minecraft:team_color",
                        _ => return None,
                    };
                    target.and_then(|v| v.id(alias))
                });
                let registry_missing = matches!(
                    pname,
                    "minecraft:resource" | "minecraft:resource_or_tag" | "minecraft:resource_selector"
                ) && Reader::new(&props.buf).str().is_ok_and(|reg| !data::registry_known(hop.to, reg));
                let tid = if registry_missing { None } else { tid };
                match tid {
                    Some(t) => {
                        w.varint(t as i32);
                        w.bytes(&props.buf);
                    }
                    None => {
                        w.varint(string_parser as i32);
                        w.varint(1);
                    }
                }
            }
            if flags & 0x10 != 0 {
                if hop.from >= 779 {
                    let id = r.varint()?;
                    let name = data::view(hop.from, "command_suggestion_type")
                        .and_then(|v| v.name(id.max(0) as u32));
                    w.str(match name {
                        Some(
                            n @ ("minecraft:available_sounds" | "minecraft:summonable_entities"),
                        ) => n,
                        _ => "minecraft:ask_server",
                    });
                } else {
                    pass_str(r, w)?;
                }
            }
        }
        pass_varint(r, w)?;
        Ok(())
    }

    fn parser_props(&mut self, name: &str, r: &mut Reader, w: &mut Writer) -> R<()> {
        match name {
            "brigadier:double" | "brigadier:long" => pass_bounds(r, w, 8)?,
            "brigadier:float" | "brigadier:integer" => pass_bounds(r, w, 4)?,
            "brigadier:string" => {
                pass_varint(r, w)?;
            }
            "minecraft:entity" | "minecraft:score_holder" => pass_bytes(r, w, 1)?,
            "minecraft:time" => pass_bytes(r, w, 4)?,
            "minecraft:resource"
            | "minecraft:resource_key"
            | "minecraft:resource_or_tag"
            | "minecraft:resource_or_tag_key"
            | "minecraft:resource_selector" => {
                pass_str(r, w)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn up_inner(
        &mut self,
        hop: Hop,
        phase: Phase,
        name: &'static str,
        body: &Bytes,
        out: &mut Vec<Pkt>,
    ) -> R<()> {
        let mut r = Reader::new(body);
        let mut w = Writer::with_capacity(body.len() + 16);
        let hi = self.hi;
        let up_has = move |n: &str| data::packet_id(hi, phase, Dir::Serverbound, n).is_some();
        if hop.from <= 773 && self.old_up(hop, phase, name, body, out)? {
            return Ok(());
        }
        if phase != Phase::Play {
            if up_has(name) {
                out.push(Pkt {
                    name,
                    body: body.clone(),
                });
            }
            return Ok(());
        }
        match name {
            "player_action" if hop.to >= 777 && hop.from < hop.to => {
                let status = r.varint()?;
                let inserted_at = match hop.from {
                    776 => 1,
                    777 => 7,
                    _ => i32::MAX,
                };
                w.varint(if status >= inserted_at {
                    status + 1
                } else {
                    status
                });
                rw::pass_rest(&mut r, &mut w);
            }
            "set_game_rule" if hop.to >= 779 => {
                let n = r.len()?;
                let rules = data::view(hop.to, "game_rule").ok_or(Eof)?;
                let mut kept = Writer::new();
                let mut count = 0;
                for _ in 0..n {
                    let key = r.str()?;
                    let value = r.str()?;
                    let full = if key.contains(':') {
                        key.to_owned()
                    } else {
                        format!("minecraft:{key}")
                    };
                    if let Some(id) = rules.id(&full) {
                        kept.varint(id as i32);
                        kept.str(value);
                        count += 1;
                    }
                }
                w.varint(count);
                w.bytes(&kept.buf);
            }
            "accept_teleportation" if hop.to == 777 => {
                self.pending_teleport = Some(r.varint()?);
                return Ok(());
            }
            "move_player_pos_rot" if hop.to == 777 && self.pending_teleport.is_some() => {
                let id = self.pending_teleport.take().ok_or(Eof)?;
                w.varint(id);
                pass_bytes(&mut r, &mut w, 32)?;
                out.push(Pkt::new("accept_teleportation", w.into_vec()));
                return Ok(());
            }
            "swing" if hop.to == 777 => {
                let hand = r.varint()?;
                if hand == 1 {
                    return Ok(());
                }
                out.push(Pkt::new("punch", Vec::new()));
                return Ok(());
            }
            "sign_update" if hop.to == 777 && crate::vanilla_26_3_layouts() => {
                pass_bytes(&mut r, &mut w, 8)?;
                let front = r.bool()?;
                let mut lines = Writer::new();
                for _ in 0..4 {
                    pass_str(&mut r, &mut lines)?;
                }
                w.varint(i32::from(front));
                w.bytes(&lines.buf);
            }
            "spectate_entity" if hop.to == 776 => {
                let id = r.varint()?;
                w.varint(id + 1);
                out.push(Pkt::new("spectator_action", w.into_vec()));
                return Ok(());
            }
            "spectator_action" if hop.to == 777 => {
                out.push(Pkt {
                    name: "spectator_action",
                    body: body.clone(),
                });
                return Ok(());
            }
            "set_creative_mode_slot" => self.creative_slot(hop, &mut r, &mut w)?,
            "container_click" => {
                pass_varint(&mut r, &mut w)?;
                pass_varint(&mut r, &mut w)?;
                pass_bytes(&mut r, &mut w, 3)?;
                pass_varint(&mut r, &mut w)?;
                let n = r.len()?;
                w.varint(n as i32);
                for _ in 0..n {
                    pass_bytes(&mut r, &mut w, 2)?;
                    rw::convert_hashed_stack(hop, &mut r, &mut w)?;
                }
                rw::convert_hashed_stack(hop, &mut r, &mut w)?;
            }
            "player_input" if hop.to == 775 => {
                let flags = r.u8()?;
                self.sneaking = flags & (1 << 5) != 0;
                w.u8(flags);
            }
            "interact" if hop.to == 775 => {
                let entity = r.varint()?;
                let action = r.varint()?;
                match action {
                    0 => return Ok(()),
                    1 => {
                        r.bool()?;
                        let spectator = self.gamemode == 3;
                        w.varint(entity);
                        out.push(Pkt::new(
                            if spectator {
                                "spectate_entity"
                            } else {
                                "attack"
                            },
                            w.into_vec(),
                        ));
                        return Ok(());
                    }
                    2 => {
                        let x = r.f32()?;
                        let y = r.f32()?;
                        let z = r.f32()?;
                        let hand = r.varint()?;
                        let secondary = r.bool()?;
                        use rzmc_protocol::{Encode, LpVec3, Vec3d};
                        w.varint(entity);
                        w.varint(hand);
                        let mut v = Vec::new();
                        LpVec3(Vec3d {
                            x: f64::from(x),
                            y: f64::from(y),
                            z: f64::from(z),
                        })
                        .encode(&mut v);
                        w.bytes(&v);
                        w.bool(secondary);
                        out.push(Pkt::new("interact", w.into_vec()));
                        return Ok(());
                    }
                    _ => return Err(Eof),
                }
            }
            _ => {
                if up_has(name) {
                    out.push(Pkt {
                        name,
                        body: body.clone(),
                    });
                }
                return Ok(());
            }
        }
        if up_has(name) {
            out.push(Pkt::new(name, w.into_vec()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_down(hi: i32, lo: i32, phase: Phase, name: &'static str, body: Vec<u8>) -> Vec<Pkt> {
        let mut t = HopTranslator::new(hi, lo);
        let mut out = Vec::new();
        t.down(phase, name, Bytes::from(body), &mut out);
        out
    }

    #[test]
    fn unknown_new_packets_are_cancelled() {
        if !data::DATA_PRESENT {
            return;
        }
        assert!(run_down(777, 776, Phase::Play, "add_transient_block", vec![0; 4]).is_empty());
        assert!(run_down(777, 776, Phase::Play, "post_effects", vec![0; 4]).is_empty());
        assert!(run_down(777, 776, Phase::Configuration, "post_effects", vec![0; 4]).is_empty());
        assert!(run_down(775, 774, Phase::Play, "game_rule_values", vec![0; 4]).is_empty());
    }

    #[test]
    fn block_update_maps_state() {
        if !data::DATA_PRESENT {
            return;
        }
        let (start, _) = data::state_range(777, "black_concrete_slab").unwrap();
        let mut w = Writer::new();
        w.i64(0);
        w.varint(start as i32);
        let out = run_down(777, 776, Phase::Play, "block_update", w.into_vec());
        assert_eq!(out.len(), 1);
        let mut r = Reader::new(&out[0].body);
        r.i64().unwrap();
        let s = r.varint().unwrap() as u32;
        let (ss, se) = data::state_range(776, "stone_slab").unwrap();
        assert!(s >= ss && s < se);
    }

    #[test]
    fn move_entity_collapses_steps() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut w = Writer::new();
        w.varint(7);
        w.varint((2 << 1) | 1);
        for d in [(3i16, 4i16, 5i16), (10, 20, 30)] {
            w.varint(3);
            w.i16(d.0);
            w.i16(d.1);
            w.i16(d.2);
        }
        let out = run_down(777, 776, Phase::Play, "move_entity_pos", w.into_vec());
        let mut r = Reader::new(&out[0].body);
        assert_eq!(r.varint(), Ok(7));
        assert_eq!((r.i16(), r.i16(), r.i16()), (Ok(13), Ok(24), Ok(35)));
        assert_eq!(r.bool(), Ok(true));
        assert!(r.is_empty());
    }

    #[test]
    fn explode_translates_with_particle_scaling_and_trailing_flag() {
        if !data::DATA_PRESENT {
            return;
        }
        let pid = |v: i32, n: &str| data::view(v, "particle_type").unwrap().id(n).unwrap() as i32;
        let mut w = Writer::new();
        for v in [1.0f64, 2.0, 3.0] {
            w.f64(v);
        }
        w.f32(4.0);
        w.i32(10);
        w.bool(false);
        w.varint(pid(777, "minecraft:explosion_emitter"));
        w.varint(5);
        w.varint(2);
        for (n, a, b) in [
            ("minecraft:poof", 0.5f32, 1.0f32),
            ("minecraft:smoke", 1.0, 1.0),
        ] {
            w.varint(pid(777, n));
            w.f32(a);
            w.f32(b);
            w.varint(1);
        }
        w.bool(true);
        let out = run_down(777, 776, Phase::Play, "explode", w.into_vec());
        assert_eq!(out.len(), 1);
        let mut r = Reader::new(&out[0].body);
        r.take(24).unwrap();
        assert_eq!(r.f32(), Ok(4.0));
        assert_eq!(r.i32(), Ok(10));
        assert_eq!(r.bool(), Ok(false));
        assert_eq!(r.varint(), Ok(pid(776, "minecraft:explosion_emitter")));
        r.varint().unwrap();
        assert_eq!(r.varint(), Ok(2));
        for n in ["minecraft:poof", "minecraft:smoke"] {
            assert_eq!(r.varint(), Ok(pid(776, n)));
            r.f32().unwrap();
            r.f32().unwrap();
            assert_eq!(r.varint(), Ok(1));
        }
        assert!(r.is_empty());
    }

    #[test]
    fn slot_displays_new_in_26_1_degrade_for_1_21_11() {
        if !data::DATA_PRESENT {
            return;
        }
        let sd = |v: i32, n: &str| data::view(v, "slot_display").unwrap().id(n).unwrap() as i32;
        let item = |v: i32, n: &str| data::view(v, "item").unwrap().id(n).unwrap() as i32;
        let comp = data::view(775, "data_component_type")
            .unwrap()
            .id("minecraft:dyed_color")
            .unwrap() as i32;
        let mut w = Writer::new();
        w.varint(1);
        w.varint(900);
        w.varint(
            data::view(775, "recipe_display")
                .unwrap()
                .id("minecraft:crafting_shapeless")
                .unwrap() as i32,
        );
        w.varint(2);
        w.varint(sd(775, "minecraft:only_with_component"));
        w.varint(sd(775, "minecraft:item"));
        w.varint(item(775, "minecraft:white_dye"));
        w.varint(comp);
        w.varint(sd(775, "minecraft:dyed"));
        w.varint(sd(775, "minecraft:item"));
        w.varint(item(775, "minecraft:red_dye"));
        w.varint(sd(775, "minecraft:item"));
        w.varint(item(775, "minecraft:leather_boots"));
        w.varint(sd(775, "minecraft:empty"));
        w.varint(sd(775, "minecraft:empty"));
        w.varint(0);
        w.varint(0);
        w.bool(false);
        w.bool(false);
        w.bool(false);
        let out = run_down(775, 774, Phase::Play, "recipe_book_add", w.into_vec());
        assert_eq!(out.len(), 1);
        let mut r = Reader::new(&out[0].body);
        assert_eq!(r.varint(), Ok(1));
        r.varint().unwrap();
        r.varint().unwrap();
        assert_eq!(r.varint(), Ok(2));
        assert_eq!(r.varint(), Ok(sd(774, "minecraft:item")));
        assert_eq!(r.varint(), Ok(item(774, "minecraft:white_dye")));
        assert_eq!(r.varint(), Ok(sd(774, "minecraft:item")));
        assert_eq!(r.varint(), Ok(item(774, "minecraft:leather_boots")));
    }

    #[test]
    fn login_game_mode_becomes_byte() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut w = Writer::new();
        w.i32(5);
        w.bool(false);
        w.varint(1);
        w.str("minecraft:overworld");
        w.varint(20);
        w.varint(8);
        w.varint(8);
        w.bool(false);
        w.bool(true);
        w.bool(false);
        w.varint(0);
        w.str("minecraft:overworld");
        w.i64(42);
        w.varint(1);
        w.varint(0);
        w.bool(false);
        w.bool(false);
        w.bool(false);
        w.varint(0);
        w.varint(63);
        w.bool(true);
        w.bool(false);
        let out = run_down(777, 776, Phase::Play, "login", w.into_vec());
        assert_eq!(out.len(), 1);
        let mut r = Reader::new(&out[0].body);
        r.i32().unwrap();
        r.bool().unwrap();
        r.len().unwrap();
        r.str().unwrap();
        for _ in 0..3 {
            r.varint().unwrap();
        }
        r.take(3).unwrap();
        r.varint().unwrap();
        r.str().unwrap();
        r.i64().unwrap();
        assert_eq!(r.u8(), Ok(1));
        assert_eq!(r.i8(), Ok(-1));
    }

    #[test]
    fn swing_becomes_punch_upstream() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut t = HopTranslator::new(777, 776);
        let mut out = Vec::new();
        t.up(Phase::Play, "swing", Bytes::from_static(&[0]), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "punch");
        out.clear();
        t.up(Phase::Play, "swing", Bytes::from_static(&[1]), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn player_action_status_ids_shift_past_inserted_actions() {
        if !data::DATA_PRESENT {
            return;
        }
        for (hi, lo, inserted_at) in [(777, 776, 1u8), (779, 777, 7u8)] {
            for status in 0..=8u8 {
                let mut body = vec![status];
                body.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 1, 5]);
                let mut t = HopTranslator::new(hi, lo);
                let mut out = Vec::new();
                t.up(
                    Phase::Play,
                    "player_action",
                    Bytes::from(body.clone()),
                    &mut out,
                );
                assert_eq!(out.len(), 1);
                assert_eq!(out[0].body[0], status + u8::from(status >= inserted_at));
                assert_eq!(&out[0].body[1..], &body[1..]);
            }
        }
    }

    #[test]
    fn login_packets_are_renamed_and_trimmed_for_26_3() {
        if !data::DATA_PRESENT {
            return;
        }
        for (new, old) in [("key", "hello"), ("setup_compression", "login_compression")] {
            let out = run_down(779, 777, Phase::Login, new, vec![1, 2, 3]);
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].name, old);
            assert_eq!(&out[0].body[..], &[1, 2, 3]);
        }
        assert!(run_down(779, 777, Phase::Login, "apply_options", vec![1]).is_empty());
        let out = run_down(779, 777, Phase::Login, "login_finished", vec![1, 2, 3]);
        assert_eq!(&out[0].body[..], &[1, 2]);
    }

    #[test]
    fn respawn_info_regains_seed_and_debug_flag() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut w = Writer::new();
        w.varint(0);
        w.str("minecraft:overworld");
        w.varint(1);
        w.varint(0);
        w.bool(true);
        w.bool(false);
        w.varint(0);
        w.varint(63);
        w.u8(3);
        let out = run_down(779, 777, Phase::Play, "respawn", w.into_vec());
        let mut r = Reader::new(&out[0].body);
        r.varint().unwrap();
        r.str().unwrap();
        assert_eq!(r.i64(), Ok(0));
        assert_eq!((r.varint(), r.varint()), (Ok(1), Ok(0)));
        assert_eq!(
            (r.bool(), r.bool(), r.bool()),
            (Ok(false), Ok(true), Ok(false))
        );
        assert_eq!((r.varint(), r.varint(), r.u8()), (Ok(0), Ok(63), Ok(3)));
        assert!(r.is_empty());
    }

    #[test]
    fn stepped_entity_moves_drop_the_start_flag() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut w = Writer::new();
        w.varint(7);
        w.varint(1 << 1);
        w.bool(true);
        w.varint(3);
        for d in [3i16, 4, 5] {
            w.i16(d);
        }
        let out = run_down(779, 777, Phase::Play, "move_entity_pos", w.into_vec());
        let mut r = Reader::new(&out[0].body);
        assert_eq!((r.varint(), r.varint(), r.varint()), (Ok(7), Ok(2), Ok(3)));
        assert_eq!((r.i16(), r.i16(), r.i16()), (Ok(3), Ok(4), Ok(5)));
        assert!(r.is_empty());
    }

    #[test]
    fn explode_regains_knockback_and_sound_flag_for_26_3() {
        if !data::DATA_PRESENT {
            return;
        }
        let pid = |v: i32, n: &str| data::view(v, "particle_type").unwrap().id(n).unwrap() as i32;
        let mut w = Writer::new();
        for v in [1.0f64, 2.0, 3.0] {
            w.f64(v);
        }
        w.f32(4.0);
        w.i32(10);
        w.bool(true);
        w.varint(pid(779, "minecraft:explosion_emitter"));
        w.bool(false);
        w.varint(0);
        let out = run_down(779, 777, Phase::Play, "explode", w.into_vec());
        assert_eq!(out.len(), 1);
        let mut r = Reader::new(&out[0].body);
        r.take(32).unwrap();
        assert_eq!(r.bool(), Ok(false));
        assert_eq!(r.varint(), Ok(pid(777, "minecraft:explosion_emitter")));
        assert_eq!(r.varint(), Ok(0));
        assert_eq!(r.str(), Ok("minecraft:intentionally_empty"));
        assert_eq!(r.bool(), Ok(false));
        assert_eq!(r.varint(), Ok(0));
        assert_eq!(r.bool(), Ok(false));
        assert!(r.is_empty());
    }

    #[test]
    fn command_parsers_return_to_brigadier_names() {
        if !data::DATA_PRESENT {
            return;
        }
        let id = |v: i32, n: &str| {
            data::view(v, "command_argument_type")
                .unwrap()
                .id(n)
                .unwrap() as i32
        };
        let suggestion = data::view(779, "command_suggestion_type")
            .unwrap()
            .id("minecraft:available_sounds")
            .unwrap() as i32;
        let mut w = Writer::new();
        w.varint(1);
        w.u8(2 | 0x10);
        w.varint(0);
        w.str("arg");
        w.varint(id(779, "minecraft:greedy_string"));
        w.varint(suggestion);
        w.varint(0);
        let out = run_down(779, 777, Phase::Play, "commands", w.into_vec());
        let mut r = Reader::new(&out[0].body);
        assert_eq!(
            (r.varint(), r.u8(), r.varint()),
            (Ok(1), Ok(2 | 0x10), Ok(0))
        );
        assert_eq!(r.str(), Ok("arg"));
        assert_eq!(
            (r.varint(), r.varint()),
            (Ok(id(777, "brigadier:string")), Ok(2))
        );
        assert_eq!(r.str(), Ok("minecraft:available_sounds"));
        assert_eq!(r.varint(), Ok(0));
        assert!(r.is_empty());
    }

    #[test]
    fn game_rule_keys_become_registry_ids() {
        if !data::DATA_PRESENT {
            return;
        }
        let rules = data::view(779, "game_rule").unwrap();
        let (id, name) = rules.names.iter().enumerate().last().unwrap();
        let mut w = Writer::new();
        w.varint(1);
        w.str(name);
        w.str("true");
        let mut out = Vec::new();
        HopTranslator::new(779, 777).up(
            Phase::Play,
            "set_game_rule",
            Bytes::from(w.into_vec()),
            &mut out,
        );
        let mut r = Reader::new(&out[0].body);
        assert_eq!((r.varint(), r.varint()), (Ok(1), Ok(id as i32)));
        assert_eq!(r.str(), Ok("true"));
    }

    #[test]
    fn item_components_move_between_26_4_and_26_3_layouts() {
        if !data::DATA_PRESENT {
            return;
        }
        let item = |v: i32| {
            data::view(v, "item")
                .unwrap()
                .id("minecraft:apple")
                .unwrap() as i32
        };
        let comp =
            |v: i32, n: &str| data::view(v, "data_component_type").unwrap().id(n).unwrap() as i32;
        let mut latest = Writer::new();
        latest.varint(1);
        latest.varint(item(779));
        latest.varint(1);
        latest.varint(0);
        latest.varint(comp(779, "minecraft:tooltip_display"));
        latest.bool(true);
        latest.bool(false);
        latest.varint(0);
        let latest = latest.into_vec();
        let older = rw::convert_stack_vec(Hop { from: 779, to: 777 }, &latest).unwrap();
        let mut r = Reader::new(&older);
        assert_eq!(
            (r.varint(), r.varint(), r.varint(), r.varint()),
            (Ok(1), Ok(item(777)), Ok(1), Ok(0))
        );
        assert_eq!(r.varint(), Ok(comp(777, "minecraft:tooltip_display")));
        assert_eq!((r.bool(), r.varint()), (Ok(false), Ok(0)));
        assert!(r.is_empty());
        assert_eq!(
            rw::convert_stack_vec(Hop { from: 777, to: 779 }, &older).unwrap(),
            latest
        );
    }

    #[test]
    fn item_sounds_survive_the_optional_prefix() {
        if !data::DATA_PRESENT {
            return;
        }
        let item = data::view(779, "item")
            .unwrap()
            .id("minecraft:apple")
            .unwrap() as i32;
        let comp = data::view(779, "data_component_type")
            .unwrap()
            .id("minecraft:consumable")
            .unwrap() as i32;
        let sound = data::view(779, "sound_event")
            .unwrap()
            .id("minecraft:entity.generic.eat")
            .unwrap() as i32;
        let mut w = Writer::new();
        w.varint(1);
        w.varint(item);
        w.varint(1);
        w.varint(0);
        w.varint(comp);
        w.f32(1.6);
        w.varint(1);
        w.bool(true);
        w.varint(sound + 1);
        w.bool(true);
        w.varint(0);
        let latest = w.into_vec();
        let older = rw::convert_stack_vec(Hop { from: 779, to: 777 }, &latest).unwrap();
        assert_eq!(older.len() + 1, latest.len());
        assert_eq!(
            rw::convert_stack_vec(Hop { from: 777, to: 779 }, &older).unwrap(),
            latest
        );
    }

    #[test]
    fn flowing_fluids_return_to_older_fluid_tags() {
        if !data::DATA_PRESENT {
            return;
        }
        let new = data::view(779, "fluid").unwrap();
        let old = data::view(777, "fluid").unwrap();
        let mut w = Writer::new();
        w.varint(1);
        w.str("minecraft:fluid");
        w.varint(1);
        w.str("minecraft:water");
        w.varint(1);
        w.varint(new.id("minecraft:water").unwrap() as i32);
        let out = run_down(779, 777, Phase::Play, "update_tags", w.into_vec());
        let mut r = Reader::new(&out[0].body);
        r.varint().unwrap();
        r.str().unwrap();
        r.varint().unwrap();
        r.str().unwrap();
        let n = r.varint().unwrap();
        let ids: Vec<i32> = (0..n).map(|_| r.varint().unwrap()).collect();
        assert!(ids.contains(&(old.id("minecraft:flowing_water").unwrap() as i32)));
    }

    #[test]
    fn teleport_accept_is_merged_with_position() {
        if !data::DATA_PRESENT {
            return;
        }
        let mut t = HopTranslator::new(777, 776);
        let mut out = Vec::new();
        t.up(
            Phase::Play,
            "accept_teleportation",
            Bytes::from_static(&[9]),
            &mut out,
        );
        assert!(out.is_empty());
        let mut w = Writer::new();
        for v in [1.0f64, 2.0, 3.0] {
            w.f64(v);
        }
        w.f32(4.0);
        w.f32(5.0);
        w.u8(0);
        t.up(
            Phase::Play,
            "move_player_pos_rot",
            Bytes::from(w.into_vec()),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "accept_teleportation");
        let mut r = Reader::new(&out[0].body);
        assert_eq!(r.varint(), Ok(9));
        assert_eq!(r.f64(), Ok(1.0));
    }
}
