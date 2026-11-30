use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use crossbeam::atomic::AtomicCell;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use uuid::Uuid;

use crate::block::blocks::creaking_heart::CreakingHeartBlock;
use crate::entity::mob::creaking::CreakingEntity;
use crate::entity::spawn_util::{SpawnStrategy, try_spawn_mob};
use crate::world::World;
use pumpkin_data::block_properties::{
    CreakingHeartLikeProperties, CreakingHeartState, GlowLichenLikeProperties,
};
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockId};
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;
use pumpkin_data::entity::EntityType;
use pumpkin_util::Difficulty;
use rand::RngExt;

use super::BlockEntity;

const TICK_INTERVAL: i32 = 20;
const TICK_INTERVAL_VARIANCE: i32 = 5;
const SPAWN_PLAYER_RANGE: f64 = 32.0;
const SPAWN_ATTEMPTS: i32 = 5;
const SPAWN_RANGE_XZ: i32 = 16;
const SPAWN_RANGE_Y: i32 = 8;
const RESIN_RANGE_XZ: i32 = 8;
const RESIN_RANGE_Y: i32 = 4;
const RESIN_ATTEMPTS: i32 = 48;

pub struct CreakingHeartBlockEntity {
    pub position: BlockPos,
    pub creaking_uuid: AtomicCell<Option<Uuid>>,
    ticker: AtomicI32,
}

impl BlockEntity for CreakingHeartBlockEntity {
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
        let creaking_uuid = nbt
            .get_uuid("creaking")
            .or_else(|| {
                nbt.get_string("creaking")
                    .and_then(|uuid_str| Uuid::parse_str(uuid_str).ok())
            })
            .or_else(|| {
                nbt.get_string("creaking_uuid")
                    .and_then(|uuid_str| Uuid::parse_str(uuid_str).ok())
            });
        Self {
            position,
            creaking_uuid: AtomicCell::new(creaking_uuid),
            ticker: AtomicI32::new(0),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(uuid) = self.creaking_uuid.load() {
            nbt.put_uuid("creaking", uuid);
        }
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        if let Some(uuid) = self.creaking_uuid.load() {
            nbt.put_uuid("creaking", uuid);
        }
        Some(nbt)
    }

    fn tick(&self, world: &Arc<World>) {
        if self.ticker.fetch_sub(1, Ordering::Relaxed) > 0 {
            return;
        }
        self.ticker.store(
            TICK_INTERVAL + rand::rng().random_range(0..TICK_INTERVAL_VARIANCE),
            Ordering::Relaxed,
        );
        CreakingHeartBlock::refresh_state(world, &self.position);
        let (block, state_id) = world.get_block_and_state_id(&self.position);
        if block.id != BlockId::CREAKING_HEART
            || CreakingHeartLikeProperties::from_state_id(state_id).creaking_heart_state
                != CreakingHeartState::Awake
        {
            return;
        }
        if let Some(uuid) = self.creaking_uuid.load() {
            if world.get_entity_by_uuid(uuid).is_some() {
                return;
            }
            self.creaking_uuid.store(None);
        }
        self.spawn_protector(world);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl CreakingHeartBlockEntity {
    pub const ID: &'static str = "minecraft:creaking_heart";

    #[must_use]
    pub const fn new(position: BlockPos) -> Self {
        Self {
            position,
            creaking_uuid: AtomicCell::new(None),
            ticker: AtomicI32::new(0),
        }
    }

    fn spawn_protector(&self, world: &Arc<World>) {
        let level_info = world.level_info.load();
        if level_info.difficulty == Difficulty::Peaceful || !level_info.game_rules.spawn_mobs {
            return;
        }
        if world
            .get_closest_player(self.position.to_centered_f64(), SPAWN_PLAYER_RANGE)
            .is_none()
        {
            return;
        }
        let Some(creaking) = try_spawn_mob(
            &EntityType::CREAKING,
            CreakingEntity::new,
            world,
            &self.position,
            SPAWN_ATTEMPTS,
            SPAWN_RANGE_XZ,
            SPAWN_RANGE_Y,
            SpawnStrategy::OnTopOfColliderNoLeaves,
            true,
        ) else {
            return;
        };
        creaking.set_transient(self.position);
        self.creaking_uuid
            .store(Some(creaking.mob_entity.living_entity.entity.entity_uuid));
        world.play_sound(
            Sound::EntityCreakingSpawn,
            SoundCategory::Hostile,
            &self.position.to_f64(),
        );
    }

    pub fn is_protector(&self, creaking_uuid: Uuid) -> bool {
        self.creaking_uuid
            .load()
            .is_none_or(|uuid| uuid == creaking_uuid)
    }

    pub fn set_creaking_uuid(&self, uuid: Option<Uuid>) {
        self.creaking_uuid.store(uuid);
    }

    pub fn creaking_hurt(&self, world: &Arc<World>) {
        world.play_sound(
            Sound::BlockCreakingHeartHurt,
            SoundCategory::Blocks,
            &self.position.to_f64(),
        );
        let state_id = world.get_block_state_id(&self.position);
        if Block::from_state_id(state_id).id != BlockId::CREAKING_HEART
            || CreakingHeartLikeProperties::from_state_id(state_id).creaking_heart_state
                != CreakingHeartState::Awake
        {
            return;
        }
        let count = rand::rng().random_range(2..=3);
        for _ in 0..count {
            if let Some(pos) = self.spread_resin(world) {
                world.play_sound(
                    Sound::BlockResinPlace,
                    SoundCategory::Blocks,
                    &pos.to_centered_f64(),
                );
                world.emit_game_event(GameEvent::BlockPlace.name(), pos.to_centered_f64());
            }
        }
    }

    fn spread_resin(&self, world: &Arc<World>) -> Option<BlockPos> {
        let mut rng = rand::rng();
        for _ in 0..RESIN_ATTEMPTS {
            let log_pos = self.position.offset(Vector3::new(
                rng.random_range(-RESIN_RANGE_XZ..=RESIN_RANGE_XZ),
                rng.random_range(-RESIN_RANGE_Y..=RESIN_RANGE_Y),
                rng.random_range(-RESIN_RANGE_XZ..=RESIN_RANGE_XZ),
            ));
            if !world
                .get_block(&log_pos)
                .has_tag(&tag::Block::MINECRAFT_PALE_OAK_LOGS)
            {
                continue;
            }
            let directions = BlockDirection::all();
            let direction = directions[rng.random_range(0..directions.len())];
            let target = log_pos.offset(direction.to_offset());
            let (target_block, _) = world.get_block_and_state_id(&target);
            let water = target_block.id == BlockId::WATER;
            if target_block.id != BlockId::AIR && !water {
                continue;
            }
            let mut props = GlowLichenLikeProperties::default(&Block::RESIN_CLUMP);
            match direction.opposite() {
                BlockDirection::Down => props.down = true,
                BlockDirection::Up => props.up = true,
                BlockDirection::North => props.north = true,
                BlockDirection::South => props.south = true,
                BlockDirection::West => props.west = true,
                BlockDirection::East => props.east = true,
            }
            props.waterlogged = water;
            world.set_block_state(
                &target,
                props.to_state_id(&Block::RESIN_CLUMP),
                BlockFlags::NOTIFY_ALL,
            );
            return Some(target);
        }
        None
    }
}
