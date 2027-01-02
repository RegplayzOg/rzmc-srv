use std::sync::Arc;

use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::living::LivingEntity;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::potion::Effect;
use serde_json::{Value, json};
use uuid::Uuid;

use super::common::*;
use super::{Call, Table};
use crate::codec::*;
use crate::items::{json_to_stack, stack_to_json};

fn legacy_key(name: &str) -> String {
    let n = name.trim().to_ascii_lowercase();
    let mapped = match n.as_str() {
        "slow" => "slowness",
        "fast_digging" => "haste",
        "slow_digging" => "mining_fatigue",
        "increase_damage" => "strength",
        "heal" => "instant_health",
        "harm" => "instant_damage",
        "jump" => "jump_boost",
        "confusion" => "nausea",
        "damage_resistance" => "resistance",
        other => other,
    };
    strip_ns(mapped).to_string()
}

fn status_effect(name: &str) -> Option<&'static StatusEffect> {
    StatusEffect::from_name(&legacy_key(name))
}

fn parse_effect_string(s: &str) -> Option<Effect> {
    let body = string(s)?;
    let (head, amp_s) = body.rsplit_once("t-x")?;
    let ambient = head.contains(":(");
    let (name, dur) = head.rsplit_once(':')?;
    let duration: i32 = dur.trim_start_matches('(').trim().parse().ok()?;
    let amplifier: i32 = amp_s.trim_end_matches(')').trim().parse().ok()?;
    Some(Effect { effect_type: status_effect(name.trim_end_matches(':'))?, duration, amplifier: amplifier.clamp(0, 255) as u8, ambient, show_particles: true, show_icon: true, blend: false })
}

fn parse_effect_json(v: &Value) -> Option<Effect> {
    let key = v.get("type")?.as_str()?;
    Some(Effect {
        effect_type: status_effect(key)?,
        duration: v.get("duration")?.as_i64()? as i32,
        amplifier: v.get("amplifier").and_then(Value::as_i64).unwrap_or(0).clamp(0, 255) as u8,
        ambient: v.get("ambient").and_then(Value::as_bool).unwrap_or(false),
        show_particles: v.get("particles").and_then(Value::as_bool).unwrap_or(true),
        show_icon: v.get("icon").and_then(Value::as_bool).unwrap_or(true),
        blend: false,
    })
}

fn effect_json(e: &Effect) -> Value {
    json!({
        "type": e.effect_type.minecraft_name,
        "duration": e.duration,
        "amplifier": e.amplifier,
        "ambient": e.ambient,
        "particles": e.show_particles,
        "icon": e.show_icon,
    })
}

fn slot_of(name: &str) -> Option<EquipmentSlot> {
    Some(match name {
        "HAND" => EquipmentSlot::MAIN_HAND,
        "OFF_HAND" => EquipmentSlot::OFF_HAND,
        "FEET" => EquipmentSlot::FEET,
        "LEGS" => EquipmentSlot::LEGS,
        "CHEST" => EquipmentSlot::CHEST,
        "HEAD" => EquipmentSlot::HEAD,
        "BODY" => EquipmentSlot::BODY,
        _ => return None,
    })
}

fn named_living(f: &crate::facade::PumpkinFacade, a: &[String]) -> Option<Arc<dyn EntityBase>> {
    let e = find_entity(f, Uuid::parse_str(a.first()?).ok()?)?;
    e.get_living_entity()?;
    Some(e)
}

fn lv(e: &Arc<dyn EntityBase>) -> &LivingEntity {
    e.get_living_entity().expect("living entity checked by caller")
}

pub fn attribute(name: &str) -> Option<Attributes> {
    let n = strip_ns(name).replace("generic.", "").replace("player.", "").replace("zombie.", "");
    Some(match n.as_str() {
        "air_drag_modifier" => Attributes::AIR_DRAG_MODIFIER,
        "armor" => Attributes::ARMOR,
        "armor_toughness" => Attributes::ARMOR_TOUGHNESS,
        "attack_damage" => Attributes::ATTACK_DAMAGE,
        "attack_knockback" => Attributes::ATTACK_KNOCKBACK,
        "attack_speed" => Attributes::ATTACK_SPEED,
        "block_break_speed" => Attributes::BLOCK_BREAK_SPEED,
        "block_interaction_range" => Attributes::BLOCK_INTERACTION_RANGE,
        "burning_time" => Attributes::BURNING_TIME,
        "entity_interaction_range" => Attributes::ENTITY_INTERACTION_RANGE,
        "fall_damage_multiplier" => Attributes::FALL_DAMAGE_MULTIPLIER,
        "flying_speed" => Attributes::FLYING_SPEED,
        "follow_range" => Attributes::FOLLOW_RANGE,
        "gravity" => Attributes::GRAVITY,
        "jump_strength" => Attributes::JUMP_STRENGTH,
        "knockback_resistance" => Attributes::KNOCKBACK_RESISTANCE,
        "luck" => Attributes::LUCK,
        "max_absorption" => Attributes::MAX_ABSORPTION,
        "max_health" => Attributes::MAX_HEALTH,
        "mining_efficiency" => Attributes::MINING_EFFICIENCY,
        "movement_efficiency" => Attributes::MOVEMENT_EFFICIENCY,
        "movement_speed" => Attributes::MOVEMENT_SPEED,
        "oxygen_bonus" => Attributes::OXYGEN_BONUS,
        "safe_fall_distance" => Attributes::SAFE_FALL_DISTANCE,
        "scale" => Attributes::SCALE,
        "sneaking_speed" => Attributes::SNEAKING_SPEED,
        "spawn_reinforcements" => Attributes::SPAWN_REINFORCEMENTS,
        "step_height" => Attributes::STEP_HEIGHT,
        "submerged_mining_speed" => Attributes::SUBMERGED_MINING_SPEED,
        "sweeping_damage_ratio" => Attributes::SWEEPING_DAMAGE_RATIO,
        "tempt_range" => Attributes::TEMPT_RANGE,
        "water_movement_efficiency" => Attributes::WATER_MOVEMENT_EFFICIENCY,
        _ => return None,
    })
}

pub fn register(t: &mut Table) {
    t.call("entity", "getHealth", |f, c| {
        let e = living(f, c)?;
        ret_double(f64::from(lv(&e).health.load()))
    });
    t.call("entity", "setHealth", |f, c| {
        let e = living(f, c)?;
        let v = double(c.arg(0))?;
        if !v.is_finite() {
            return ret_unit();
        }
        match e.get_player() {
            Some(p) => p.set_health(v as f32),
            None => lv(&e).set_health(v as f32),
        }
        ret_unit()
    });
    t.call("entity", "getMaxHealth", |f, c| ret_double(f64::from(lv(&living(f, c)?).get_max_health())));
    t.call("entity", "setMaxHealth", |f, c| {
        let e = living(f, c)?;
        lv(&e).set_max_health(double(c.arg(0))?.max(1.0) as f32);
        ret_unit()
    });
    t.call("entity", "resetMaxHealth", |f, c| {
        let e = living(f, c)?;
        lv(&e).set_max_health(Attributes::MAX_HEALTH.default_value as f32);
        ret_unit()
    });
    t.call("entity", "heal", |f, c| {
        lv(&living(f, c)?).heal(double(c.arg(0))? as f32);
        ret_unit()
    });
    t.call("entity", "damage", |f, c| {
        let e = living(f, c)?;
        let amount = double(c.arg(0))? as f32;
        let src = if c.args.len() > 1 { find_entity(f, uuid(c.arg(1))?) } else { None };
        match src {
            Some(s) => e.damage_with_context(&*s, amount, DamageType::GENERIC, None, Some(&*s), Some(&*s)),
            None => e.damage(&*e, amount, DamageType::GENERIC),
        };
        ret_unit()
    });
    t.call("entity", "kill", |f, c| {
        let e = living(f, c)?;
        match e.get_player() {
            Some(p) => p.kill(),
            None => {
                lv(&e).set_health(0.0);
                e.damage(&*e, f32::MAX, DamageType::GENERIC_KILL);
            }
        }
        ret_unit()
    });
    t.call("entity", "getAbsorptionAmount", |f, c| ret_double(f64::from(lv(&living(f, c)?).get_absorption())));
    t.call("entity", "setAbsorptionAmount", |f, c| {
        lv(&living(f, c)?).set_absorption(double(c.arg(0))?.max(0.0) as f32);
        ret_unit()
    });
    t.call("entity", "isGliding", |f, c| ret_bool(living(f, c)?.get_entity().is_fall_flying()));
    t.call("entity", "setGliding", |f, c| {
        let e = living(f, c)?;
        if boolean(c.arg(0))? {
            e.get_entity().set_fall_flying(true);
        } else {
            e.get_entity().stop_fall_flying();
        }
        ret_unit()
    });
    t.call("entity", "isSwimming", |f, c| ret_bool(living(f, c)?.get_entity().is_swimming()));
    t.call("entity", "setSwimming", |f, c| {
        living(f, c)?.get_entity().set_swimming(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isSleeping", |f, c| {
        let e = living(f, c)?;
        ret_bool(e.get_player().map_or_else(|| e.get_entity().pose.load() == pumpkin_data::entity::EntityPose::Sleeping, |p| p.is_sleeping()))
    });
    t.call("entity", "isClimbing", |f, c| ret_bool(lv(&living(f, c)?).on_climbable()));
    t.call("entity", "getRemainingAir", |f, c| ret_int(i64::from(living(f, c)?.get_entity().air_supply.load(std::sync::atomic::Ordering::Relaxed))));
    t.call("entity", "setRemainingAir", |f, c| {
        living(f, c)?.get_entity().set_air_supply(int(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "getMaximumAir", |f, c| ret_int(i64::from(living(f, c)?.get_max_air_supply())));
    t.call("entity", "swingMainHand", |f, c| {
        lv(&living(f, c)?).swing_hand();
        ret_unit()
    });
    t.call("entity", "swingOffHand", |f, c| {
        lv(&living(f, c)?).swing_off_hand();
        ret_unit()
    });
    t.call("entity", "getEyeLocation", |f, c| {
        let e = living(f, c)?;
        let en = e.get_entity();
        let p = en.pos.load();
        ret_loc(&Loc { world: crate::names::world_name(&*world_of(f, &e)?), x: p.x, y: p.y + en.get_eye_height(), z: p.z, yaw: en.yaw.load(), pitch: en.pitch.load() })
    });
    t.call("entity", "addPotionEffect", |f, c: &Call| {
        let e = living(f, c)?;
        let Some(effect) = parse_effect_string(c.arg(0)) else { return ret_bool(false) };
        let force = boolean(c.arg(1)).unwrap_or(true);
        if force {
            lv(&e).remove_effect(effect.effect_type);
        }
        ret_bool(lv(&e).add_effect(effect))
    });
    t.call("entity", "addPotionEffects", |f, c| {
        let e = living(f, c)?;
        let mut all = true;
        for item in list(c.arg(0)) {
            match parse_effect_string(&item) {
                Some(effect) => {
                    lv(&e).remove_effect(effect.effect_type);
                    all &= lv(&e).add_effect(effect);
                }
                None => all = false,
            }
        }
        ret_bool(all)
    });
    t.call("entity", "hasPotionEffect", |f, c| {
        let e = living(f, c)?;
        let k = key(c.arg(0))?;
        ret_bool(status_effect(k).is_some_and(|s| lv(&e).has_effect(s)))
    });
    t.call("entity", "removePotionEffect", |f, c| {
        let e = living(f, c)?;
        let k = key(c.arg(0))?;
        let Some(s) = status_effect(k) else { return ret_bool(false) };
        let had = lv(&e).has_effect(s);
        lv(&e).remove_effect(s);
        ret_bool(had)
    });
    t.call("entity", "clearActivePotionEffects", |f, c| {
        lv(&living(f, c)?).remove_all_effects();
        ret_unit()
    });
    t.named("entity.effects", |f, a| {
        let e = named_living(f, a)?;
        let arr: Vec<Value> = lv(&e).active_effects.lock().ok()?.values().map(effect_json).collect();
        Some(Value::Array(arr).to_string())
    });
    t.named("entity.effect.add", |f, a| {
        let e = named_living(f, a)?;
        let v: Value = serde_json::from_str(a.get(1)?).ok()?;
        let Some(effect) = parse_effect_json(&v) else { return Some("false".to_string()) };
        if a.get(2).is_some_and(|s| s == "true") {
            lv(&e).remove_effect(effect.effect_type);
        }
        Some(lv(&e).add_effect(effect).to_string())
    });
    t.named("entity.effect.remove", |f, a| {
        let e = named_living(f, a)?;
        let s = status_effect(a.get(1)?)?;
        let had = lv(&e).has_effect(s);
        lv(&e).remove_effect(s);
        Some(had.to_string())
    });
    t.named("entity.equip.get", |f, a| {
        let e = named_living(f, a)?;
        let slot = slot_of(a.get(1)?)?;
        let stack = match e.get_player() {
            Some(p) => match slot {
                EquipmentSlot::MainHand(_) => p.inventory().held_item(),
                _ => p.inventory().equipment_slot_index(&slot).map_or_else(|| ItemStack::EMPTY.clone(), |i| p.inventory().get_slot(i)),
            },
            None => lv(&e).entity_equipment.lock().ok()?.get(&slot),
        };
        Some(stack_to_json(&stack))
    });
    t.named("entity.equip.set", |f, a| {
        let e = named_living(f, a)?;
        let slot = slot_of(a.get(1)?)?;
        let stack = json_to_stack(a.get(2).map_or("", String::as_str))?;
        match e.get_player() {
            Some(p) => {
                match slot {
                    EquipmentSlot::MainHand(_) => p.inventory().set_held_item(stack),
                    _ => {
                        if let Some(i) = p.inventory().equipment_slot_index(&slot) {
                            p.inventory().set_slot(i, stack);
                        }
                    }
                }
                p.sync_inventory_to_client();
            }
            None => {
                let l = lv(&e);
                l.entity_equipment.lock().ok()?.put(&slot, stack.clone());
                l.send_equipment_changes(&[(slot, stack)]);
            }
        }
        ret_unit()
    });
    t.named("entity.attribute.get", |f, a| {
        let e = named_living(f, a)?;
        let attr = attribute(a.get(1)?)?;
        let v = if a.get(2).is_some_and(|s| s == "base") { lv(&e).get_attribute_base(&attr) } else { lv(&e).get_attribute_value(&attr) };
        Some(v.to_string())
    });
    t.named("entity.attribute.set", |f, a| {
        let e = named_living(f, a)?;
        let attr = attribute(a.get(1)?)?;
        let v: f64 = a.get(3)?.parse().ok()?;
        if !v.is_finite() {
            return Some("false".to_string());
        }
        lv(&e).set_attribute_base(&attr, v);
        pumpkin_core::entity::attributes::send_attribute_updates_for_living(lv(&e), vec![attr]);
        Some("true".to_string())
    });
    t.named("attribute.default", |_, a| Some(attribute(a.first()?)?.default_value.to_string()));
}
