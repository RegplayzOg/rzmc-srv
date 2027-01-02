use std::sync::Arc;

use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::item::ItemEntity;
use pumpkin_core::entity::r#type::from_type;
use pumpkin_core::entity::Entity;
use pumpkin_core::world::World;
use pumpkin_core::world::explosion::ExplosionInteraction;
use pumpkin_data::entity::EntityType;
use pumpkin_data::particle::Particle;
use pumpkin_data::sound::SoundCategory;
use pumpkin_util::math::vector3::Vector3;
use uuid::Uuid;

use super::common::*;
use super::{Call, Table};
use crate::codec::*;
use crate::facade::PumpkinFacade;

fn spawn_at(world: &Arc<World>, key: &str, pos: Vector3<f64>, yaw: f32, pitch: f32) -> Option<Uuid> {
    let ty = EntityType::from_name(key)?;
    let id = Uuid::new_v4();
    let e = from_type(ty, pos, world, id);
    e.get_entity().set_rotation(yaw, pitch);
    let ok = world.spawn_entity(e);
    if ok {
        crate::events_extra::mark_plugin_spawned(id);
    }
    ok.then_some(id)
}

fn loc_or_xyz(c: &Call, at: usize) -> Option<(Vector3<f64>, usize)> {
    match location(c.arg(at)) {
        Some(l) => Some((pos_of(&l), at + 1)),
        None => Some((Vector3::new(double(c.arg(at))?, double(c.arg(at + 1))?, double(c.arg(at + 2))?), at + 3)),
    }
}

fn world_arg(f: &PumpkinFacade, c: &Call) -> Option<Arc<World>> {
    f.world(c.owner(0))
}

pub fn register(t: &mut Table) {
    t.call("world", "getSeed", |f, c| ret_long(f.world(c.owner(0))?.level.seed.0 as i64));
    t.call("world", "getPVP", |_, _| ret_bool(true));
    t.call("world", "getAllowAnimals", |_, _| ret_bool(true));
    t.call("world", "getAllowMonsters", |_, _| ret_bool(true));
    t.call("world", "getDifficulty", |f, c| {
        f.world(c.owner(0))?;
        ret_enum("Difficulty", &format!("{:?}", f.server.get_difficulty()).to_ascii_uppercase())
    });
    t.call("world", "getViewDistance", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.view_distance.get())));
    t.call("world", "getSendViewDistance", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.view_distance.get())));
    t.call("world", "getSimulationDistance", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.simulation_distance.get())));
    t.call("world", "isHardcore", |f, _| ret_bool(f.server.basic_config.hardcore));
    t.call("world", "isAutoSave", |_, _| ret_bool(true));
    t.call("world", "getName", |f, c| {
        let w = f.world(c.owner(0))?;
        ret_str(&crate::names::world_name(&w))
    });
    t.named("world.entities", |f, args| {
        let world = f.world(args.first()?)?;
        let ids: Vec<String> = world.entities.load().iter().map(|e| e.get_entity().entity_uuid.to_string()).collect();
        Some(ids.join(","))
    });
    t.named("world.spawn", |f, a| {
        let world = f.world(a.first()?)?;
        let pos = Vector3::new(a.get(2)?.parse().ok()?, a.get(3)?.parse().ok()?, a.get(4)?.parse().ok()?);
        let id = spawn_at(&world, a.get(1)?, pos, a.get(5)?.parse().ok()?, a.get(6)?.parse().ok()?);
        Some(id.map(|u| u.to_string()).unwrap_or_default())
    });
    t.call("world", "strikeLightning", |f, c| {
        let w = world_arg(f, c)?;
        let (pos, _) = loc_or_xyz(c, 0)?;
        let id = spawn_at(&w, "lightning_bolt", pos, 0.0, 0.0)?;
        ret_entity(id)
    });
    t.call("world", "strikeLightningEffect", |f, c| {
        let w = world_arg(f, c)?;
        let (pos, _) = loc_or_xyz(c, 0)?;
        w.strike_lightning(pos, true);
        ret_null()
    });
    t.call("world", "createExplosion", |f, c| {
        let w = world_arg(f, c)?;
        let (pos, next) = loc_or_xyz(c, 0)?;
        let power = float(c.arg(next))?;
        let breaks = boolean(c.arg(next + 2)).unwrap_or(true);
        w.explode(pos, power, if breaks { ExplosionInteraction::Tnt } else { ExplosionInteraction::None });
        ret_bool(true)
    });
    for name in ["dropItem", "dropItemNaturally"] {
        t.call("world", name, |f, c| {
            let w = world_arg(f, c)?;
            let loc = location(c.arg(0))?;
            let stack = crate::items::json_to_stack(item(c.arg(1))?)?;
            let id = Uuid::new_v4();
            let entity = Entity::from_uuid(id, w.clone(), pos_of(&loc), &EntityType::ITEM);
            let drop: Arc<dyn EntityBase> = Arc::new(ItemEntity::new(entity, stack));
            let ok = w.spawn_entity(drop);
            if ok {
                crate::events_extra::mark_plugin_spawned(id);
            }
            ok.then_some(id).and_then(ret_entity)
        });
    }
    t.call("world", "setStorm", |f, c| {
        let w = world_arg(f, c)?;
        let on = boolean(c.arg(0))?;
        let _ = w.update_weather(|wt| {
            let thunder = wt.thundering && on;
            ((), wt.set_weather_parameters(0, if on { 6000 } else { 0 }, on, thunder))
        });
        ret_unit()
    });
    t.call("world", "setThundering", |f, c| {
        let w = world_arg(f, c)?;
        let on = boolean(c.arg(0))?;
        let _ = w.update_weather(|wt| {
            let rain = wt.raining || on;
            ((), wt.set_weather_parameters(0, if rain { 6000 } else { 0 }, rain, on))
        });
        ret_unit()
    });
    t.call("world", "getPlayers", |f, c| {
        let w = world_arg(f, c)?;
        let ids: Vec<String> = w.players.load().iter().map(|p| format!("E{}", p.gameprofile.id)).collect();
        ret_list(&ids)
    });
    t.call("world", "getPlayerCount", |f, c| ret_int(world_arg(f, c)?.players.load().len() as i64));
    t.call("world", "getEntities", |f, c| {
        let w = world_arg(f, c)?;
        let mut ids: Vec<String> = w.entities.load().iter().map(|e| format!("E{}", e.get_entity().entity_uuid)).collect();
        ids.extend(w.players.load().iter().map(|p| format!("E{}", p.gameprofile.id)));
        ret_list(&ids)
    });
    t.call("world", "getLivingEntities", |f, c| {
        let w = world_arg(f, c)?;
        let mut ids: Vec<String> = w.entities.load().iter().filter(|e| e.get_living_entity().is_some()).map(|e| format!("E{}", e.get_entity().entity_uuid)).collect();
        ids.extend(w.players.load().iter().map(|p| format!("E{}", p.gameprofile.id)));
        ret_list(&ids)
    });
    t.call("world", "getEntityCount", |f, c| ret_int(world_arg(f, c)?.entities.load().len() as i64));
    t.call("world", "getEntity", |f, c| {
        let w = world_arg(f, c)?;
        let id = uuid(c.arg(0))?;
        match w.get_entity_by_uuid(id).map(|e| e.get_entity().entity_uuid).or_else(|| w.get_player_by_uuid(id).map(|p| p.gameprofile.id)) {
            Some(u) => ret_entity(u),
            None => ret_null(),
        }
    });
    t.call("world", "playSound", |f, c| {
        let w = world_arg(f, c)?;
        let (pos, next) = loc_or_xyz(c, 0)?;
        let name = key(c.arg(next)).or_else(|| enum_name(c.arg(next)))?.to_ascii_lowercase().replace('_', ".");
        let cat = enum_name(c.arg(next + 1)).and_then(|n| SoundCategory::from_name(&n.to_ascii_lowercase())).unwrap_or(SoundCategory::Master);
        let vol = float(c.arg(next + 2)).unwrap_or(1.0);
        let pitch = float(c.arg(next + 3)).unwrap_or(1.0);
        for p in w.players.load().iter() {
            p.play_custom_sound(&name, cat, &pos, vol, pitch);
        }
        ret_unit()
    });
    t.call("world", "spawnParticle", |f, c| {
        let w = world_arg(f, c)?;
        let name = strip_ns(enum_name(c.arg(0)).or_else(|| key(c.arg(0)))?).to_ascii_lowercase();
        let particle = Particle::from_name(&name)?;
        let (pos, next) = loc_or_xyz(c, 1)?;
        let count = int(c.arg(next)).unwrap_or(1).max(0) as u32;
        let off = Vector3::new(float(c.arg(next + 1)).unwrap_or(0.0), float(c.arg(next + 2)).unwrap_or(0.0), float(c.arg(next + 3)).unwrap_or(0.0));
        let extra = float(c.arg(next + 4)).unwrap_or(0.0);
        for p in w.players.load().iter() {
            p.spawn_particles(particle, pos, count, off, extra);
        }
        ret_unit()
    });
    t.call("world", "isChunkLoaded", |f, c| {
        let w = world_arg(f, c)?;
        let (x, z) = (int(c.arg(0))?, int(c.arg(1))?);
        ret_bool(w.level.loaded_chunks.contains_key(&pumpkin_util::math::vector2::Vector2::new(x, z)))
    });
    t.call("world", "getMinHeight", |f, c| ret_int(i64::from(world_arg(f, c)?.dimension.min_y)));
    t.call("world", "getMaxHeight", |f, c| {
        let w = world_arg(f, c)?;
        ret_int(i64::from(w.dimension.min_y + w.dimension.height))
    });
    t.call("world", "getSeaLevel", |f, c| ret_int(i64::from(world_arg(f, c)?.sea_level)));
}
