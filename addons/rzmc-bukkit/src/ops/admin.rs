use std::sync::Arc;

use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::attributes::{Modifier, ModifierOperation};
use pumpkin_core::world::World;
use pumpkin_data::Block;
use pumpkin_data::game_rules::{GameRule, GameRuleValue};
use pumpkin_data::item::Item;
use pumpkin_data::statistic::{CustomStatistic, StatisticCategory};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use uuid::Uuid;

use super::common::*;
use super::{Call, Table};
use crate::codec::*;
use crate::facade::PumpkinFacade;

fn legacy_rule(name: &str) -> String {
    match name {
        "doDaylightCycle" => "advance_time",
        "doWeatherCycle" => "advance_weather",
        "doMobSpawning" => "spawn_mobs",
        "doMobLoot" => "mob_drops",
        "doTileDrops" => "block_drops",
        "doEntityDrops" => "entity_drops",
        "doInsomnia" => "spawn_phantoms",
        "doPatrolSpawning" => "spawn_patrols",
        "doTraderSpawning" => "spawn_wandering_traders",
        "doWardenSpawning" => "spawn_wardens",
        "doLimitedCrafting" => "limited_crafting",
        "doImmediateRespawn" => "immediate_respawn",
        "naturalRegeneration" => "natural_health_regeneration",
        "announceAdvancements" => "show_advancement_messages",
        "maxCommandChainLength" => "max_command_sequence_length",
        other => {
            let mut out = String::new();
            for c in other.chars() {
                if c.is_ascii_uppercase() {
                    out.push('_');
                    out.push(c.to_ascii_lowercase());
                } else {
                    out.push(c);
                }
            }
            return out;
        }
    }
    .to_string()
}

fn rule_of(arg: &str) -> Option<GameRule> {
    let raw = key(arg).or_else(|| string(arg))?;
    let snake = legacy_rule(strip_ns(raw));
    GameRule::all().iter().find(|r| r.to_string() == snake).cloned()
}

fn rule_ret(v: GameRuleValue<i64, bool>) -> Option<String> {
    match v {
        GameRuleValue::Int(i) => ret_int(i),
        GameRuleValue::Bool(b) => ret_bool(b),
    }
}

fn world_arg(f: &PumpkinFacade, c: &Call) -> Option<Arc<World>> {
    f.world(c.owner(0))
}

fn attribute_name_to_key(name: &str) -> &str {
    strip_ns(name)
}

fn stat_target(name: &str, qualifier: Option<&str>) -> Option<(StatisticCategory, i32)> {
    let item_id = |q: &str| Item::from_registry_key(strip_ns(&q.to_ascii_lowercase())).map(|i| i32::from(i.id));
    let block_id = |q: &str| Block::from_registry_key(strip_ns(&q.to_ascii_lowercase())).map(|b| i32::from(b.id.as_u16()));
    match name {
        "MINE_BLOCK" => Some((StatisticCategory::Mined, block_id(qualifier?)?)),
        "BREAK_ITEM" => Some((StatisticCategory::Broken, item_id(qualifier?)?)),
        "CRAFT_ITEM" => Some((StatisticCategory::Crafted, item_id(qualifier?)?)),
        "USE_ITEM" => Some((StatisticCategory::Used, item_id(qualifier?)?)),
        "PICKUP" => Some((StatisticCategory::PickedUp, item_id(qualifier?)?)),
        "DROP" if qualifier.is_some() => Some((StatisticCategory::Dropped, item_id(qualifier?)?)),
        other => {
            let want = other.replace('_', "").to_ascii_lowercase();
            (0..200).find_map(|i| {
                let s = CustomStatistic::from_i32(i)?;
                (format!("{s:?}").to_ascii_lowercase() == want).then_some((StatisticCategory::Custom, i))
            })
        }
    }
}

fn stat_call(f: &PumpkinFacade, c: &Call) -> Option<(Arc<pumpkin_core::entity::player::Player>, StatisticCategory, i32, usize)> {
    let p = player(f, c)?;
    let name = enum_name(c.arg(0))?;
    let (qualifier, next) = if c.args.len() > 1 && !int_like(c.arg(1)) { (material(c.arg(1)).or_else(|| enum_name(c.arg(1))), 2) } else { (None, 1) };
    let (cat, id) = stat_target(name, qualifier)?;
    Some((p, cat, id, next))
}

fn int_like(s: &str) -> bool {
    matches!(tag(s), 'i' | 'l')
}

fn slab(origin: f64, dir: f64, lo: f64, hi: f64, near: &mut f64, far: &mut f64) -> bool {
    if dir.abs() < 1e-12 {
        return origin >= lo && origin <= hi;
    }
    let (mut a, mut b) = ((lo - origin) / dir, (hi - origin) / dir);
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    *near = near.max(a);
    *far = far.min(b);
    *near <= *far
}

fn face_name(axis: usize, step_positive: bool) -> &'static str {
    match (axis, step_positive) {
        (0, true) => "WEST",
        (0, false) => "EAST",
        (1, true) => "DOWN",
        (1, false) => "UP",
        (_, true) => "NORTH",
        (_, false) => "SOUTH",
    }
}

pub fn register(t: &mut Table) {
    t.named("worldborder.get", |f, a| {
        let w = f.world(a.first()?)?;
        let b = w.worldborder.lock().ok()?;
        let v = match a.get(1)?.as_str() {
            "size" => b.new_diameter,
            "centerX" => b.center_x,
            "centerZ" => b.center_z,
            "damageBuffer" => f64::from(b.buffer),
            "damageAmount" => f64::from(b.damage_per_block),
            "warningTime" => f64::from(b.warning_time),
            "warningDistance" => f64::from(b.warning_blocks),
            _ => return Some(String::new()),
        };
        Some(v.to_string())
    });
    t.named("worldborder.set", |f, a| {
        let w = f.world(a.first()?)?;
        let value = a.get(2)?;
        let mut b = w.worldborder.lock().ok()?;
        match a.get(1)?.as_str() {
            "size" => {
                let d: f64 = value.parse().ok()?;
                b.set_diameter(&w, d, None);
            }
            "lerp" => {
                let (secs, size) = value.split_once(',')?;
                b.set_diameter(&w, size.parse().ok()?, Some((secs.parse::<f64>().ok()? * 1000.0) as i64));
            }
            "centerX" => {
                let z = b.center_z;
                b.set_center(&w, value.parse().ok()?, z);
            }
            "centerZ" => {
                let x = b.center_x;
                b.set_center(&w, x, value.parse().ok()?);
            }
            "damageBuffer" => b.buffer = value.parse().ok()?,
            "damageAmount" => b.damage_per_block = value.parse().ok()?,
            "warningTime" => b.set_warning_delay(&w, value.parse::<f64>().ok()? as i32),
            "warningDistance" => b.set_warning_distance(&w, value.parse::<f64>().ok()? as i32),
            _ => return None,
        }
        ret_unit()
    });
    t.named("worldborder.reset", |f, a| {
        let w = f.world(a.first()?)?;
        w.worldborder.lock().ok()?.reset(&w);
        ret_unit()
    });
    t.call("world", "getGameRuleValue", |f, c| {
        let w = world_arg(f, c)?;
        let rule = rule_of(c.arg(0))?;
        let v = w.get_game_rule(&rule);
        if tag(c.arg(0)) == 's' {
            ret_str(&v.to_string())
        } else {
            rule_ret(v)
        }
    });
    t.call("world", "setGameRule", |f, c| {
        let w = world_arg(f, c)?;
        let rule = rule_of(c.arg(0))?;
        let value = match w.get_game_rule(&rule) {
            GameRuleValue::Bool(_) => GameRuleValue::Bool(boolean(c.arg(1))?),
            GameRuleValue::Int(_) => GameRuleValue::Int(long(c.arg(1))?),
        };
        ret_bool(w.set_game_rule(&rule, value))
    });
    t.call("world", "setGameRuleValue", |f, c| {
        let w = world_arg(f, c)?;
        let rule = rule_of(c.arg(0))?;
        let text = string(c.arg(1))?;
        let value = match w.get_game_rule(&rule) {
            GameRuleValue::Bool(_) => GameRuleValue::Bool(text.parse().ok()?),
            GameRuleValue::Int(_) => GameRuleValue::Int(text.parse().ok()?),
        };
        ret_bool(w.set_game_rule(&rule, value))
    });
    t.call("world", "getGameRules", |f, c| {
        world_arg(f, c)?;
        let names: Vec<String> = GameRule::all().iter().map(|r| format!("s{r}")).collect();
        ret_list(&names)
    });
    t.call("world", "isGameRule", |f, c| {
        world_arg(f, c)?;
        ret_bool(rule_of(c.arg(0)).is_some())
    });
    t.call("world", "getBiome", |f, c| {
        let w = world_arg(f, c)?;
        let (x, y, z) = match location(c.arg(0)) {
            Some(l) => (l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32),
            None => (int(c.arg(0))?, int(c.arg(1))?, int(c.arg(2))?),
        };
        ret_key(w.get_biome(&BlockPos(Vector3::new(x, y, z))).registry_id)
    });
    t.call("world", "getNearbyEntities", |f, c| {
        let w = world_arg(f, c)?;
        let (center, next) = match location(c.arg(0)) {
            Some(l) => (pos_of(&l), 1),
            None => (Vector3::new(double(c.arg(0))?, double(c.arg(1))?, double(c.arg(2))?), 3),
        };
        let (dx, dy, dz) = (double(c.arg(next))?, double(c.arg(next + 1)).unwrap_or(0.0), double(c.arg(next + 2)).unwrap_or(0.0));
        let near = |p: Vector3<f64>| (p.x - center.x).abs() <= dx && (p.y - center.y).abs() <= dy && (p.z - center.z).abs() <= dz;
        let mut ids: Vec<String> = w.entities.load().iter().filter(|e| near(e.get_entity().pos.load())).map(|e| format!("E{}", e.get_entity().entity_uuid)).collect();
        ids.extend(w.players.load().iter().filter(|p| near(p.position())).map(|p| format!("E{}", p.gameprofile.id)));
        ret_list(&ids)
    });
    t.call("entity", "getStatistic", |f, c| {
        let (p, cat, id, _) = stat_call(f, c)?;
        ret_int(i64::from(p.get_stat(cat, id)))
    });
    t.call("entity", "setStatistic", |f, c| {
        let (p, cat, id, next) = stat_call(f, c)?;
        p.set_stat(cat, id, int(c.arg(next))?);
        ret_unit()
    });
    t.call("entity", "incrementStatistic", |f, c| {
        let (p, cat, id, next) = stat_call(f, c)?;
        p.increment_stat(cat, id, int(c.arg(next)).unwrap_or(1));
        ret_unit()
    });
    t.call("entity", "decrementStatistic", |f, c| {
        let (p, cat, id, next) = stat_call(f, c)?;
        p.increment_stat(cat, id, -int(c.arg(next)).unwrap_or(1));
        ret_unit()
    });
    t.named("entity.attribute.modifier", |f, a| {
        let e = find_entity(f, Uuid::parse_str(a.first()?).ok()?)?;
        let living = e.get_living_entity()?;
        let attr = super::living::attribute(attribute_name_to_key(a.get(1)?))?;
        let id = a.get(2)?.clone();
        let remove = a.get(6).is_some_and(|s| s == "remove");
        let mut changed = false;
        if remove {
            living.update_attribute(&attr, |inst| {
                changed = inst.modifiers.iter().any(|m| m.id == id);
                inst.remove_modifier(&id);
            });
        } else {
            let amount: f64 = a.get(3)?.parse().ok()?;
            let operation = match a.get(4).map(String::as_str) {
                Some("ADD_SCALAR") => ModifierOperation::MultiplyBase,
                Some("MULTIPLY_SCALAR_1") => ModifierOperation::MultiplyTotal,
                _ => ModifierOperation::Add,
            };
            living.update_attribute(&attr, |inst| inst.add_or_replace_modifier(Modifier { id: id.clone(), amount, operation }));
            changed = true;
        }
        pumpkin_core::entity::attributes::send_attribute_updates_for_living(living, vec![attr]);
        Some(changed.to_string())
    });
    t.named("world.ray_blocks", |f, a| {
        let w = f.world(a.first()?)?;
        let n = |i: usize| a.get(i).and_then(|s| s.parse::<f64>().ok());
        let (o, d, max) = ([n(1)?, n(2)?, n(3)?], [n(4)?, n(5)?, n(6)?], n(7)?);
        let fluids = a.get(8).is_some_and(|m| m != "NEVER");
        let ignore_passable = a.get(9).is_some_and(|s| s == "true");
        let mut cell = [o[0].floor() as i32, o[1].floor() as i32, o[2].floor() as i32];
        let step = [if d[0] > 0.0 { 1 } else { -1 }, if d[1] > 0.0 { 1 } else { -1 }, if d[2] > 0.0 { 1 } else { -1 }];
        let mut t_max = [0.0f64; 3];
        let mut t_delta = [f64::INFINITY; 3];
        for i in 0..3 {
            if d[i].abs() > 1e-12 {
                let next = if step[i] > 0 { f64::from(cell[i] + 1) } else { f64::from(cell[i]) };
                t_max[i] = (next - o[i]) / d[i];
                t_delta[i] = (1.0 / d[i]).abs();
            } else {
                t_max[i] = f64::INFINITY;
            }
        }
        let mut dist = 0.0;
        let mut face = "";
        for _ in 0..512 {
            let pos = BlockPos(Vector3::new(cell[0], cell[1], cell[2]));
            let (block, state) = w.get_block_and_state(&pos);
            let liquid = matches!(block.name, "water" | "lava");
            let solid = !state.collision_shapes.is_empty() && !(ignore_passable && state.collision_shapes.is_empty());
            if !state.is_air() && ((solid && !liquid) || (fluids && liquid)) {
                let hit = [o[0] + d[0] * dist, o[1] + d[1] * dist, o[2] + d[2] * dist];
                return Some(format!("R{};{};{};{};B{}|{}|{}|{};", hit[0], hit[1], hit[2], face, crate::names::world_name(&w), cell[0], cell[1], cell[2]));
            }
            let axis = if t_max[0] < t_max[1] && t_max[0] < t_max[2] { 0 } else if t_max[1] < t_max[2] { 1 } else { 2 };
            dist = t_max[axis];
            if dist > max {
                break;
            }
            face = face_name(axis, step[axis] > 0);
            cell[axis] += step[axis];
            t_max[axis] += t_delta[axis];
        }
        Some("n".to_string())
    });
    t.named("world.ray_entities", |f, a| {
        let w = f.world(a.first()?)?;
        let n = |i: usize| a.get(i).and_then(|s| s.parse::<f64>().ok());
        let (o, d, max, size) = ([n(1)?, n(2)?, n(3)?], [n(4)?, n(5)?, n(6)?], n(7)?, n(8).unwrap_or(0.0));
        let mut hits: Vec<(f64, String)> = Vec::new();
        let mut consider = |id: Uuid, pos: Vector3<f64>, width: f64, height: f64| {
            let half = width / 2.0 + size;
            let lo = [pos.x - half, pos.y - size, pos.z - half];
            let hi = [pos.x + half, pos.y + height + size, pos.z + half];
            let (mut near, mut far) = (0.0f64, max);
            for i in 0..3 {
                if !slab(o[i], d[i], lo[i], hi[i], &mut near, &mut far) {
                    return;
                }
            }
            let point = [o[0] + d[0] * near, o[1] + d[1] * near, o[2] + d[2] * near];
            hits.push((near, format!("R{};{};{};;;{}", point[0], point[1], point[2], id)));
        };
        for e in w.entities.load().iter() {
            let en = e.get_entity();
            consider(en.entity_uuid, en.pos.load(), f64::from(en.width()), f64::from(en.height()));
        }
        for p in w.players.load().iter() {
            let en = p.get_entity();
            consider(p.gameprofile.id, p.position(), f64::from(en.width()), f64::from(en.height()));
        }
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        let list: Vec<String> = hits.into_iter().map(|h| h.1).collect();
        ret_list(&list)
    });
    t.named("chunk.load", |f, a| {
        let w = f.world(a.first()?)?;
        let pos = pumpkin_util::math::vector2::Vector2::<i32>::new(a.get(1)?.parse().ok()?, a.get(2)?.parse().ok()?);
        let generate = a.get(3).is_none_or(|g| g != "false");
        Some(crate::chunks::load_blocking(f, &w, pos, generate).to_string())
    });
    t.named("chunk.load_async", |f, a| {
        let w = f.world(a.first()?)?;
        let pos = pumpkin_util::math::vector2::Vector2::<i32>::new(a.get(1)?.parse().ok()?, a.get(2)?.parse().ok()?);
        let generate = a.get(3)? != "false";
        let id = a.get(4)?.clone();
        let rt = crate::runtime::current()?;
        let level = w.level.clone();
        f.server.runtime.spawn(async move {
            let ok = crate::chunks::load(level, pos, generate).await;
            let args = vec![id, ok.to_string()];
            let _ = rt.submit(move |h| {
                h.dispatch_named("RzmcChunkLoaded", &args);
            });
        });
        Some("true".to_string())
    });
    t.named("chunk.loaded", |f, a| {
        let w = f.world(a.first()?)?;
        let (x, z): (i32, i32) = (a.get(1)?.parse().ok()?, a.get(2)?.parse().ok()?);
        Some(w.level.loaded_chunks.contains_key(&pumpkin_util::math::vector2::Vector2::new(x, z)).to_string())
    });
}
