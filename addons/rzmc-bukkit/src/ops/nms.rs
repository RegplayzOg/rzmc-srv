use pumpkin_core::net::ClientPlatform;
use pumpkin_data::packet::clientbound::play as ids;
use pumpkin_nbt::Nbt;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::text::TextComponent;
use pumpkin_util::version::JavaMinecraftVersion;
use serde_json::Value;
use uuid::Uuid;

use super::Table;
use crate::codec::*;
use crate::facade::PumpkinFacade;

fn varint(b: &mut Vec<u8>, v: i32) {
    let mut v = v as u32;
    loop {
        if v & !0x7f == 0 {
            b.push(v as u8);
            return;
        }
        b.push((v & 0x7f) as u8 | 0x80);
        v >>= 7;
    }
}

fn string(b: &mut Vec<u8>, s: &str) {
    varint(b, s.len() as i32);
    b.extend_from_slice(s.as_bytes());
}

fn to_component(v: &Value) -> TextComponent {
    match v {
        Value::Null => TextComponent::text(""),
        Value::String(s) if s.starts_with('{') || s.starts_with('[') || s.starts_with('"') => serde_json::from_str::<TextComponent>(s).unwrap_or_else(|_| TextComponent::text(s.clone())),
        Value::String(s) => TextComponent::text(s.clone()),
        other => serde_json::from_value::<TextComponent>(other.clone()).unwrap_or_else(|_| TextComponent::text("")),
    }
}

fn component(b: &mut Vec<u8>, v: &Value) {
    match to_component(v).to_nbt_tag_for_version(&JavaMinecraftVersion::V_26_3) {
        NbtTag::Compound(c) => b.extend_from_slice(&Nbt::new(String::new(), c).write_unnamed()),
        NbtTag::String(s) => {
            b.push(8);
            b.extend_from_slice(&(s.len() as u16).to_be_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        _ => {
            b.push(8);
            b.extend_from_slice(&0u16.to_be_bytes());
        }
    }
}

fn optional_component(b: &mut Vec<u8>, v: &Value) {
    if v.is_null() {
        b.push(0);
    } else {
        b.push(1);
        component(b, v);
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn int_of(v: &Value, key: &str) -> i32 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0) as i32
}

fn bool_of(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn send(f: &PumpkinFacade, args: &[String], id: i32, body: Vec<u8>) -> Option<()> {
    let p = f.player(Uuid::parse_str(args.first()?).ok()?)?;
    let ClientPlatform::Java(client) = p.client.as_ref() else { return None };
    let mut out = Vec::with_capacity(body.len() + 3);
    varint(&mut out, id);
    out.extend_from_slice(&body);
    client.try_enqueue_packet(out.into());
    Some(())
}

fn number_format(b: &mut Vec<u8>, v: Option<&Value>) {
    match v {
        None | Some(Value::Null) => b.push(0),
        Some(fm) => {
            b.push(1);
            let kind = int_of(fm, "type");
            varint(b, kind);
            if kind == 2 {
                component(b, fm.get("value").unwrap_or(&Value::Null));
            } else if kind == 1 {
                component(b, fm.get("value").unwrap_or(&Value::Null));
            }
        }
    }
}

pub fn register(t: &mut Table) {
    t.named("nms.batch", |f, a| {
        let mut i = 0;
        while i < a.len() {
            let name = a[i].as_str();
            let n = a.get(i + 1)?.parse::<usize>().ok()?;
            let end = i + 2 + n;
            let slice = a.get(i + 2..end)?;
            super::dispatch(f, name, slice);
            i = end;
        }
        ret_unit()
    });
    t.named("nms.tab_info", |f, a| {
        let actions = a.get(1)?.parse::<u8>().ok()?;
        let entries: Value = serde_json::from_str(a.get(2)?).ok()?;
        let list = entries.as_array()?;
        let mut b = vec![actions];
        varint(&mut b, list.len() as i32);
        for e in list {
            let uuid = Uuid::parse_str(str_of(e, "uuid")).ok()?;
            b.extend_from_slice(uuid.as_bytes());
            if actions & 0x01 != 0 {
                string(&mut b, str_of(e, "name"));
                let props = e.get("props").and_then(Value::as_array).cloned().unwrap_or_default();
                varint(&mut b, props.len() as i32);
                for p in &props {
                    string(&mut b, str_of(p, "name"));
                    string(&mut b, str_of(p, "value"));
                    match p.get("signature").and_then(Value::as_str) {
                        Some(sig) => {
                            b.push(1);
                            string(&mut b, sig);
                        }
                        None => b.push(0),
                    }
                }
            }
            if actions & 0x02 != 0 {
                b.push(0);
            }
            if actions & 0x04 != 0 {
                varint(&mut b, int_of(e, "gameMode"));
            }
            if actions & 0x08 != 0 {
                b.push(u8::from(bool_of(e, "listed", true)));
            }
            if actions & 0x10 != 0 {
                varint(&mut b, int_of(e, "latency"));
            }
            if actions & 0x20 != 0 {
                optional_component(&mut b, e.get("displayName").unwrap_or(&Value::Null));
            }
            if actions & 0x40 != 0 {
                varint(&mut b, int_of(e, "listOrder"));
            }
            if actions & 0x80 != 0 {
                b.push(u8::from(bool_of(e, "hat", true)));
            }
        }
        send(f, a, ids::PLAYER_INFO_UPDATE.0, b)?;
        ret_unit()
    });
    t.named("nms.tab_remove", |f, a| {
        let rest = a.get(1..)?;
        let mut b = Vec::new();
        varint(&mut b, rest.len() as i32);
        for s in rest {
            b.extend_from_slice(Uuid::parse_str(s).ok()?.as_bytes());
        }
        send(f, a, ids::PLAYER_INFO_REMOVE.0, b)?;
        ret_unit()
    });
    t.named("nms.tab_header", |f, a| {
        let header: Value = serde_json::from_str(a.get(1)?).unwrap_or(Value::Null);
        let footer: Value = serde_json::from_str(a.get(2)?).unwrap_or(Value::Null);
        let mut b = Vec::new();
        component(&mut b, &header);
        component(&mut b, &footer);
        send(f, a, ids::TAB_LIST.0, b)?;
        ret_unit()
    });
    t.named("nms.team", |f, a| {
        let v: Value = serde_json::from_str(a.get(1)?).ok()?;
        let method = int_of(&v, "method");
        let mut b = Vec::new();
        string(&mut b, str_of(&v, "name"));
        b.push(method as u8);
        if method == 0 || method == 2 {
            component(&mut b, v.get("display").unwrap_or(&Value::Null));
            component(&mut b, v.get("prefix").unwrap_or(&Value::Null));
            component(&mut b, v.get("suffix").unwrap_or(&Value::Null));
            varint(&mut b, match str_of(&v, "visibility") {
                "never" => 1,
                "hideForOtherTeams" => 2,
                "hideForOwnTeam" => 3,
                _ => 0,
            });
            varint(&mut b, match str_of(&v, "collision") {
                "never" => 1,
                "pushOtherTeams" => 2,
                "pushOwnTeam" => 3,
                _ => 0,
            });
            let color = int_of(&v, "color");
            if (0..16).contains(&color) {
                b.push(1);
                varint(&mut b, color);
            } else {
                b.push(0);
            }
            b.push(int_of(&v, "flags") as u8);
        }
        if method == 0 || method == 3 || method == 4 {
            let players = v.get("players").and_then(Value::as_array).cloned().unwrap_or_default();
            varint(&mut b, players.len() as i32);
            for p in &players {
                string(&mut b, p.as_str().unwrap_or(""));
            }
        }
        send(f, a, ids::SET_PLAYER_TEAM.0, b)?;
        ret_unit()
    });
    t.named("nms.objective", |f, a| {
        let v: Value = serde_json::from_str(a.get(1)?).ok()?;
        let method = int_of(&v, "method");
        let mut b = Vec::new();
        string(&mut b, str_of(&v, "name"));
        b.push(method as u8);
        if method == 0 || method == 2 {
            component(&mut b, v.get("display").unwrap_or(&Value::Null));
            varint(&mut b, int_of(&v, "render"));
            number_format(&mut b, v.get("format"));
        }
        send(f, a, ids::SET_OBJECTIVE.0, b)?;
        ret_unit()
    });
    t.named("nms.display_objective", |f, a| {
        let slot = a.get(1)?.parse::<i32>().ok()?;
        let mut b = Vec::new();
        varint(&mut b, slot);
        string(&mut b, a.get(2).map_or("", String::as_str));
        send(f, a, ids::SET_DISPLAY_OBJECTIVE.0, b)?;
        ret_unit()
    });
    t.named("nms.score", |f, a| {
        let v: Value = serde_json::from_str(a.get(1)?).ok()?;
        let mut b = Vec::new();
        string(&mut b, str_of(&v, "holder"));
        string(&mut b, str_of(&v, "objective"));
        varint(&mut b, int_of(&v, "value"));
        optional_component(&mut b, v.get("display").unwrap_or(&Value::Null));
        number_format(&mut b, v.get("format"));
        send(f, a, ids::SET_SCORE.0, b)?;
        ret_unit()
    });
    t.named("nms.reset_score", |f, a| {
        let mut b = Vec::new();
        string(&mut b, a.get(1)?);
        match a.get(2) {
            Some(o) if !o.is_empty() => {
                b.push(1);
                string(&mut b, o);
            }
            _ => b.push(0),
        }
        send(f, a, ids::RESET_SCORE.0, b)?;
        ret_unit()
    });
}
