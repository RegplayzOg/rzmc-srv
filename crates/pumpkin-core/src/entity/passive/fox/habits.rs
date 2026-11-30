use std::sync::atomic::Ordering::Relaxed;

use pumpkin_data::Block;
use pumpkin_data::block_properties::NetherWartLikeProperties;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

use super::as_fox;
use crate::entity::ai::goal::move_to_target_pos::{MoveToTargetPos, MoveToTargetPosGoal};
use crate::entity::ai::goal::{Controls, Goal, GoalReach, ParentHandle};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::mob::Mob;
use crate::world::World;

const SLEEP_RETRY_TICKS: i32 = 140;
const SLEEP_PLAYER_RANGE: f64 = 8.0;
const SHELTER_INTERVAL: i32 = 100;
const SHELTER_SPEED: f64 = 1.25;
const BERRY_SPEED: f64 = 1.2;
const BERRY_RANGE: i32 = 12;
const BERRY_VERTICAL_RANGE: i32 = 2;
const BERRY_REACH: f64 = 2.0;

fn player_near(mob: &dyn Mob, range: f64) -> bool {
    let entity = mob.get_entity();
    let world = entity.world.load();
    world
        .get_nearby_players(entity.pos.load(), range)
        .iter()
        .any(|player| !player.is_spectator() && !player.is_creative())
}

pub struct FoxSleepGoal {
    cooldown: i32,
}

impl FoxSleepGoal {
    #[must_use]
    pub const fn new() -> Self {
        Self { cooldown: 0 }
    }
}

impl Default for FoxSleepGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl Goal for FoxSleepGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach {
            players: SLEEP_PLAYER_RANGE,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return false;
        }
        let Some(fox) = as_fox(mob) else {
            return false;
        };
        let entity = mob.get_entity();
        let world = entity.world.load();
        let can_sleep = world.is_bright_outside()
            && entity.on_ground.load(Relaxed)
            && !entity.touching_water.load(Relaxed)
            && !fox.is_defending()
            && !fox.is_interested()
            && !fox.is_crouching()
            && fox.mob_entity.get_target().is_none()
            && mob.is_navigator_idle()
            && !player_near(mob, SLEEP_PLAYER_RANGE);
        if !can_sleep {
            self.cooldown = mob.get_random().random_range(0..SLEEP_RETRY_TICKS);
        }
        can_sleep
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let Some(fox) = as_fox(mob) else {
            return false;
        };
        fox.is_sleeping()
            && mob.get_entity().world.load().is_bright_outside()
            && !player_near(mob, SLEEP_PLAYER_RANGE)
    }

    fn start(&mut self, mob: &dyn Mob) {
        if let Some(fox) = as_fox(mob) {
            fox.set_sitting(false);
            fox.set_crouching(false);
            fox.set_interested(false);
            fox.set_sleeping(true);
        }
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn stop(&mut self, mob: &dyn Mob) {
        if let Some(fox) = as_fox(mob) {
            fox.set_sleeping(false);
        }
        self.cooldown = mob.get_random().random_range(0..SLEEP_RETRY_TICKS);
    }

    fn controls(&self) -> Controls {
        Controls::MOVE.union(Controls::JUMP).union(Controls::LOOK)
    }
}

pub struct FoxSeekShelterGoal {
    interval: i32,
    destination: Option<Vector3<f64>>,
}

impl FoxSeekShelterGoal {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            interval: 0,
            destination: None,
        }
    }

    fn find_shelter(mob: &dyn Mob) -> Option<Vector3<f64>> {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let origin = entity.block_pos.load();
        let mut rng = mob.get_random();
        for _ in 0..10 {
            let pos = BlockPos::new(
                origin.0.x + rng.random_range(-10..=10),
                origin.0.y + rng.random_range(-3..=3),
                origin.0.z + rng.random_range(-10..=10),
            );
            if !world.can_see_sky(&pos)
                && world.get_block_state(&pos.down()).is_solid()
                && !world.get_block_state(&pos).is_solid()
                && !world.get_block_state(&pos.up()).is_solid()
            {
                return Some(Vector3::new(
                    f64::from(pos.0.x) + 0.5,
                    f64::from(pos.0.y),
                    f64::from(pos.0.z) + 0.5,
                ));
            }
        }
        None
    }
}

impl Default for FoxSeekShelterGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl Goal for FoxSeekShelterGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach {
            speed: SHELTER_SPEED,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if self.interval > 0 {
            self.interval -= 1;
            return false;
        }
        self.interval = SHELTER_INTERVAL;
        let Some(fox) = as_fox(mob) else {
            return false;
        };
        if fox.is_sleeping() || fox.mob_entity.get_target().is_some() {
            return false;
        }
        let entity = mob.get_entity();
        let world = entity.world.load();
        let pos = entity.block_pos.load();
        if !world.is_bright_outside() || !world.can_see_sky(&pos) {
            return false;
        }
        self.destination = Self::find_shelter(mob);
        self.destination.is_some()
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        !mob.is_navigator_idle()
    }

    fn start(&mut self, mob: &dyn Mob) {
        if let Some(destination) = self.destination {
            let pos = mob.get_entity().pos.load();
            mob.get_mob_entity()
                .steered()
                .navigator()
                .set_progress(NavigatorGoal::new(pos, destination, SHELTER_SPEED));
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.destination = None;
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}

struct BerryTarget;

static BERRY_TARGET: BerryTarget = BerryTarget;

impl MoveToTargetPos for BerryTarget {
    fn is_target_pos(&self, world: &World, block_pos: BlockPos) -> bool {
        let (block, state) = world.get_block_and_state(&block_pos);
        block == &Block::SWEET_BERRY_BUSH
            && NetherWartLikeProperties::from_state_id(state.id).age >= 2
    }

    fn get_desired_distance_to_target(&self) -> f64 {
        BERRY_REACH
    }
}

pub struct FoxEatBerriesGoal {
    inner: MoveToTargetPosGoal<BerryTarget>,
    ticks_picking: i32,
}

impl FoxEatBerriesGoal {
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: MoveToTargetPosGoal::new(
                ParentHandle::from_static(&BERRY_TARGET),
                BERRY_SPEED,
                BERRY_RANGE,
                BERRY_VERTICAL_RANGE,
            ),
            ticks_picking: 0,
        }
    }

    fn pick_berries(&self, mob: &dyn Mob) {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let pos = self.inner.target_pos;
        let (block, state) = world.get_block_and_state(&pos);
        if block != &Block::SWEET_BERRY_BUSH {
            return;
        }
        let mut props = NetherWartLikeProperties::from_state_id(state.id);
        if props.age < 2 {
            return;
        }
        let mut count = 1 + mob.get_random().random_range(0..2) + i32::from(props.age == 3);
        props.age = 1;
        world.set_block_state(
            &pos,
            props.to_state_id(&Block::SWEET_BERRY_BUSH),
            BlockFlags::NOTIFY_LISTENERS,
        );
        let mob_entity = mob.get_mob_entity();
        let hand_empty = mob_entity
            .living_entity
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::MAIN_HAND)
            .is_empty();
        if hand_empty {
            mob_entity.set_item_slot(
                &EquipmentSlot::MAIN_HAND,
                ItemStack::new(1, &Item::SWEET_BERRIES),
            );
            count -= 1;
        }
        if count > 0 {
            world.drop_stack(&pos, ItemStack::new(count as u8, &Item::SWEET_BERRIES));
        }
        world.play_sound_fine(
            Sound::BlockSweetBerryBushPickBerries,
            SoundCategory::Blocks,
            &pos.to_centered_f64(),
            1.0,
            1.0,
        );
    }
}

impl Default for FoxEatBerriesGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl Goal for FoxEatBerriesGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach {
            speed: BERRY_SPEED,
            changes_blocks: true,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        as_fox(mob).is_some_and(|fox| !fox.is_sleeping()) && self.inner.can_start(mob)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        as_fox(mob).is_some_and(|fox| !fox.is_sleeping()) && self.inner.should_continue(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.ticks_picking = 0;
        if let Some(fox) = as_fox(mob) {
            fox.clear_states();
        }
        self.inner.start(mob);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.inner.stop(mob);
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.inner.tick(mob);
        if self.inner.is_reached_target() {
            self.ticks_picking += 1;
            if self.ticks_picking == 40 {
                self.pick_berries(mob);
            }
        } else {
            self.ticks_picking = 0;
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        self.inner.controls()
    }
}
