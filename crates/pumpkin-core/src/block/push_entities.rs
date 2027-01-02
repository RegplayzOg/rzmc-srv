use std::collections::HashSet;
use std::sync::Arc;

use pumpkin_data::BlockStateId;
use pumpkin_util::math::{
    boundingbox::BoundingBox,
    position::BlockPos,
    vector3::{Axis, Vector3},
};

use crate::world::World;

pub fn push_entities_up(
    world: &Arc<World>,
    old_state_id: BlockStateId,
    new_state_id: BlockStateId,
    pos: &BlockPos,
) -> BlockStateId {
    let old_state = pumpkin_data::BlockState::from_id(old_state_id);
    let new_state = pumpkin_data::BlockState::from_id(new_state_id);
    let block_offset = pos.0.to_f64();
    let old_shapes: Vec<BoundingBox> = old_state
        .get_block_collision_shapes_at(pos)
        .map(|shape| shape.shift(block_offset))
        .collect();
    let mut added: Vec<BoundingBox> = new_state
        .get_block_collision_shapes_at(pos)
        .map(|shape| shape.shift(block_offset))
        .collect();
    for old in &old_shapes {
        added = added
            .into_iter()
            .flat_map(|piece| piece.subtract(old))
            .collect();
    }
    if added.is_empty() {
        return new_state_id;
    }
    let mut moved = HashSet::new();
    for region in &added {
        for entity in world.get_entities_at_box(region) {
            let base = entity.get_entity();
            if !moved.insert(base.entity_id) {
                continue;
            }
            let lifted = base.bounding_box.load().shift(Vector3::new(0.0, 1.0, 0.0));
            let (offset, _) = lifted.collide_along(Axis::Y, &added, -1.0);
            let position = base.pos.load();
            entity.teleport(
                Vector3::new(position.x, position.y + 1.0 + offset, position.z),
                None,
                None,
                world.clone(),
            );
        }
    }
    new_state_id
}
