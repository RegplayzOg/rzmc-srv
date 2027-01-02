use crate::data::Phase;
use crate::wire::{Eof, R, Reader, Writer};
use bytes::Bytes;
use rzmc_nbt::{Compound, List, Tag};
use serde_json::Value;

include!("../data/lang_fallback.rs");

fn missing_table(to: i32) -> &'static [(&'static str, &'static str)] {
    match to {
        776 => LANG_MISSING_776,
        775 => LANG_MISSING_775,
        766..=774 => LANG_MISSING_774,
        _ => &[],
    }
}

pub fn fallback_for(to: i32, key: &str) -> Option<&'static str> {
    let table = missing_table(to);
    table
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| table[i].1)
}

fn legacy_events(c: &mut Compound) -> bool {
    let mut changed = false;
    if let Some(Tag::Compound(mut click)) = c.remove("click_event") {
        for key in ["url", "command", "path"] {
            if let Some(v) = click.remove(key) {
                click.insert("value", v);
            }
        }
        if let Some(Tag::Int(page)) = click.remove("page") {
            click.insert("value", Tag::String(page.to_string()));
        }
        c.insert("clickEvent", Tag::Compound(click));
        changed = true;
    }
    if let Some(Tag::Compound(mut hover)) = c.remove("hover_event") {
        match hover.get_string("action") {
            Some("show_text") => {
                if let Some(v) = hover.remove("value") {
                    hover.insert("contents", v);
                }
            }
            Some("show_item") => {
                let mut item = Compound::new();
                for key in ["id", "count"] {
                    if let Some(v) = hover.remove(key) {
                        item.insert(key, v);
                    }
                }
                hover.remove("components");
                hover.insert("contents", Tag::Compound(item));
            }
            Some("show_entity") => {
                let mut entity = Compound::new();
                if let Some(v) = hover.remove("id") {
                    entity.insert("type", v);
                }
                if let Some(v) = hover.remove("uuid") {
                    entity.insert("id", v);
                }
                if let Some(v) = hover.remove("name") {
                    entity.insert("name", v);
                }
                hover.insert("contents", Tag::Compound(entity));
            }
            _ => {}
        }
        c.insert("hoverEvent", Tag::Compound(hover));
        changed = true;
    }
    changed
}

pub fn tag_to_json(tag: &Tag) -> String {
    json_of(tag, "").to_string()
}

fn json_of(tag: &Tag, key: &str) -> Value {
    match tag {
        Tag::String(s) => Value::String(s.clone()),
        Tag::Byte(v)
            if matches!(
                key,
                "bold" | "italic" | "underlined" | "strikethrough" | "obfuscated" | "interpret"
            ) =>
        {
            Value::Bool(*v != 0)
        }
        Tag::Byte(v) => Value::from(*v),
        Tag::Short(v) => Value::from(*v),
        Tag::Int(v) => Value::from(*v),
        Tag::Long(v) => Value::from(*v),
        Tag::Float(v) => Value::from(f64::from(*v)),
        Tag::Double(v) => Value::from(*v),
        Tag::ByteArray(a) => Value::from(a.clone()),
        Tag::IntArray(a) => Value::from(a.clone()),
        Tag::LongArray(a) => Value::from(a.clone()),
        Tag::List(l) => Value::Array(l.iter().map(|e| json_of(e, key)).collect()),
        Tag::Compound(c) => match c.get("") {
            Some(only) if c.len() == 1 => json_of(only, key),
            _ => Value::Object(
                c.iter()
                    .map(|(k, v)| (k.to_owned(), json_of(v, k)))
                    .collect(),
            ),
        },
    }
}

fn fix_compound(to: i32, c: &mut Compound) -> bool {
    let mut changed = false;
    if !c.contains_key("fallback") {
        if let Some(text) = c.get_string("translate").and_then(|k| fallback_for(to, k)) {
            c.insert("fallback", Tag::String(text.to_owned()));
            changed = true;
        }
    }
    if let Some(extra) = c.get_mut("extra") {
        changed |= fix_tag(to, extra);
    }
    if let Some(with) = c.get_mut("with") {
        changed |= fix_tag(to, with);
    }
    if let Some(Tag::Compound(hover)) = c.get_mut("hover_event") {
        if let Some(value) = hover.get_mut("value") {
            changed |= fix_tag(to, value);
        }
        if let Some(name) = hover.get_mut("name") {
            changed |= fix_tag(to, name);
        }
    }
    if to <= 769 {
        changed |= legacy_events(c);
    }
    changed
}

pub fn fix_tag(to: i32, tag: &mut Tag) -> bool {
    match tag {
        Tag::Compound(c) => fix_compound(to, c),
        Tag::List(list) => {
            let mut items = std::mem::take(list).into_vec();
            let mut changed = false;
            for item in &mut items {
                changed |= fix_tag(to, item);
            }
            *list = List::from_vec(items).unwrap_or_default();
            changed
        }
        _ => false,
    }
}

fn fix_json_value(to: i32, v: &mut Value) -> bool {
    match v {
        Value::Array(items) => {
            let mut changed = false;
            for item in items {
                changed |= fix_json_value(to, item);
            }
            changed
        }
        Value::Object(map) => {
            let mut changed = false;
            if !map.contains_key("fallback") {
                let text = map
                    .get("translate")
                    .and_then(Value::as_str)
                    .and_then(|k| fallback_for(to, k));
                if let Some(text) = text {
                    map.insert("fallback".to_owned(), Value::String(text.to_owned()));
                    changed = true;
                }
            }
            for key in ["extra", "with"] {
                if let Some(child) = map.get_mut(key) {
                    changed |= fix_json_value(to, child);
                }
            }
            if let Some(Value::Object(hover)) = map.get_mut("hover_event") {
                for key in ["value", "name"] {
                    if let Some(child) = hover.get_mut(key) {
                        changed |= fix_json_value(to, child);
                    }
                }
            }
            changed
        }
        _ => false,
    }
}

pub fn fix_json(to: i32, text: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(text).ok()?;
    if fix_json_value(to, &mut value) {
        serde_json::to_string(&value).ok()
    } else {
        None
    }
}

pub fn handles(phase: Phase, name: &str) -> bool {
    match phase {
        Phase::Login => name == "login_disconnect",
        Phase::Configuration => name == "disconnect",
        Phase::Play => matches!(
            name,
            "system_chat"
                | "disguised_chat"
                | "set_action_bar_text"
                | "set_title_text"
                | "set_subtitle_text"
                | "disconnect"
                | "player_combat_kill"
                | "tab_list"
                | "boss_event"
        ),
        _ => false,
    }
}

fn skip_nbt(r: &mut Reader, spans: &mut Vec<(usize, usize)>) -> R<()> {
    let start = r.pos;
    r.nbt()?;
    spans.push((start, r.pos));
    Ok(())
}

fn component_spans(phase: Phase, name: &str, r: &mut Reader) -> R<Vec<(usize, usize)>> {
    let mut spans = Vec::new();
    match (phase, name) {
        (_, "system_chat")
        | (_, "set_action_bar_text")
        | (_, "set_title_text")
        | (_, "set_subtitle_text")
        | (_, "disconnect") => {
            skip_nbt(r, &mut spans)?;
        }
        (_, "disguised_chat") => {
            skip_nbt(r, &mut spans)?;
            r.varint()?;
            skip_nbt(r, &mut spans)?;
            if r.bool()? {
                skip_nbt(r, &mut spans)?;
            }
        }
        (_, "player_combat_kill") => {
            r.varint()?;
            skip_nbt(r, &mut spans)?;
        }
        (_, "tab_list") => {
            skip_nbt(r, &mut spans)?;
            skip_nbt(r, &mut spans)?;
        }
        (_, "boss_event") => {
            r.uuid()?;
            let action = r.varint()?;
            if action == 0 || action == 3 {
                skip_nbt(r, &mut spans)?;
            }
        }
        _ => {}
    }
    Ok(spans)
}

fn rewrite_nbt(to: i32, phase: Phase, name: &str, body: &[u8]) -> R<Option<Vec<u8>>> {
    let mut r = Reader::new(body);
    let spans = component_spans(phase, name, &mut r)?;
    let mut w = Writer::with_capacity(body.len() + 64);
    let mut cursor = 0;
    let mut changed = false;
    for (start, end) in spans {
        let mut slice = &body[start..end];
        let mut tag = rzmc_nbt::read_network(&mut slice).map_err(|_| Eof)?;
        if fix_tag(to, &mut tag) {
            w.bytes(&body[cursor..start]);
            w.nbt(&tag);
            cursor = end;
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    w.bytes(&body[cursor..]);
    Ok(Some(w.into_vec()))
}

fn rewrite_login_json(to: i32, body: &[u8]) -> R<Option<Vec<u8>>> {
    let mut r = Reader::new(body);
    let text = r.str()?;
    let Some(fixed) = fix_json(to, text) else {
        return Ok(None);
    };
    let mut w = Writer::with_capacity(fixed.len() + 4);
    w.str(&fixed);
    w.bytes(r.rest());
    Ok(Some(w.into_vec()))
}

pub fn rewrite(to: i32, phase: Phase, name: &str, body: &Bytes) -> Bytes {
    if missing_table(to).is_empty() {
        return body.clone();
    }
    let result = if phase == Phase::Login {
        rewrite_login_json(to, body)
    } else {
        rewrite_nbt(to, phase, name, body)
    };
    match result {
        Ok(Some(v)) => Bytes::from(v),
        _ => body.clone(),
    }
}
