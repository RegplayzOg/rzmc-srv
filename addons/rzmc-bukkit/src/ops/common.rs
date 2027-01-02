use std::sync::Arc;

use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::player::Player;
use pumpkin_core::world::World;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use uuid::Uuid;

use super::Call;
use crate::codec;
use crate::facade::PumpkinFacade;

pub fn owner_uuid(c: &Call) -> Option<Uuid> {
    Uuid::parse_str(c.owner(0)).ok()
}

pub fn player(f: &PumpkinFacade, c: &Call) -> Option<Arc<Player>> {
    f.player(owner_uuid(c)?)
}

pub fn find_entity(f: &PumpkinFacade, id: Uuid) -> Option<Arc<dyn EntityBase>> {
    if let Some(p) = f.player(id) {
        return Some(p as Arc<dyn EntityBase>);
    }
    for w in f.server.worlds.load().iter() {
        if let Some(e) = w.get_entity_by_uuid(id) {
            return Some(e);
        }
    }
    crate::events_extra::PENDING.lock().ok()?.get(&id).cloned()
}

pub fn entity(f: &PumpkinFacade, c: &Call) -> Option<Arc<dyn EntityBase>> {
    find_entity(f, owner_uuid(c)?)
}

pub fn living(f: &PumpkinFacade, c: &Call) -> Option<Arc<dyn EntityBase>> {
    let e = entity(f, c)?;
    e.get_living_entity()?;
    Some(e)
}

pub fn entity_world(f: &PumpkinFacade, id: Uuid) -> Option<Arc<World>> {
    if let Some(p) = f.player(id) {
        return Some(p.world());
    }
    f.server.worlds.load().iter().find(|w| w.get_entity_by_uuid(id).is_some()).cloned()
}

pub fn world_of(f: &PumpkinFacade, e: &Arc<dyn EntityBase>) -> Option<Arc<World>> {
    entity_world(f, e.get_entity().entity_uuid)
}

pub fn block_owner(f: &PumpkinFacade, c: &Call) -> Option<(Arc<World>, BlockPos)> {
    let world = f.world(c.owner(0))?;
    Some((world, BlockPos(Vector3::new(c.owner(1).parse().ok()?, c.owner(2).parse().ok()?, c.owner(3).parse().ok()?))))
}

pub fn pos_of(loc: &codec::Loc) -> Vector3<f64> {
    Vector3::new(loc.x, loc.y, loc.z)
}

pub fn text_arg(s: &str) -> Option<TextComponent> {
    match codec::tag(s) {
        'n' => Some(TextComponent::text("")),
        's' => Some(TextComponent::from_legacy_string(codec::body(s))),
        'C' => Some(crate::facade::component(codec::body(s))),
        _ => None,
    }
}

pub fn ret_component(c: &TextComponent) -> Option<String> {
    codec::ret_comp(&crate::facade::component_json(c))
}

pub fn ret_opt_component(c: Option<&TextComponent>) -> Option<String> {
    match c {
        Some(c) => ret_component(c),
        None => codec::ret_null(),
    }
}

pub fn mode_name(i: i32) -> &'static str {
    match i {
        1 => "CREATIVE",
        2 => "ADVENTURE",
        3 => "SPECTATOR",
        _ => "SURVIVAL",
    }
}

pub fn mode_index(name: &str) -> Option<i32> {
    Some(match name {
        "SURVIVAL" => 0,
        "CREATIVE" => 1,
        "ADVENTURE" => 2,
        "SPECTATOR" => 3,
        _ => return None,
    })
}

pub fn strip_ns(key: &str) -> &str {
    key.strip_prefix("minecraft:").unwrap_or(key)
}
