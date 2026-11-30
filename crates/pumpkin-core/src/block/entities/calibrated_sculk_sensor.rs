use super::BlockEntity;
use crate::block::blocks::redstone::sculk_sensor::SculkSensorBlock;
use crate::entity::EntityBase;
use crate::world::World;
use crate::world::vibration::{
    BlockVibrationListener, VibrationInfo, VibrationReceiver, tick_vibration_listener,
};
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::tag;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use std::sync::Arc;
use std::sync::Mutex;

pub struct CalibratedSculkSensorBlockEntity {
    pub position: BlockPos,
    pub last_vibration_frequency: Mutex<i32>,
    pub vibration_receiver: VibrationReceiver,
}

impl BlockEntity for CalibratedSculkSensorBlockEntity {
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
        let last_vibration_frequency = nbt.get_int("last_vibration_frequency").unwrap_or(0);
        Self {
            position,
            last_vibration_frequency: Mutex::new(last_vibration_frequency),
            vibration_receiver: VibrationReceiver::new(),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Ok(freq) = self.last_vibration_frequency.lock() {
            nbt.put_int("last_vibration_frequency", *freq);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        nbt.put_int(
            "last_vibration_frequency",
            *self.last_vibration_frequency.try_lock().ok()?,
        );
        Some(nbt)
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

impl CalibratedSculkSensorBlockEntity {
    pub const ID: &'static str = "minecraft:calibrated_sculk_sensor";
    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            last_vibration_frequency: Mutex::new(0),
            vibration_receiver: VibrationReceiver::new(),
        }
    }
}

impl BlockVibrationListener for CalibratedSculkSensorBlockEntity {
    fn vibration_receiver(&self) -> &VibrationReceiver {
        &self.vibration_receiver
    }

    fn vibration_range(&self) -> i32 {
        SculkSensorBlock::CALIBRATED_LISTENER_RANGE
    }

    fn listens_to(&self, event: GameEvent) -> bool {
        tag::GameEvent::MINECRAFT_VIBRATIONS
            .0
            .contains(&event.name())
    }

    fn can_receive_vibration(
        &self,
        world: &World,
        event: GameEvent,
        source_position: Vector3<f64>,
        _source: Option<&dyn EntityBase>,
    ) -> bool {
        SculkSensorBlock::can_receive_vibration(world, &self.position, event, source_position)
    }

    fn on_receive_vibration(&self, world: &Arc<World>, info: &VibrationInfo) {
        SculkSensorBlock::on_receive_vibration(world, &self.position, info);
    }
}
