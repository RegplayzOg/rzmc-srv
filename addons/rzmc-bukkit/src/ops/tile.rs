use pumpkin_core::block::entities::sign::SignEntityRef;
use pumpkin_data::dye_color::DyeColor;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use serde_json::{Value, json};

use super::Table;
use crate::codec::*;
use crate::facade::{PumpkinFacade, component, component_json};
use crate::items::stack_to_json;

fn pos_of(f: &PumpkinFacade, a: &[String]) -> Option<(std::sync::Arc<pumpkin_core::world::World>, BlockPos)> {
    let w = f.world(a.first()?)?;
    Some((w, BlockPos(Vector3::new(a.get(1)?.parse().ok()?, a.get(2)?.parse().ok()?, a.get(3)?.parse().ok()?))))
}

fn dye_name(c: DyeColor) -> String {
    format!("{c:?}").to_ascii_lowercase()
}

fn dye_of(name: &str) -> Option<DyeColor> {
    (0..16u8).filter_map(DyeColor::by_id).find(|c| dye_name(*c) == name.to_ascii_lowercase())
}

fn message_json(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()))
}

pub fn register(t: &mut Table) {
    t.named("block.sign.get", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let be = w.get_block_entity(&p)?;
        let sign = SignEntityRef::from_block_entity(be.as_ref())?;
        let text = sign.get_text(a.get(4).is_none_or(|s| s != "BACK"));
        let lines: Vec<Value> = text.get_messages(false).iter().map(|m| message_json(m)).collect();
        Some(json!({"lines": lines, "color": dye_name(text.get_color()), "glow": text.has_glowing_text()}).to_string())
    });
    t.named("block.sign.set", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let be = w.get_block_entity(&p)?;
        let sign = SignEntityRef::from_block_entity(be.as_ref())?;
        let text = sign.get_text(a.get(4).is_none_or(|s| s != "BACK"));
        let v: Value = serde_json::from_str(a.get(5)?).ok()?;
        for (i, line) in v.get("lines")?.as_array()?.iter().take(4).enumerate() {
            let json = component_json(&component(&line.to_string()));
            text.set_message(i, json.into_boxed_str(), None);
        }
        if let Some(c) = v.get("color").and_then(Value::as_str).and_then(dye_of) {
            text.set_color(c);
        }
        if let Some(g) = v.get("glow").and_then(Value::as_bool) {
            text.set_has_glowing_text(g);
        }
        w.update_block_entity(&be);
        ret_unit()
    });
    t.named("block.sign.waxed", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let be = w.get_block_entity(&p)?;
        Some(SignEntityRef::from_block_entity(be.as_ref())?.is_waxed().to_string())
    });
    t.named("block.sign.waxed.set", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let be = w.get_block_entity(&p)?;
        let sign = SignEntityRef::from_block_entity(be.as_ref())?;
        sign.set_waxed(a.get(4)? == "true");
        w.update_block_entity(&be);
        ret_unit()
    });
    t.named("container.read", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let inv = w.get_block_entity(&p)?.get_inventory()?;
        let items: Vec<Value> = (0..inv.size())
            .map(|i| {
                let s = inv.get_stack(i);
                if s.is_empty() { Value::Null } else { serde_json::from_str(&stack_to_json(&s)).unwrap_or(Value::Null) }
            })
            .collect();
        Some(Value::Array(items).to_string())
    });
    t.named("container.slot", |f, a| {
        let (w, p) = pos_of(f, a)?;
        let inv = w.get_block_entity(&p)?.get_inventory()?;
        let slot: usize = a.get(4)?.parse().ok()?;
        if slot >= inv.size() {
            return None;
        }
        inv.set_stack(slot, crate::items::json_to_stack(a.get(5).map_or("", String::as_str))?);
        ret_unit()
    });
}
