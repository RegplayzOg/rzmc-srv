use std::sync::atomic::Ordering;

use pumpkin_core::entity::EntityBase;
use pumpkin_util::text::TextComponent;
use pumpkin_util::math::vector3::Vector3;

use super::Table;
use super::common::*;
use crate::codec::*;

pub fn register(t: &mut Table) {
    t.call("entity", "getVelocity", |f, c| {
        let v = entity(f, c)?.get_entity().velocity.load();
        ret_vec([v.x, v.y, v.z])
    });
    t.call("entity", "setVelocity", |f, c| {
        let e = entity(f, c)?;
        let v = vector(c.arg(0))?;
        if !v.iter().all(|n| n.is_finite()) {
            return ret_unit();
        }
        let vel = Vector3::new(v[0], v[1], v[2]);
        match f.player(e.get_entity().entity_uuid) {
            Some(p) => p.set_velocity(vel),
            None => e.get_entity().set_velocity(vel),
        }
        ret_unit()
    });
    t.call("entity", "getFireTicks", |f, c| ret_int(i64::from(entity(f, c)?.get_entity().fire_ticks.load(Ordering::Relaxed).max(0))));
    t.call("entity", "setFireTicks", |f, c| {
        let e = entity(f, c)?;
        let ticks = int(c.arg(0))?;
        e.get_entity().fire_ticks.store(ticks.max(-1), Ordering::Relaxed);
        e.get_entity().set_on_fire(ticks > 0);
        ret_unit()
    });
    t.call("entity", "getMaxFireTicks", |_, _| ret_int(20));
    t.call("entity", "isVisualFire", |f, c| ret_bool(entity(f, c)?.get_entity().has_visual_fire.load(Ordering::Relaxed)));
    t.call("entity", "setVisualFire", |f, c| {
        entity(f, c)?.get_entity().has_visual_fire.store(boolean(c.arg(0))?, Ordering::Relaxed);
        ret_unit()
    });
    t.call("entity", "getFreezeTicks", |f, c| ret_int(i64::from(entity(f, c)?.get_entity().get_frozen_ticks())));
    t.call("entity", "setFreezeTicks", |f, c| {
        entity(f, c)?.get_entity().set_frozen_ticks(int(c.arg(0))?.max(0));
        ret_unit()
    });
    t.call("entity", "isFrozen", |f, c| ret_bool(entity(f, c)?.get_entity().get_frozen_ticks() >= 140));
    t.call("entity", "getMaxFreezeTicks", |_, _| ret_int(140));
    t.call("entity", "isInvisible", |f, c| ret_bool(entity(f, c)?.get_entity().invisible.load(Ordering::Relaxed)));
    t.call("entity", "setInvisible", |f, c| {
        entity(f, c)?.get_entity().set_invisible(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isGlowing", |f, c| ret_bool(entity(f, c)?.get_entity().glowing.load(Ordering::Relaxed)));
    t.call("entity", "setGlowing", |f, c| {
        entity(f, c)?.get_entity().set_glowing(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isSilent", |f, c| ret_bool(entity(f, c)?.get_entity().is_silent()));
    t.call("entity", "setSilent", |f, c| {
        entity(f, c)?.get_entity().set_silent(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isSneaking", |f, c| ret_bool(entity(f, c)?.get_entity().is_sneaking()));
    t.call("entity", "setSneaking", |f, c| {
        entity(f, c)?.get_entity().set_sneaking(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "hasGravity", |f, c| ret_bool(!entity(f, c)?.get_entity().has_no_gravity()));
    t.call("entity", "setGravity", |f, c| {
        entity(f, c)?.get_entity().set_has_no_gravity(!boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isOnGround", |f, c| ret_bool(entity(f, c)?.get_entity().on_ground.load(Ordering::Relaxed)));
    t.call("entity", "isInWater", |f, c| ret_bool(entity(f, c)?.get_entity().is_in_water()));
    t.call("entity", "isUnderWater", |f, c| ret_bool(entity(f, c)?.get_entity().is_under_water()));
    t.call("entity", "isInLava", |f, c| ret_bool(entity(f, c)?.get_entity().touching_lava.load(Ordering::Relaxed)));
    t.call("entity", "isInRain", |f, c| ret_bool(entity(f, c)?.get_entity().is_in_water_or_rain()));
    t.call("entity", "isInPowderedSnow", |f, c| ret_bool(entity(f, c)?.get_entity().is_in_powder_snow.load(Ordering::Relaxed)));
    t.call("entity", "getHeight", |f, c| ret_double(f64::from(entity(f, c)?.get_entity().height())));
    t.call("entity", "getWidth", |f, c| ret_double(f64::from(entity(f, c)?.get_entity().width())));
    t.call("entity", "getEyeHeight", |f, c| ret_double(entity(f, c)?.get_entity().get_eye_height()));
    t.call("entity", "getFallDistance", |f, c| ret_float(entity(f, c)?.get_entity().fall_distance.load() as f32));
    t.call("entity", "setFallDistance", |f, c| {
        entity(f, c)?.get_entity().fall_distance.store(f64::from(float(c.arg(0))?));
        ret_unit()
    });
    t.call("entity", "getTicksLived", |f, c| ret_int(i64::from(entity(f, c)?.get_entity().age.load(Ordering::Relaxed))));
    t.call("entity", "setTicksLived", |f, c| {
        entity(f, c)?.get_entity().age.store(int(c.arg(0))?.max(1), Ordering::Relaxed);
        ret_unit()
    });
    t.call("entity", "isInvulnerable", |f, c| ret_bool(entity(f, c)?.get_entity().invulnerable.load(Ordering::Relaxed)));
    t.call("entity", "isMarkedInvulnerable", |f, c| ret_bool(entity(f, c)?.get_entity().invulnerable.load(Ordering::Relaxed)));
    t.call("entity", "setInvulnerable", |f, c| {
        entity(f, c)?.get_entity().set_invulnerable(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "getEntityId", |f, c| ret_int(i64::from(entity(f, c)?.get_entity().entity_id)));
    t.call("entity", "isValid", |f, c| ret_bool(entity(f, c).is_some_and(|e| !e.get_entity().is_removed())));
    t.call("entity", "isDead", |f, c| ret_bool(entity(f, c).is_none_or(|e| e.get_entity().is_removed())));
    t.call("entity", "isInWorld", |f, c| ret_bool(entity(f, c).is_some()));
    t.call("entity", "getWorld", |f, c| {
        let e = entity(f, c)?;
        ret_world(&crate::names::world_name(&*world_of(f, &e)?))
    });
    t.call("entity", "getLocation", |f, c| {
        let e = entity(f, c)?;
        let en = e.get_entity();
        let p = en.pos.load();
        ret_loc(&Loc { world: crate::names::world_name(&*world_of(f, &e)?), x: p.x, y: p.y, z: p.z, yaw: en.yaw.load(), pitch: en.pitch.load() })
    });
    t.call("entity", "getX", |f, c| ret_double(entity(f, c)?.get_entity().pos.load().x));
    t.call("entity", "getY", |f, c| ret_double(entity(f, c)?.get_entity().pos.load().y));
    t.call("entity", "getZ", |f, c| ret_double(entity(f, c)?.get_entity().pos.load().z));
    t.call("entity", "getYaw", |f, c| ret_float(entity(f, c)?.get_entity().yaw.load()));
    t.call("entity", "getPitch", |f, c| ret_float(entity(f, c)?.get_entity().pitch.load()));
    t.call("entity", "setRotation", |f, c| {
        let e = entity(f, c)?;
        e.get_entity().set_rotation(float(c.arg(0))?, float(c.arg(1))?);
        ret_unit()
    });
    t.call("entity", "teleport", |f, c| {
        let e = entity(f, c)?;
        let id = e.get_entity().entity_uuid;
        let loc = match location(c.arg(0)) {
            Some(l) => l,
            None => {
                let target = find_entity(f, uuid(c.arg(0))?)?;
                let en = target.get_entity();
                let p = en.pos.load();
                Loc { world: crate::names::world_name(&*world_of(f, &target)?), x: p.x, y: p.y, z: p.z, yaw: en.yaw.load(), pitch: en.pitch.load() }
            }
        };
        let world = f.world(&loc.world)?;
        let pos = pos_of(&loc);
        if let Some(p) = f.player(id) {
            crate::events::set_teleport_cause(id, crate::events::TELEPORT_PLUGIN);
            if std::sync::Arc::ptr_eq(&p.world(), &world) {
                p.teleport(pos, Some(loc.yaw), Some(loc.pitch), world);
            } else {
                f.run(p.teleport_world(world, pos, Some(loc.yaw), Some(loc.pitch)));
            }
        } else {
            e.get_entity().teleport(pos, Some(loc.yaw), Some(loc.pitch), &world);
        }
        ret_bool(true)
    });
    t.call("entity", "remove", |f, c| {
        let e = entity(f, c)?;
        if f.player(e.get_entity().entity_uuid).is_none() {
            e.get_entity().remove();
        }
        ret_unit()
    });
    t.call("entity", "getType", |f, c| {
        let e = entity(f, c)?;
        ret_enum("EntityType", &e.get_entity().entity_type.resource_name.to_ascii_uppercase())
    });
    t.call("entity", "getCustomName", |f, c| {
        let e = entity(f, c)?;
        let name = e.get_entity().custom_name.load();
        match &**name {
            Some(n) => ret_str(&n.clone().get_text()),
            None => ret_null(),
        }
    });
    t.call("entity", "customName", |f, c| {
        let e = entity(f, c)?;
        let name = e.get_entity().custom_name.load();
        ret_opt_component((**name).as_ref())
    });
    t.call("entity", "setCustomName", |f, c| {
        let e = entity(f, c)?;
        if is_null(c.arg(0)) {
            e.get_entity().clear_custom_name();
        } else {
            e.get_entity().set_custom_name(TextComponent::from_legacy_string(string(c.arg(0))?));
        }
        ret_unit()
    });
    t.call("entity", "isCustomNameVisible", |f, c| ret_bool(entity(f, c)?.get_entity().custom_name_visible.load(Ordering::Relaxed)));
    t.call("entity", "setCustomNameVisible", |f, c| {
        entity(f, c)?.get_entity().set_custom_name_visible(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "getScoreboardTags", |f, c| {
        let e = entity(f, c)?;
        let tags: Vec<String> = e.get_entity().scoreboard_tags.lock().ok()?.iter().map(|t| format!("s{t}")).collect();
        ret_list(&tags)
    });
    t.call("entity", "addScoreboardTag", |f, c| ret_bool(entity(f, c)?.get_entity().add_scoreboard_tag(string(c.arg(0))?)));
    t.call("entity", "removeScoreboardTag", |f, c| ret_bool(entity(f, c)?.get_entity().remove_scoreboard_tag(string(c.arg(0))?)));
    t.call("entity", "getPassengers", |f, c| {
        let e = entity(f, c)?;
        let ids: Vec<String> = e.get_entity().passengers.lock().ok()?.iter().map(|p| format!("E{}", p.get_entity().entity_uuid)).collect();
        ret_list(&ids)
    });
    t.call("entity", "isInsideVehicle", |f, c| ret_bool(entity(f, c)?.get_entity().has_vehicle()));
    t.call("entity", "getVehicle", |f, c| {
        let v = entity(f, c)?.get_entity().get_vehicle();
        match v {
            Some(v) => ret_entity(v.get_entity().entity_uuid),
            None => ret_null(),
        }
    });
    t.call("entity", "getTrackedBy", |f, c| {
        let e = entity(f, c)?;
        let world = world_of(f, &e)?;
        let ids: Vec<String> = world.players.load().iter().map(|p| format!("E{}", p.gameprofile.id)).collect();
        ret_list(&ids)
    });
    t.call("entity", "getNearbyEntities", |f, c| {
        let e = entity(f, c)?;
        let world = world_of(f, &e)?;
        let p = e.get_entity().pos.load();
        let (dx, dy, dz) = (double(c.arg(0))?, double(c.arg(1))?, double(c.arg(2))?);
        let self_id = e.get_entity().entity_uuid;
        let mut ids: Vec<String> = world
            .entities
            .load()
            .iter()
            .filter(|o| o.get_entity().entity_uuid != self_id)
            .filter(|o| {
                let q = o.get_entity().pos.load();
                (q.x - p.x).abs() <= dx && (q.y - p.y).abs() <= dy && (q.z - p.z).abs() <= dz
            })
            .map(|o| format!("E{}", o.get_entity().entity_uuid))
            .collect();
        for pl in world.players.load().iter() {
            let q = pl.position();
            if pl.gameprofile.id != self_id && (q.x - p.x).abs() <= dx && (q.y - p.y).abs() <= dy && (q.z - p.z).abs() <= dz {
                ids.push(format!("E{}", pl.gameprofile.id));
            }
        }
        ret_list(&ids)
    });
}
