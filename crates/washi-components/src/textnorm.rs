use crate::codec::{err, list_items, list_of, num_of, R};
use crate::reg;
use washi_nbt::{Compound, Tag};

const NAMED: [(&str, u32); 16] = [
    ("black", 0x000000),
    ("dark_blue", 0x0000AA),
    ("dark_green", 0x00AA00),
    ("dark_aqua", 0x00AAAA),
    ("dark_red", 0xAA0000),
    ("dark_purple", 0xAA00AA),
    ("gold", 0xFFAA00),
    ("gray", 0xAAAAAA),
    ("dark_gray", 0x555555),
    ("blue", 0x5555FF),
    ("green", 0x55FF55),
    ("aqua", 0x55FFFF),
    ("red", 0xFF5555),
    ("light_purple", 0xFF55FF),
    ("yellow", 0xFFFF55),
    ("white", 0xFFFFFF),
];

const BOOLS: [&str; 5] = ["bold", "italic", "underlined", "strikethrough", "obfuscated"];

fn norm_color(t: &Tag) -> R<Tag> {
    let Tag::String(s) = t else {
        return err("color must be a string");
    };
    if NAMED.iter().any(|n| n.0 == s) {
        return Ok(Tag::String(s.clone()));
    }
    if let Some(h) = s.strip_prefix('#') {
        if !h.is_empty() && h.len() <= 6 && h.bytes().all(|c| c.is_ascii_hexdigit()) {
            let v = u32::from_str_radix(h, 16).unwrap_or(0);
            return Ok(Tag::String(format!("#{:06X}", v)));
        }
    }
    err("invalid color")
}

fn norm_shadow(t: &Tag) -> R<Tag> {
    match t {
        Tag::List(_) | Tag::IntArray(_) => {
            let items = list_items(t)?;
            if items.len() != 4 {
                return err("shadow_color must have four components");
            }
            let mut ch = [0i32; 4];
            for (i, e) in items.iter().enumerate() {
                let Some(n) = num_of(e) else {
                    return err("expected a number");
                };
                ch[i] = (n.to_f32() * 255.0).floor() as i32 & 0xFF;
            }
            Ok(Tag::Int((ch[3] << 24) | (ch[0] << 16) | (ch[1] << 8) | ch[2]))
        }
        _ => match num_of(t) {
            Some(n) => Ok(Tag::Int(n.to_i32())),
            None => err("expected a number"),
        },
    }
}

fn norm_id(t: &Tag) -> R<Tag> {
    match t {
        Tag::String(s) => match reg::parse_identifier(s) {
            Some(i) => Ok(Tag::String(i)),
            None => err("invalid identifier"),
        },
        _ => err("expected a string"),
    }
}

fn want_string(c: &Compound, key: &str) -> R<String> {
    match c.get(key) {
        Some(Tag::String(s)) => Ok(s.clone()),
        _ => err(format!("{key} must be a string")),
    }
}

pub fn norm_text(tag: &Tag, depth: u32) -> R<Tag> {
    if depth > 128 {
        return err("component too deeply nested");
    }
    match tag {
        Tag::String(_) => Ok(tag.clone()),
        Tag::List(_) | Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => {
            let items = list_items(tag)?;
            if items.is_empty() {
                return err("List must have contents");
            }
            let parent = norm_text(&items[0], depth + 1)?;
            let mut rec = match parent {
                Tag::String(s) => {
                    let mut c = Compound::new();
                    c.insert("text", Tag::String(s));
                    c
                }
                Tag::Compound(c) => c,
                _ => return err("bad component"),
            };
            let mut extra: Vec<Tag> = match rec.get("extra") {
                Some(Tag::List(l)) => l.iter().cloned().collect(),
                _ => Vec::new(),
            };
            for it in &items[1..] {
                extra.push(norm_text(it, depth + 1)?);
            }
            if !extra.is_empty() {
                rec.insert("extra", list_of(extra));
            }
            Ok(collapse(rec))
        }
        Tag::Compound(c) => norm_record(c, depth),
        _ => err("expected a component"),
    }
}

fn norm_record(c: &Compound, depth: u32) -> R<Tag> {
    let mut out = Compound::new();
    let kind = match c.get("type") {
        Some(Tag::String(t)) => {
            let Some(id) = reg::parse_identifier(t) else {
                return err("invalid component type");
            };
            let _ = id;
            match t.as_str() {
                "text" => "text",
                "translatable" => "translate",
                "score" => "score",
                "selector" => "selector",
                "keybind" => "keybind",
                "nbt" => "nbt",
                "object" => "object",
                _ => return err("unknown component type"),
            }
        }
        Some(_) => return err("type must be a string"),
        None => {
            let mut found = None;
            for k in ["text", "translate", "score", "selector", "keybind", "nbt", "object"] {
                if c.contains_key(k) {
                    found = Some(k);
                    break;
                }
            }
            match found {
                Some(k) => k,
                None => return err("Don't know how to turn into a component"),
            }
        }
    };
    match kind {
        "text" => {
            out.insert("text", Tag::String(want_string(c, "text")?));
        }
        "translate" => {
            out.insert("translate", Tag::String(want_string(c, "translate")?));
            if let Some(f) = c.get("fallback") {
                match f {
                    Tag::String(_) => {
                        out.insert("fallback", f.clone());
                    }
                    _ => return err("fallback must be a string"),
                }
            }
            if let Some(w) = c.get("with") {
                let items = list_items(w)?;
                let mut v = Vec::new();
                for it in &items {
                    v.push(match it {
                        Tag::Compound(_) | Tag::List(_) => norm_text(it, depth + 1)?,
                        Tag::String(_) => it.clone(),
                        other => match num_of(other) {
                            Some(_) => other.clone(),
                            None => return err("bad translation argument"),
                        },
                    });
                }
                if !v.is_empty() {
                    out.insert("with", list_of(v));
                }
            }
        }
        "score" => {
            let Some(Tag::Compound(s)) = c.get("score") else {
                return err("score must be a compound");
            };
            let mut so = Compound::new();
            so.insert("name", Tag::String(want_string(s, "name")?));
            so.insert("objective", Tag::String(want_string(s, "objective")?));
            out.insert("score", Tag::Compound(so));
        }
        "selector" => {
            out.insert("selector", Tag::String(want_string(c, "selector")?));
            if let Some(sep) = c.get("separator") {
                out.insert("separator", norm_text(sep, depth + 1)?);
            }
        }
        "keybind" => {
            out.insert("keybind", Tag::String(want_string(c, "keybind")?));
        }
        "nbt" => {
            out.insert("nbt", Tag::String(want_string(c, "nbt")?));
            if let Some(i) = c.get("interpret") {
                match num_of(i) {
                    Some(n) => {
                        let b = match n {
                            crate::codec::Num::I(v) => v != 0,
                            crate::codec::Num::F(v) => v != 0.0,
                        };
                        if b {
                            out.insert("interpret", Tag::Byte(1));
                        }
                    }
                    None => return err("interpret must be a boolean"),
                }
            }
            if let Some(sep) = c.get("separator") {
                out.insert("separator", norm_text(sep, depth + 1)?);
            }
            let mut sources = 0;
            for k in ["block", "entity", "storage"] {
                if let Some(v) = c.get(k) {
                    sources += 1;
                    match (k, v) {
                        ("storage", _) => {
                            out.insert(k, norm_id(v)?);
                        }
                        (_, Tag::String(_)) => {
                            out.insert(k, v.clone());
                        }
                        _ => return err("invalid nbt source"),
                    }
                }
            }
            if sources == 0 {
                return err("missing nbt source");
            }
        }
        _ => {
            for k in ["atlas", "sprite", "player", "fallback"] {
                if let Some(v) = c.get(k) {
                    out.insert(k, v.clone());
                }
            }
            if !out.contains_key("sprite") && !out.contains_key("player") {
                return err("object component needs sprite or player");
            }
        }
    }
    if let Some(e) = c.get("extra") {
        let items = list_items(e)?;
        if items.is_empty() {
            return err("List must have contents");
        }
        let mut v = Vec::new();
        for it in &items {
            v.push(norm_text(it, depth + 1)?);
        }
        out.insert("extra", list_of(v));
    }
    if let Some(v) = c.get("color") {
        out.insert("color", norm_color(v)?);
    }
    if let Some(v) = c.get("shadow_color") {
        out.insert("shadow_color", norm_shadow(v)?);
    }
    for k in BOOLS {
        if let Some(v) = c.get(k) {
            match num_of(v) {
                Some(n) => {
                    let b = match n {
                        crate::codec::Num::I(x) => x != 0,
                        crate::codec::Num::F(x) => x != 0.0,
                    };
                    out.insert(k, Tag::Byte(b as i8));
                }
                None => return err("expected a boolean"),
            }
        }
    }
    if let Some(v) = c.get("insertion") {
        match v {
            Tag::String(_) => {
                out.insert("insertion", v.clone());
            }
            _ => return err("insertion must be a string"),
        }
    }
    if let Some(v) = c.get("font") {
        out.insert("font", norm_id(v)?);
    }
    for k in ["click_event", "hover_event"] {
        if let Some(v) = c.get(k) {
            match v {
                Tag::Compound(_) => {
                    out.insert(k, v.clone());
                }
                _ => return err("event must be a compound"),
            }
        }
    }
    Ok(collapse(out))
}

fn collapse(c: Compound) -> Tag {
    if c.len() == 1 {
        if let Some(Tag::String(s)) = c.get("text") {
            return Tag::String(s.clone());
        }
    }
    Tag::Compound(c)
}
