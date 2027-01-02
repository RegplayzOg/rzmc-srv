use piston::PistonBlock;
use pumpkin_data::Block;
use pumpkin_data::BlockDirection;
use pumpkin_data::BlockState;
use pumpkin_data::block_state::PistonBehavior;
use pumpkin_util::math::position::BlockPos;

use crate::world::World;
use crate::world::redstone::moving_block_chunks;

#[expect(clippy::module_inception)]
pub mod piston;
pub mod piston_extension;
pub mod piston_head;

const MAX_MOVABLE_BLOCKS: usize = 12;

pub struct PistonHandler<'a> {
    world: &'a World,
    pos_from: BlockPos,
    retracted: bool,
    pos_to: BlockPos,
    motion_direction: BlockDirection,
    pub moved_blocks: Vec<BlockPos>,
    pub broken_blocks: Vec<BlockPos>,
    piston_direction: BlockDirection,
    override_block: Option<(BlockPos, &'static Block, &'static BlockState)>,
}

impl<'a> PistonHandler<'a> {
    pub fn new(world: &'a World, pos: BlockPos, dir: BlockDirection, retracted: bool) -> Self {
        Self::new_with_override(world, pos, dir, retracted, None)
    }

    pub fn new_with_override(
        world: &'a World,
        pos: BlockPos,
        dir: BlockDirection,
        retracted: bool,
        override_block: Option<(BlockPos, &'static Block, &'static BlockState)>,
    ) -> Self {
        let motion_direction;
        let pos_to = if retracted {
            motion_direction = dir;
            pos.offset(dir.to_offset())
        } else {
            motion_direction = dir.opposite();
            pos.offset_dir(dir.to_offset(), 2)
        };
        PistonHandler {
            world,
            pos_from: pos,
            piston_direction: dir,
            retracted,
            motion_direction,
            pos_to,
            moved_blocks: Vec::new(),
            broken_blocks: Vec::new(),
            override_block,
        }
    }

    fn get_block_and_state(&self, pos: &BlockPos) -> (&'static Block, &'static BlockState) {
        if let Some((override_pos, block, state)) = self.override_block
            && *pos == override_pos
        {
            return (block, state);
        }
        self.world.get_block_and_state(pos)
    }

    fn get_block(&self, pos: &BlockPos) -> &'static Block {
        if let Some((override_pos, block, _)) = self.override_block
            && *pos == override_pos
        {
            return block;
        }
        self.world.get_block(pos)
    }

    pub fn calculate_push(&mut self) -> bool {
        self.moved_blocks.clear();
        self.broken_blocks.clear();
        let (block, block_state) = self.get_block_and_state(&self.pos_to);

        if !self.is_pushable(
            &self.pos_to,
            block,
            block_state,
            false,
            self.piston_direction,
        ) {
            if self.retracted && block.piston_behavior == PistonBehavior::Destroy {
                self.broken_blocks.push(self.pos_to);
                return true;
            }
            return false;
        }
        if !self.try_move(self.pos_to, self.motion_direction) {
            return false;
        }
        // Vanilla re-reads the size, so blocks added while branching branch too.
        let mut i = 0;
        while i < self.moved_blocks.len() {
            let block_pos = self.moved_blocks[i];
            let block = self.get_block(&block_pos);
            if self.is_sticky(block) && !self.try_move_adjacent_block(block, &block_pos) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Vanilla `PistonBaseBlock.isPushable` with the push direction.
    fn is_pushable(
        &self,
        pos: &BlockPos,
        block: &Block,
        state: &BlockState,
        allow_destroyable: bool,
        connection_direction: BlockDirection,
    ) -> bool {
        moving_block_chunks::is_pushable_at(self.world, pos, state, self.motion_direction)
            && PistonBlock::is_movable(
                block,
                state,
                self.motion_direction,
                allow_destroyable,
                connection_direction,
            )
    }

    fn is_sticky(&self, block: &Block) -> bool {
        self.world.block_registry.is_sticky(block)
    }

    fn can_stick_to_each_other(&self, block: &Block, other: &Block) -> bool {
        self.world
            .block_registry
            .can_stick_to_each_other(block, other)
    }

    fn is_piston_head_or_base(&self, pos: BlockPos) -> bool {
        pos == self.pos_from
            || (!self.retracted && pos == self.pos_from.offset(self.piston_direction.to_offset()))
    }

    fn try_move(&mut self, pos: BlockPos, dir: BlockDirection) -> bool {
        let (mut block, block_state) = self.get_block_and_state(&pos);
        if block_state.is_air() {
            return true;
        }
        if !self.is_pushable(&pos, block, block_state, false, dir) {
            return true;
        }
        if self.is_piston_head_or_base(pos) {
            return true;
        }
        if self.moved_blocks.contains(&pos) {
            return true;
        }
        let mut i = 1;
        if i + self.moved_blocks.len() > MAX_MOVABLE_BLOCKS {
            return false;
        }
        while self.is_sticky(block) {
            let block_pos = pos.offset_dir(self.motion_direction.opposite().to_offset(), i as i32);
            let block2 = block;
            let (next_block, next_state) = self.get_block_and_state(&block_pos);
            if next_state.is_air()
                || !self.can_stick_to_each_other(block2, next_block)
                || !self.is_pushable(
                    &block_pos,
                    next_block,
                    next_state,
                    false,
                    self.motion_direction.opposite(),
                )
                || self.is_piston_head_or_base(block_pos)
            {
                break;
            }
            block = next_block;
            i += 1;
            if i + self.moved_blocks.len() > MAX_MOVABLE_BLOCKS {
                return false;
            }
        }
        let mut j = 0;
        for k in (0..i).rev() {
            self.moved_blocks
                .push(pos.offset_dir(self.motion_direction.opposite().to_offset(), k as i32));
            j += 1;
        }
        let mut k = 1;
        loop {
            let block_pos2 = pos.offset_dir(self.motion_direction.to_offset(), k);
            if let Some(l) = self.moved_blocks.iter().position(|&p| p == block_pos2) {
                self.set_moved_blocks(j, l);
                for m in 0..=(l + j) {
                    let block_pos3 = self.moved_blocks[m];
                    let block = self.get_block(&block_pos3);
                    if self.is_sticky(block) && !self.try_move_adjacent_block(block, &block_pos3) {
                        return false;
                    }
                }
                return true;
            }
            let (block, block_state) = self.get_block_and_state(&block_pos2);
            if block_state.is_air()
                || (!self.retracted
                    && block_pos2 == self.pos_from.offset(self.piston_direction.to_offset()))
            {
                // An unloaded cell reads as air, a block moved into it would be lost.
                return self.world.is_loaded(&block_pos2);
            }
            if !self.is_pushable(&block_pos2, block, block_state, true, self.motion_direction)
                || self.is_piston_head_or_base(block_pos2)
            {
                return false;
            }
            if block.piston_behavior == PistonBehavior::Destroy {
                self.broken_blocks.push(block_pos2);
                return true;
            }
            if self.moved_blocks.len() >= MAX_MOVABLE_BLOCKS {
                return false;
            }
            self.moved_blocks.push(block_pos2);
            j += 1;
            k += 1;
        }
    }

    fn set_moved_blocks(&mut self, from: usize, to: usize) {
        let mut list = Vec::new();
        let mut list2 = Vec::new();
        let mut list3 = Vec::new();
        list.extend_from_slice(&self.moved_blocks[0..to]);
        list2.extend_from_slice(&self.moved_blocks[self.moved_blocks.len() - from..]);
        list3.extend_from_slice(&self.moved_blocks[to..self.moved_blocks.len() - from]);
        self.moved_blocks.clear();
        self.moved_blocks.extend(list);
        self.moved_blocks.extend(list2);
        self.moved_blocks.extend(list3);
    }

    fn try_move_adjacent_block(&mut self, block: &Block, pos: &BlockPos) -> bool {
        for direction in BlockDirection::all() {
            if direction.to_axis() == self.motion_direction.to_axis() {
                continue;
            }
            let block_pos = pos.offset(direction.to_offset());
            let block_state2 = self.get_block(&block_pos);
            if self.can_stick_to_each_other(block_state2, block)
                && !self.try_move(block_pos, direction)
            {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pumpkin_data::block_properties::{
        MovingPistonLikeProperties, ObserverLikeProperties, StickyPistonLikeProperties,
    };
    use pumpkin_data::{Block, FacingExt};
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_util::math::vector2::Vector2;
    use pumpkin_world::chunk::ChunkData;
    use pumpkin_world::world::BlockFlags;

    use crate::block::entities::BlockEntity;
    use crate::block::entities::piston::PistonBlockEntity;
    use crate::block::roll_loot;
    use crate::entity::ai::test_support;
    use crate::world::World;
    use crate::world::loot::LootContextParameters;

    fn world(folder: &tempfile::TempDir) -> Arc<World> {
        let world = test_support::world(folder);
        world
            .level
            .loaded_chunks
            .insert(Vector2::new(0, 0), ChunkData::empty_sync(0, 0));
        world
    }

    fn moving(world: &Arc<World>, pos: BlockPos, pushed: &Block) -> Arc<PistonBlockEntity> {
        let props = MovingPistonLikeProperties::default(&Block::MOVING_PISTON);
        world.set_block_state(
            &pos,
            props.to_state_id(&Block::MOVING_PISTON),
            BlockFlags::FORCE_STATE | BlockFlags::MOVED,
        );
        let entity = Arc::new(PistonBlockEntity::new(
            pos,
            pushed.default_state,
            props.facing.to_block_direction(),
            true,
            false,
        ));
        world.add_block_entity(entity.clone());
        entity
    }

    fn finish(world: &Arc<World>, entity: &PistonBlockEntity) {
        for _ in 0..3 {
            entity.tick(world);
        }
    }

    #[tokio::test]
    async fn a_moved_block_without_support_does_not_stay() {
        let folder = tempfile::tempdir().unwrap();
        let world = world(&folder);
        let pos = BlockPos::new(4, 64, 4);
        let entity = moving(&world, pos, &Block::WHITE_CARPET);
        finish(&world, &entity);
        assert_eq!(world.get_block(&pos), &Block::AIR);
    }

    #[tokio::test]
    async fn a_moved_block_is_placed_when_the_move_ends() {
        let folder = tempfile::tempdir().unwrap();
        let world = world(&folder);
        let pos = BlockPos::new(4, 64, 4);
        let entity = moving(&world, pos, &Block::COBBLESTONE);
        finish(&world, &entity);
        assert_eq!(world.get_block(&pos), &Block::COBBLESTONE);
    }

    #[tokio::test]
    async fn observers_see_a_moved_block_arrive() {
        let folder = tempfile::tempdir().unwrap();
        let world = world(&folder);
        let pos = BlockPos::new(4, 64, 4);
        let observer_pos = BlockPos::new(3, 64, 4);
        let mut observer = ObserverLikeProperties::default(&Block::OBSERVER);
        observer.facing = pumpkin_data::block_properties::Facing::East;
        world.set_block_state(
            &observer_pos,
            observer.to_state_id(&Block::OBSERVER),
            BlockFlags::UPDATE_KNOWN_SHAPE,
        );
        world.set_block_state(
            &pos,
            Block::COBBLESTONE.default_state.id,
            BlockFlags::NOTIFY_ALL | BlockFlags::MOVED,
        );
        assert!(world.is_block_tick_scheduled(&observer_pos, &Block::OBSERVER));
    }

    #[tokio::test]
    async fn a_broken_moving_block_drops_the_block_it_carries() {
        let folder = tempfile::tempdir().unwrap();
        let world = world(&folder);
        let pos = BlockPos::new(4, 64, 4);
        moving(&world, pos, &Block::COBBLESTONE);
        let params = LootContextParameters {
            position: Some(pos.to_centered_f64()),
            block_state: Some(world.get_block_state(&pos)),
            ..Default::default()
        };
        let items = roll_loot(&world, &Block::MOVING_PISTON, &params);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get_item(), &pumpkin_data::item::Item::COBBLESTONE);
    }

    #[test]
    fn extended_pistons_are_not_movable() {
        let mut props = StickyPistonLikeProperties::default(&Block::PISTON);
        props.extended = true;
        let state = pumpkin_data::BlockState::from_id(props.to_state_id(&Block::PISTON));
        let north = pumpkin_data::BlockDirection::North;
        assert!(!super::piston::PistonBlock::is_movable(
            &Block::PISTON,
            state,
            north,
            true,
            north,
        ));
    }
}
