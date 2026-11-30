use super::BlockEntity;
use crate::block::blocks::sculk::sculk_shrieker::SculkShriekerBlock;
use crate::entity::EntityBase;
use crate::world::World;
use crate::world::vibration::{
    BlockVibrationListener, VibrationInfo, VibrationReceiver, tick_vibration_listener,
};
use pumpkin_data::BlockId;
use pumpkin_data::block_properties::SculkShriekerLikeProperties;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::tag;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct SculkShriekerBlockEntity {
    pub position: BlockPos,
    pub warning_level: Mutex<i32>,
    pub shrieking_can_summon: AtomicBool,
    pub vibration_receiver: VibrationReceiver,
}

impl BlockEntity for SculkShriekerBlockEntity {
    fn resource_location(&self) -> &'static str {
        Self::ID
    }

    fn get_position(&self) -> BlockPos {
        self.position
    }

    fn from_nbt(nbt: &pumpkin_nbt::compound::NbtCompound, position: BlockPos) -> Self
    where
        Self: Sized,
    {
        let warning_level = nbt.get_int("warning_level").unwrap_or(0);
        Self {
            position,
            warning_level: Mutex::new(warning_level),
            shrieking_can_summon: AtomicBool::new(false),
            vibration_receiver: VibrationReceiver::new(),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Ok(warning_level) = self.warning_level.lock() {
            nbt.put_int("warning_level", *warning_level);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        nbt.put_int("warning_level", *self.warning_level.try_lock().ok()?);
        Some(nbt)
    }

    fn on_block_replaced(self: Arc<Self>, world: &Arc<World>, position: &BlockPos) {
        if self.shrieking_can_summon.swap(false, Ordering::Relaxed) {
            let warning_level = *self
                .warning_level
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            SculkShriekerBlock::respond(world, position, warning_level);
        }
    }

    fn tick(&self, world: &Arc<World>) {
        tick_vibration_listener(self, world, self.position);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_vibration_listener(&self) -> Option<&dyn BlockVibrationListener> {
        Some(self)
    }
}

impl SculkShriekerBlockEntity {
    pub const ID: &'static str = "minecraft:sculk_shrieker";
    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            warning_level: Mutex::new(0),
            shrieking_can_summon: AtomicBool::new(false),
            vibration_receiver: VibrationReceiver::new(),
        }
    }
}

impl BlockVibrationListener for SculkShriekerBlockEntity {
    fn vibration_receiver(&self) -> &VibrationReceiver {
        &self.vibration_receiver
    }

    fn vibration_range(&self) -> i32 {
        SculkShriekerBlock::LISTENER_RANGE
    }

    fn listens_to(&self, event: GameEvent) -> bool {
        tag::GameEvent::MINECRAFT_SHRIEKER_CAN_LISTEN
            .0
            .contains(&event.name())
    }

    fn can_receive_vibration(
        &self,
        world: &World,
        _event: GameEvent,
        _source_position: Vector3<f64>,
        source: Option<&dyn EntityBase>,
    ) -> bool {
        let (block, state) = world.get_block_and_state(&self.position);
        if block.id != BlockId::SCULK_SHRIEKER
            || SculkShriekerLikeProperties::from_state_id(state.id).shrieking
        {
            return false;
        }
        source.is_some_and(|source| {
            SculkShriekerBlock::try_get_player(world, source.get_entity()).is_some()
        })
    }

    fn on_receive_vibration(&self, world: &Arc<World>, info: &VibrationInfo) {
        let Some(source) = info.source.and_then(|uuid| world.get_entity_by_uuid(uuid)) else {
            return;
        };
        if let Some(player) = SculkShriekerBlock::try_get_player(world, source.get_entity()) {
            SculkShriekerBlock::try_shriek(world, &self.position, &player);
        }
    }
}
