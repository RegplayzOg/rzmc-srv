use crate::codec::{err, list_items, list_of, read_varint, take, write_varint, CodecError, R};
use crate::comps;
use crate::reg;
use crate::schema::{Custom, Lower, Schemas};
use crate::snbt;
use crate::typed;
use crate::typed2;
use washi_nbt::{Compound, Tag};

pub fn lower(l: &Lower, v: Tag) -> R<Tag> {
    match l {
        Lower::Wrap(f) => {
            let mut c = Compound::new();
            c.insert(f.clone(), v);
            Ok(Tag::Compound(c))
        }
        Lower::List => Ok(list_of(vec![v])),
        Lower::MinMax => {
            let mut c = Compound::new();
            c.insert("min", v.clone());
            c.insert("max", v);
            Ok(Tag::Compound(c))
        }
        Lower::Rgb => {
            let items = list_items(&v)?;
            if items.len() != 3 {
                return err("expected three floats");
            }
            let mut ch = [0i32; 3];
            for (i, t) in items.iter().enumerate() {
                let Some(n) = crate::codec::num_of(t) else {
                    return err("expected a number");
                };
                let f = n.to_f32();
                ch[i] = (f * 255.0).floor() as i32 & 0xFF;
            }
            Ok(Tag::Int(0xFF00_0000u32 as i32 | (ch[0] << 16) | (ch[1] << 8) | ch[2]))
        }
    }
}

pub fn norm(s: &Schemas, c: Custom, tag: &Tag) -> R<Tag> {
    let _ = s;
    match c {
        Custom::Text => crate::textnorm::norm_text(tag, 0),
        Custom::CustomData => match tag {
            Tag::Compound(_) => Ok(tag.clone()),
            Tag::String(v) => match snbt::parse(v) {
                Some(t @ Tag::Compound(_)) => Ok(t),
                _ => err("invalid snbt compound"),
            },
            _ => err("expected a compound or snbt string"),
        },
        Custom::Snbt => typed2::norm_snbt(tag),
        Custom::Patch => norm_patch(tag),
        Custom::TypedEntity => typed::norm_typed(tag, "minecraft:entity_type"),
        Custom::TypedBlockEntity => typed::norm_typed(tag, "minecraft:block_entity_type"),
        Custom::GlobalPos => typed::norm_global_pos(tag),
        Custom::Container => typed::norm_container(s, tag),
        Custom::Adventure => typed2::norm_adventure(s, tag),
        Custom::DebugStick => typed2::norm_debug_stick(tag),
        Custom::ComponentMap => norm_component_map(tag),
        Custom::PredicateMap => norm_predicate_map(s, tag),
        Custom::Profile => typed2::norm_profile(tag),
        Custom::Bounds => typed2::norm_bounds(tag),
    }
}

pub fn net_write(s: &Schemas, c: Custom, tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let _ = s;
    match c {
        Custom::Snbt => typed2::net_write_snbt(tag, out),
        Custom::Text | Custom::CustomData => {
            washi_nbt::write_network(out, tag).map_err(|e| CodecError(e.to_string()))
        }
        Custom::Patch => net_write_patch(tag, out),
        Custom::TypedEntity => typed::net_write_typed(tag, "minecraft:entity_type", out),
        Custom::TypedBlockEntity => typed::net_write_typed(tag, "minecraft:block_entity_type", out),
        Custom::GlobalPos => typed::net_write_global_pos(tag, out),
        Custom::Container => typed::net_write_container(tag, out),
        Custom::Adventure => typed2::net_write_adventure(s, tag, out),
        Custom::DebugStick => typed2::net_write_debug_stick(tag, out),
        Custom::ComponentMap => net_write_component_map(tag, out),
        Custom::PredicateMap => net_write_predicates(tag, out),
        Custom::Profile => typed2::net_write_profile(tag, out),
        Custom::Bounds => typed2::net_write_bounds(tag, out),
    }
}

pub fn net_read(s: &Schemas, c: Custom, buf: &mut &[u8]) -> R<Tag> {
    let _ = s;
    match c {
        Custom::Text => {
            let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
            crate::textnorm::norm_text(&t, 0)
        }
        Custom::Snbt => typed2::net_read_snbt(buf),
        Custom::CustomData => {
            let t = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
            match t {
                Tag::Compound(_) => Ok(t),
                _ => err("expected a compound"),
            }
        }
        Custom::Patch => net_read_patch(buf),
        Custom::TypedEntity => typed::net_read_typed(buf, "minecraft:entity_type"),
        Custom::TypedBlockEntity => typed::net_read_typed(buf, "minecraft:block_entity_type"),
        Custom::GlobalPos => typed::net_read_global_pos(buf),
        Custom::Container => typed::net_read_container(buf),
        Custom::Adventure => typed2::net_read_adventure(s, buf),
        Custom::DebugStick => typed2::net_read_debug_stick(buf),
        Custom::ComponentMap => net_read_component_map(buf),
        Custom::PredicateMap => net_read_predicates(buf),
        Custom::Profile => typed2::net_read_profile(buf),
        Custom::Bounds => typed2::net_read_bounds(buf),
    }
}

fn norm_patch(tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let keys: Vec<&str> = c.keys().collect();
    let mut entries: Vec<(u16, Option<Tag>)> = Vec::new();
    for (k, v) in c.iter() {
        let (removed, name) = match k.strip_prefix('!') {
            Some(n) => (true, n),
            None => (false, k),
        };
        let Some(ident) = reg::parse_identifier(name) else {
            return err(format!("invalid component key {k}"));
        };
        let Some(id) = comps::id_of(&ident) else {
            return err(format!("unknown component {ident}"));
        };
        if !crate::component::is_persistent(id) {
            return err(format!("component {ident} is not persistent"));
        }
        if removed {
            if !matches!(v, Tag::Compound(_)) {
                return err("removal marker must be a map");
            }
            entries.push((id, None));
        } else {
            entries.push((id, Some(comps::norm(id, v)?)));
        }
    }
    let mut finals: Vec<(u16, Option<Tag>)> = Vec::new();
    for i in crate::jorder::iteration_order(&keys) {
        let (id, v) = entries[i].clone();
        match finals.iter_mut().find(|e| e.0 == id) {
            Some(e) => e.1 = v,
            None => finals.push((id, v)),
        }
    }
    finals.sort_by_key(|e| e.0);
    let mut out = Compound::with_capacity(finals.len());
    for (id, v) in finals {
        let name = crate::component::name_of(id).unwrap_or("");
        match v {
            Some(t) => out.insert(name.to_owned(), t),
            None => out.insert(format!("!{name}"), Tag::Compound(Compound::new())),
        };
    }
    Ok(Tag::Compound(out))
}

pub fn net_write_patch(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut added: Vec<(u16, &Tag)> = Vec::new();
    let mut removed: Vec<u16> = Vec::new();
    for (k, v) in c.iter() {
        match k.strip_prefix('!') {
            Some(n) => match comps::id_of(n) {
                Some(id) => removed.push(id),
                None => return err("unknown component"),
            },
            None => match comps::id_of(k) {
                Some(id) => added.push((id, v)),
                None => return err("unknown component"),
            },
        }
    }
    added.sort_by_key(|e| e.0);
    removed.sort();
    write_varint(out, added.len() as i32);
    write_varint(out, removed.len() as i32);
    for (id, v) in added {
        write_varint(out, id as i32);
        comps::net_write(id, v, out)?;
    }
    for id in removed {
        write_varint(out, id as i32);
    }
    Ok(())
}

pub fn net_read_patch(buf: &mut &[u8]) -> R<Tag> {
    let added = read_varint(buf)?;
    let removed = read_varint(buf)?;
    if added < 0 || removed < 0 {
        return err("negative patch size");
    }
    let mut entries: Vec<(u16, bool, Tag)> = Vec::new();
    for _ in 0..added {
        let id = read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        entries.push((id as u16, false, comps::net_read(id as u16, buf)?));
    }
    for _ in 0..removed {
        let id = read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        entries.push((id as u16, true, Tag::Compound(Compound::new())));
    }
    entries.sort_by_key(|e| (e.0, e.1));
    let mut out = Compound::with_capacity(entries.len());
    for (id, rm, v) in entries {
        let name = crate::component::name_of(id).unwrap_or("");
        if rm {
            out.insert(format!("!{name}"), v);
        } else {
            out.insert(name.to_owned(), v);
        }
    }
    let _ = take;
    Ok(Tag::Compound(out))
}

fn norm_component_map(tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut entries: Vec<(u16, Tag)> = Vec::new();
    for (k, v) in c.iter() {
        let Some(ident) = reg::parse_identifier(k) else {
            return err("invalid component key");
        };
        let Some(id) = comps::id_of(&ident) else {
            return err("unknown component");
        };
        entries.push((id, comps::norm(id, v)?));
    }
    entries.sort_by_key(|e| e.0);
    let mut out = Compound::with_capacity(entries.len());
    for (id, v) in entries {
        out.insert(crate::component::name_of(id).unwrap_or("").to_owned(), v);
    }
    Ok(Tag::Compound(out))
}

fn net_write_component_map(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut entries: Vec<(u16, &Tag)> = Vec::new();
    for (k, v) in c.iter() {
        match comps::id_of(k) {
            Some(id) => entries.push((id, v)),
            None => return err("unknown component"),
        }
    }
    entries.sort_by_key(|e| e.0);
    write_varint(out, entries.len() as i32);
    for (id, v) in entries {
        write_varint(out, id as i32);
        comps::net_write(id, v, out)?;
    }
    Ok(())
}

fn net_read_component_map(buf: &mut &[u8]) -> R<Tag> {
    let n = read_varint(buf)?;
    if n < 0 {
        return err("negative size");
    }
    let mut entries: Vec<(u16, Tag)> = Vec::new();
    for _ in 0..n {
        let id = read_varint(buf)?;
        if id < 0 || id as usize >= crate::component::COUNT {
            return err("unknown component id");
        }
        entries.push((id as u16, comps::net_read(id as u16, buf)?));
    }
    entries.sort_by_key(|e| e.0);
    let mut out = Compound::with_capacity(entries.len());
    for (id, v) in entries {
        out.insert(crate::component::name_of(id).unwrap_or("").to_owned(), v);
    }
    Ok(Tag::Compound(out))
}

fn norm_predicate_map(s: &Schemas, tag: &Tag) -> R<Tag> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    let mut entries: Vec<(String, Tag)> = Vec::with_capacity(c.len());
    for (k, v) in c.iter() {
        let Some(ident) = reg::parse_identifier(k) else {
            return err("invalid predicate key");
        };
        let is_pred = reg::id_of("minecraft:data_component_predicate_type", &ident).is_some();
        let is_comp = comps::id_of(&ident).is_some();
        if !is_pred && !is_comp {
            return err("unknown predicate type");
        }
        let value = if is_pred {
            match ident.as_str() {
                "minecraft:custom_data" => typed2::norm_snbt(v)?,
                "minecraft:damage" => norm_named(s, "pred_damage", v)?,
                "minecraft:enchantments" | "minecraft:stored_enchantments" => norm_named(s, "pred_enchants", v)?,
                _ => v.clone(),
            }
        } else {
            v.clone()
        };
        entries.push((ident, value));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Compound::with_capacity(entries.len());
    for (k, v) in entries {
        out.insert(k, v);
    }
    Ok(Tag::Compound(out))
}

fn norm_named(s: &Schemas, name: &str, v: &Tag) -> R<Tag> {
    match s.names.get(name) {
        Some(t) => crate::codec::norm(s, *t, v),
        None => Ok(v.clone()),
    }
}

fn net_write_predicates(tag: &Tag, out: &mut Vec<u8>) -> R<()> {
    let Tag::Compound(c) = tag else {
        return err("expected a map");
    };
    write_varint(out, c.len() as i32);
    for (k, v) in c.iter() {
        if let Some(id) = reg::id_of("minecraft:data_component_predicate_type", k) {
            out.push(1);
            write_varint(out, id as i32);
        } else if let Some(id) = comps::id_of(k) {
            out.push(0);
            write_varint(out, id as i32);
        } else {
            return err("unknown predicate type");
        }
        let nbt = match v {
            Tag::String(sv) if k == "minecraft:custom_data" => snbt::parse(sv).unwrap_or_else(|| v.clone()),
            _ => v.clone(),
        };
        washi_nbt::write_network(out, &nbt).map_err(|e| CodecError(e.to_string()))?;
    }
    Ok(())
}

fn net_read_predicates(buf: &mut &[u8]) -> R<Tag> {
    let n = read_varint(buf)?;
    if n < 0 {
        return err("negative size");
    }
    let mut out = Compound::new();
    for _ in 0..n {
        let left = take(buf, 1)?[0] != 0;
        let id = read_varint(buf)?;
        let name = if id < 0 {
            None
        } else if left {
            reg::name_of("minecraft:data_component_predicate_type", id as u32)
        } else {
            crate::component::name_of(id as u16)
        };
        let Some(name) = name else {
            return err("unknown predicate type id");
        };
        let v = washi_nbt::read_network(buf).map_err(|e| CodecError(e.to_string()))?;
        let v = if name == "minecraft:custom_data" && left { typed2::norm_snbt(&v)? } else { v };
        out.insert(name.to_owned(), v);
    }
    Ok(Tag::Compound(out))
}
