use pumpkin_data::item_stack::ItemStack;
use pumpkin_nbt::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::text::TextComponent;
use pumpkin_util::version::JavaMinecraftVersion;
use serde_json::{Map, Number, Value};

const TEXT_COMPONENTS: &[&str] = &["minecraft:custom_name", "minecraft:item_name"];
const TEXT_LISTS: &[&str] = &["minecraft:lore"];
const BOOL_TEXT_KEYS: &[&str] = &["bold", "italic", "underlined", "strikethrough", "obfuscated"];

fn tag_to_json(tag: &NbtTag, in_text: bool) -> Value {
    match tag {
        NbtTag::End => Value::Null,
        NbtTag::Byte(b) if *b == 0 || *b == 1 => Value::Bool(*b == 1),
        NbtTag::Byte(b) => Value::Number(i64::from(*b).into()),
        NbtTag::Short(v) => Value::Number(i64::from(*v).into()),
        NbtTag::Int(v) => Value::Number(i64::from(*v).into()),
        NbtTag::Long(v) => Value::Number((*v).into()),
        NbtTag::Float(v) => Number::from_f64(f64::from(*v)).map_or(Value::Null, Value::Number),
        NbtTag::Double(v) => Number::from_f64(*v).map_or(Value::Null, Value::Number),
        NbtTag::String(s) => Value::String(s.to_string()),
        NbtTag::ByteArray(a) => Value::Array(a.iter().map(|v| Value::Number(i64::from(*v).into())).collect()),
        NbtTag::IntArray(a) => Value::Array(a.iter().map(|v| Value::Number(i64::from(*v).into())).collect()),
        NbtTag::LongArray(a) => Value::Array(a.iter().map(|v| Value::Number((*v).into())).collect()),
        NbtTag::List(l) => Value::Array(l.iter().map(|t| tag_to_json(t, in_text)).collect()),
        NbtTag::Compound(c) => {
            let mut m = Map::new();
            let mut keys: Vec<&Box<str>> = c.child_tags.keys().collect();
            keys.sort();
            for k in keys {
                let v = &c.child_tags[k];
                if in_text && BOOL_TEXT_KEYS.contains(&&**k) {
                    if let NbtTag::Byte(b) = v {
                        m.insert(k.to_string(), Value::Bool(*b != 0));
                        continue;
                    }
                }
                m.insert(k.to_string(), tag_to_json(v, in_text));
            }
            Value::Object(m)
        }
    }
}

fn json_to_tag(v: &Value) -> NbtTag {
    match v {
        Value::Null => NbtTag::String(String::new().into_boxed_str()),
        Value::Bool(b) => NbtTag::Byte(i8::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i32::try_from(i).map_or(NbtTag::Long(i), NbtTag::Int),
            None => NbtTag::Double(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => NbtTag::String(s.clone().into_boxed_str()),
        Value::Array(a) => NbtTag::List(a.iter().map(json_to_tag).collect()),
        Value::Object(m) => {
            let mut c = NbtCompound::new();
            for (k, v) in m {
                c.put(k, json_to_tag(v));
            }
            NbtTag::Compound(c)
        }
    }
}

fn text_to_tag(v: &Value) -> NbtTag {
    match serde_json::from_value::<TextComponent>(v.clone()) {
        Ok(t) => t.to_nbt_tag_for_version(&JavaMinecraftVersion::V_26_3),
        Err(_) => json_to_tag(v),
    }
}

pub fn stack_to_json(stack: &ItemStack) -> String {
    let Some(nbt) = stack.to_nbt() else { return String::new() };
    let mut out = Map::new();
    out.insert("id".to_string(), Value::String(nbt.get_string("id").unwrap_or("minecraft:air").to_string()));
    out.insert("count".to_string(), Value::Number(i64::from(stack.item_count).into()));
    if let Some(comps) = nbt.get_compound("components") {
        let mut cm = Map::new();
        for (k, v) in &comps.child_tags {
            let val = if &**k == "minecraft:custom_data" {
                Value::String(crate::snbt::write(v))
            } else if TEXT_COMPONENTS.contains(&&**k) || TEXT_LISTS.contains(&&**k) {
                tag_to_json(v, true)
            } else {
                tag_to_json(v, false)
            };
            cm.insert(k.to_string(), val);
        }
        if !cm.is_empty() {
            out.insert("components".to_string(), Value::Object(cm));
        }
    }
    Value::Object(out).to_string()
}

pub fn json_to_stack(json: &str) -> Option<ItemStack> {
    if json.is_empty() {
        return Some(ItemStack::EMPTY.clone());
    }
    let v: Value = serde_json::from_str(json).ok()?;
    let obj = v.as_object()?;
    let id = obj.get("id")?.as_str()?;
    let count = obj.get("count").and_then(Value::as_i64).unwrap_or(1);
    if id == "minecraft:air" || count <= 0 {
        return Some(ItemStack::EMPTY.clone());
    }
    let mut c = NbtCompound::new();
    c.put_string("id", id.to_string());
    c.put_int("count", i32::try_from(count.min(99)).unwrap_or(1));
    if let Some(Value::Object(comps)) = obj.get("components") {
        let mut cc = NbtCompound::new();
        for (k, v) in comps {
            let tag = if k == "minecraft:custom_data" {
                match v {
                    Value::String(s) => crate::snbt::parse(s).unwrap_or_else(|| NbtTag::Compound(NbtCompound::new())),
                    other => json_to_tag(other),
                }
            } else if TEXT_COMPONENTS.contains(&k.as_str()) {
                text_to_tag(v)
            } else if TEXT_LISTS.contains(&k.as_str()) {
                match v {
                    Value::Array(a) => NbtTag::List(a.iter().map(text_to_tag).collect()),
                    other => json_to_tag(other),
                }
            } else {
                json_to_tag(v)
            };
            cc.put(k, tag);
        }
        if !cc.is_empty() {
            c.put_compound("components", cc);
        }
    }
    ItemStack::read_item_stack(&c)
}
