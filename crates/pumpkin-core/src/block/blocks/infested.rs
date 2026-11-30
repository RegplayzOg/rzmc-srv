use pumpkin_data::{
    Block, BlockId, BlockState, BlockStateId, Enchantment, Rotation,
    block_properties::{Axis, PaleOakWoodLikeProperties},
    entity::EntityType,
};
use pumpkin_util::{
    GameMode,
    math::{position::BlockPos, vector3::Vector3},
};
use uuid::Uuid;

use crate::{
    block::{BlockBehaviour, BlockMetadata, BrokenArgs, OnPlaceArgs},
    entity::r#type::from_type,
    world::World,
};

pub struct InfestedBlock;

impl BlockMetadata for InfestedBlock {
    fn ids() -> Box<[BlockId]> {
        [
            BlockId::INFESTED_STONE,
            BlockId::INFESTED_COBBLESTONE,
            BlockId::INFESTED_STONE_BRICKS,
            BlockId::INFESTED_MOSSY_STONE_BRICKS,
            BlockId::INFESTED_CRACKED_STONE_BRICKS,
            BlockId::INFESTED_CHISELED_STONE_BRICKS,
            BlockId::INFESTED_DEEPSLATE,
        ]
        .into()
    }
}

impl InfestedBlock {
    #[must_use]
    pub fn is_infested(block: &Block) -> bool {
        Self::host_of(block).is_some()
    }

    #[must_use]
    pub fn host_of(block: &Block) -> Option<&'static Block> {
        Some(match block.id {
            id if id == Block::INFESTED_STONE.id => &Block::STONE,
            id if id == Block::INFESTED_COBBLESTONE.id => &Block::COBBLESTONE,
            id if id == Block::INFESTED_STONE_BRICKS.id => &Block::STONE_BRICKS,
            id if id == Block::INFESTED_MOSSY_STONE_BRICKS.id => &Block::MOSSY_STONE_BRICKS,
            id if id == Block::INFESTED_CRACKED_STONE_BRICKS.id => &Block::CRACKED_STONE_BRICKS,
            id if id == Block::INFESTED_CHISELED_STONE_BRICKS.id => &Block::CHISELED_STONE_BRICKS,
            id if id == Block::INFESTED_DEEPSLATE.id => &Block::DEEPSLATE,
            _ => return None,
        })
    }

    #[must_use]
    pub fn infested_of(block: &Block) -> Option<&'static Block> {
        Some(match block.id {
            id if id == Block::STONE.id => &Block::INFESTED_STONE,
            id if id == Block::COBBLESTONE.id => &Block::INFESTED_COBBLESTONE,
            id if id == Block::STONE_BRICKS.id => &Block::INFESTED_STONE_BRICKS,
            id if id == Block::MOSSY_STONE_BRICKS.id => &Block::INFESTED_MOSSY_STONE_BRICKS,
            id if id == Block::CRACKED_STONE_BRICKS.id => &Block::INFESTED_CRACKED_STONE_BRICKS,
            id if id == Block::CHISELED_STONE_BRICKS.id => &Block::INFESTED_CHISELED_STONE_BRICKS,
            id if id == Block::DEEPSLATE.id => &Block::INFESTED_DEEPSLATE,
            _ => return None,
        })
    }

    #[must_use]
    pub fn infested_state_for(host: &Block, host_state_id: BlockStateId) -> Option<BlockStateId> {
        let infested = Self::infested_of(host)?;
        if host == &Block::DEEPSLATE {
            let host_props = PaleOakWoodLikeProperties::from_state_id(host_state_id);
            let mut props = PaleOakWoodLikeProperties::default(infested);
            props.axis = host_props.axis;
            Some(props.to_state_id(infested))
        } else {
            Some(infested.default_state.id)
        }
    }

    #[must_use]
    pub fn host_state_for(infested: &Block, state_id: BlockStateId) -> Option<BlockStateId> {
        let host = Self::host_of(infested)?;
        if infested == &Block::INFESTED_DEEPSLATE {
            let infested_props = PaleOakWoodLikeProperties::from_state_id(state_id);
            let mut props = PaleOakWoodLikeProperties::default(host);
            props.axis = infested_props.axis;
            Some(props.to_state_id(host))
        } else {
            Some(host.default_state.id)
        }
    }

    pub fn spawn_silverfish(world: &std::sync::Arc<World>, position: &BlockPos) {
        let pos = Vector3::new(
            f64::from(position.0.x) + 0.5,
            f64::from(position.0.y),
            f64::from(position.0.z) + 0.5,
        );
        let silverfish = from_type(&EntityType::SILVERFISH, pos, world, Uuid::new_v4());
        world.spawn_entity(silverfish);
    }
}

impl BlockBehaviour for InfestedBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        if args.block == &Block::INFESTED_DEEPSLATE {
            let mut props = PaleOakWoodLikeProperties::default(args.block);
            props.axis = args.direction.to_axis();
            props.to_state_id(args.block)
        } else {
            args.block.default_state.id
        }
    }

    fn rotate(
        &self,
        block: &Block,
        state_id: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        if block == &Block::INFESTED_DEEPSLATE {
            let mut props = PaleOakWoodLikeProperties::from_state_id(state_id);
            if matches!(
                rotation,
                Rotation::Clockwise90 | Rotation::CounterClockwise90
            ) {
                props.axis = match props.axis {
                    Axis::X => Axis::Z,
                    Axis::Z => Axis::X,
                    Axis::Y => Axis::Y,
                };
            }
            BlockState::from_id(props.to_state_id(block))
        } else {
            BlockState::from_id(state_id)
        }
    }

    fn broken(&self, args: BrokenArgs<'_>) {
        // TODO: ugly fix, use onStacksDropped
        if args.player.gamemode.load() == GameMode::Creative
            || !args.world.level_info.load().game_rules.block_drops
            || args
                .player
                .inventory()
                .held_item()
                .get_enchantment_level(&Enchantment::SILK_TOUCH)
                > 0
        {
            return;
        }
        Self::spawn_silverfish(args.world, args.position);
    }
}
