use pumpkin_macros::pumpkin_block;

use crate::block::blocks::bubble_column::schedule_column_above;
use crate::block::{BlockBehaviour, PathComputationType, PlacedArgs};

#[pumpkin_block("minecraft:soul_sand")]
pub struct SoulSandBlock;

impl BlockBehaviour for SoulSandBlock {
    fn is_pathfindable(
        &self,
        _state: &pumpkin_data::BlockState,
        _computation_type: PathComputationType,
    ) -> bool {
        false
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        schedule_column_above(args.world, *args.position);
    }
}
