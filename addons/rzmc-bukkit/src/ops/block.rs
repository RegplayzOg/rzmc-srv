use pumpkin_data::BlockState;
use pumpkin_world::world::BlockFlags;

use super::Table;
use super::common::*;
use crate::codec::*;

fn state_at(f: &crate::facade::PumpkinFacade, c: &super::Call) -> Option<(std::sync::Arc<pumpkin_core::world::World>, pumpkin_util::math::position::BlockPos, &'static BlockState, &'static pumpkin_data::Block)> {
    let (w, p) = block_owner(f, c)?;
    let (block, state) = w.get_block_and_state(&p);
    Some((w, p, state, block))
}

pub fn register(t: &mut Table) {
    t.call("block", "getLightLevel", |f, c| {
        let (w, p) = block_owner(f, c)?;
        let block = i64::from(w.get_block_light_level(&p).unwrap_or(0));
        ret_int(block.max(i64::from(w.get_sky_light_level(&p))))
    });
    t.call("block", "getLightFromBlocks", |f, c| {
        let (w, p) = block_owner(f, c)?;
        ret_int(i64::from(w.get_block_light_level(&p).unwrap_or(0)))
    });
    t.call("block", "getLightFromSky", |f, c| {
        let (w, p) = block_owner(f, c)?;
        ret_int(i64::from(w.get_sky_light_level(&p)))
    });
    t.call("block", "isEmpty", |f, c| ret_bool(state_at(f, c)?.2.is_air()));
    t.call("block", "isLiquid", |f, c| {
        let (_, _, state, block) = state_at(f, c)?;
        ret_bool(!state.is_air() && matches!(block.name, "water" | "lava" | "bubble_column"))
    });
    t.call("block", "isSolid", |f, c| {
        let (_, _, state, _) = state_at(f, c)?;
        ret_bool(!state.is_air() && !state.collision_shapes.is_empty())
    });
    t.call("block", "isCollidable", |f, c| {
        let (_, _, state, _) = state_at(f, c)?;
        ret_bool(!state.collision_shapes.is_empty())
    });
    t.call("block", "isPassable", |f, c| {
        let (_, _, state, _) = state_at(f, c)?;
        ret_bool(state.collision_shapes.is_empty())
    });
    t.call("block", "isReplaceable", |f, c| {
        let (_, _, state, block) = state_at(f, c)?;
        ret_bool(state.is_air() || matches!(block.name, "water" | "lava" | "short_grass" | "tall_grass" | "fern" | "snow" | "vine" | "dead_bush"))
    });
    t.call("block", "getBiome", |f, c| {
        let (w, p) = block_owner(f, c)?;
        ret_key(w.get_biome(&p).registry_id)
    });
    t.call("block", "breakNaturally", |f, c| {
        let (w, p) = block_owner(f, c)?;
        ret_bool(w.break_block_naturally(&p, None, true, BlockFlags::NOTIFY_ALL))
    });
    t.call("block", "getTranslationKey", |f, c| {
        let (_, _, _, block) = state_at(f, c)?;
        ret_str(&format!("block.minecraft.{}", block.name))
    });
}
