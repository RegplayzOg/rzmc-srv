use super::BlockEntity;
use crate::block::blocks::sculk::sculk_spreader::SculkSpreader;
use crate::plugin::api::events::block::SculkBloomEvent;
use crate::world::World;
use pumpkin_data::{
    Block,
    block_properties::SculkCatalystLikeProperties,
    particle::Particle,
    sound::{Sound, SoundCategory},
};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::{position::BlockPos, vector2::Vector2, vector3::Vector3};
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;
use std::sync::{Arc, Mutex};

pub struct SculkCatalystBlockEntity {
    pub position: BlockPos,
    pub decay_delay: Mutex<i32>,
    pub spreader: Mutex<SculkSpreader>,
}

impl BlockEntity for SculkCatalystBlockEntity {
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
        let decay_delay = nbt.get_int("decay_delay").unwrap_or(0);
        let mut spreader = SculkSpreader::default();
        spreader.read_nbt(nbt);
        Self {
            position,
            decay_delay: Mutex::new(decay_delay),
            spreader: Mutex::new(spreader),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Ok(decay_delay) = self.decay_delay.lock() {
            nbt.put_int("decay_delay", *decay_delay);
        }
        if let Ok(spreader) = self.spreader.lock() {
            spreader.write_nbt(nbt);
        }
    }

    fn tick(&self, world: &Arc<World>) {
        if let Ok(mut spreader) = self.spreader.lock() {
            spreader.update(world, &self.position);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        nbt.put_int("decay_delay", *self.decay_delay.try_lock().ok()?);
        Some(nbt)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl SculkCatalystBlockEntity {
    pub const ID: &'static str = "minecraft:sculk_catalyst";
    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            decay_delay: Mutex::new(0),
            spreader: Mutex::new(SculkSpreader::default()),
        }
    }

    pub const LISTENER_RANGE: i32 = 8;

    pub fn try_consume_death(world: &Arc<World>, death_pos: Vector3<f64>, experience: i32) -> bool {
        if experience <= 0 {
            return false;
        }
        let center = BlockPos::floored_v(death_pos);
        let range = Self::LISTENER_RANGE;
        let mut candidates: Vec<Arc<dyn BlockEntity>> = Vec::new();
        for chunk_x in ((center.0.x - range) >> 4)..=((center.0.x + range) >> 4) {
            for chunk_z in ((center.0.z - range) >> 4)..=((center.0.z + range) >> 4) {
                if let Some(entities) = world.block_entities.get(&Vector2::new(chunk_x, chunk_z)) {
                    candidates.extend(entities.values().cloned());
                }
            }
        }
        for candidate in candidates {
            let Some(catalyst) = candidate.as_any().downcast_ref::<Self>() else {
                continue;
            };
            let catalyst_pos = catalyst.position;
            let center_pos = catalyst_pos.to_centered_f64();
            if (center_pos - death_pos).length_squared()
                > f64::from(Self::LISTENER_RANGE * Self::LISTENER_RANGE)
            {
                continue;
            }
            if world.get_block(&catalyst_pos).id != Block::SCULK_CATALYST.id {
                continue;
            }
            let mut charge = experience;
            if let Some(server) = world.server.upgrade() {
                let event = server.plugin_manager.fire_blocking(
                    &server,
                    SculkBloomEvent::new(catalyst_pos, world.clone(), charge),
                );
                if event.cancelled {
                    continue;
                }
                charge = event.charge;
            }
            if let Ok(mut spreader) = catalyst.spreader.lock() {
                spreader.add_cursors(center, charge);
            }
            Self::bloom(world, &catalyst_pos);
            return true;
        }
        false
    }

    fn bloom(world: &Arc<World>, pos: &BlockPos) {
        let block = &Block::SCULK_CATALYST;
        let mut props = SculkCatalystLikeProperties::from_state_id(world.get_block_state_id(pos));
        if !props.bloom {
            props.bloom = true;
            world.set_block_state(pos, props.to_state_id(block), BlockFlags::NOTIFY_ALL);
            world.schedule_block_tick(block, *pos, 8, TickPriority::Normal);
        }
        let center = pos.to_centered_f64();
        world.spawn_particle(
            Vector3::new(center.x, f64::from(pos.0.y) + 1.15, center.z),
            Vector3::new(0.2, 0.0, 0.2),
            0.0,
            2,
            Particle::SculkSoul,
        );
        let pitch = 0.6 + rand::rng().random::<f32>() * 0.4;
        world.play_sound_fine(
            Sound::BlockSculkCatalystBloom,
            SoundCategory::Blocks,
            &center,
            2.0,
            pitch,
        );
    }
}
