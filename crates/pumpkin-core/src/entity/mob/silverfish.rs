use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Weak};

use pumpkin_data::BlockState;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

use crate::block::blocks::infested::InfestedBlock;
use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::{
    Entity, EntityBase,
    ai::goal::{
        Goal, look_around::RandomLookAroundGoal, look_at_entity::LookAtEntityGoal,
        melee_attack::MeleeAttackGoal, revenge::RevengeGoal, swim::SwimGoal, to_goal_ticks,
        wander_around::WanderAroundGoal,
    },
    mob::{Mob, MobEntity},
};

const FACE_OFFSETS: [(i32, i32, i32); 6] = [
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
    (-1, 0, 0),
    (1, 0, 0),
];

fn spread_offsets(limit: i32) -> impl Iterator<Item = i32> {
    std::iter::once(0).chain((1..=limit).flat_map(|n| [n, -n]))
}

struct MergeWithStoneGoal {
    wander: WanderAroundGoal,
    merge_at: Option<BlockPos>,
}

impl MergeWithStoneGoal {
    const fn new() -> Self {
        Self {
            wander: WanderAroundGoal::with_interval(1.0, 10),
            merge_at: None,
        }
    }
}

impl Goal for MergeWithStoneGoal {
    fn tick_reach(
        &self,
        mob: &dyn Mob,
        running: bool,
    ) -> Option<crate::entity::ai::goal::GoalReach> {
        let mut reach = self.wander.tick_reach(mob, running)?;
        reach.changes_blocks = true;
        Some(reach)
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if mob.get_mob_entity().get_target().is_some() {
            return false;
        }
        if !mob.is_navigator_idle() {
            return false;
        }
        let entity = mob.get_entity();
        let world = entity.world.load();
        if world.level_info.load().game_rules.mob_griefing
            && mob.get_random().random_range(0..to_goal_ticks(10)) == 0
        {
            let (dx, dy, dz) = FACE_OFFSETS[mob.get_random().random_range(0..FACE_OFFSETS.len())];
            let pos = entity.pos.load();
            let target = BlockPos::new(
                pos.x.floor() as i32 + dx,
                (pos.y + 0.5).floor() as i32 + dy,
                pos.z.floor() as i32 + dz,
            );
            let block = world.get_block(&target);
            if InfestedBlock::infested_of(block).is_some() {
                self.merge_at = Some(target);
                return true;
            }
        }
        self.merge_at = None;
        self.wander.can_start(mob)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.merge_at.is_none() && self.wander.should_continue(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        let Some(target) = self.merge_at.take() else {
            self.wander.start(mob);
            return;
        };
        let entity = mob.get_entity();
        let world = entity.world.load();
        let (block, state) = world.get_block_and_state(&target);
        if let Some(infested) = InfestedBlock::infested_state_for(block, state.id) {
            world.set_block_state(&target, infested, BlockFlags::NOTIFY_ALL);
            entity.remove();
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.merge_at = None;
        self.wander.stop(mob);
    }

    fn controls(&self) -> crate::entity::ai::goal::Controls {
        self.wander.controls()
    }
}

const SILVERFISH_HUNTS: &[Hunt] = &[Hunt::new(2, TargetMatch::Type(&EntityType::PLAYER), true)];

pub struct SilverfishEntity {
    pub entity: Arc<MobEntity>,
    wake_up_friends_ticks: AtomicI32,
}

impl SilverfishEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let entity = Arc::new(MobEntity::new(entity));
        let silverfish = Self {
            entity,
            wake_up_friends_ticks: AtomicI32::new(0),
        };
        let mob_arc = Arc::new(silverfish);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        {
            let goal_selector = &mob_arc.entity.goals_selector;
            let target_selector = &mob_arc.entity.target_selector;

            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            goal_selector.add_goal(4, Box::new(MeleeAttackGoal::new(1.0, false)));
            goal_selector.add_goal(5, Box::new(MergeWithStoneGoal::new()));
            goal_selector.add_goal(
                8,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 8.0),
            );
            goal_selector.add_goal(8, Box::new(RandomLookAroundGoal::default()));

            target_selector.add_goal(1, Box::new(RevengeGoal::new(true).alerting_others()));
            hunting::apply(target_selector, &mob_arc.entity, SILVERFISH_HUNTS);
        };

        mob_arc
    }
}

impl SilverfishEntity {
    fn wake_up_friends(&self) {
        let entity = &self.entity.living_entity.entity;
        let world = entity.world.load();
        let pos = entity.pos.load();
        let origin = BlockPos::new(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        );
        let griefing = world.level_info.load().game_rules.mob_griefing;
        for dy in spread_offsets(5) {
            for dx in spread_offsets(10) {
                for dz in spread_offsets(10) {
                    let target = BlockPos::new(origin.0.x + dx, origin.0.y + dy, origin.0.z + dz);
                    let (block, state) = world.get_block_and_state(&target);
                    if !InfestedBlock::is_infested(block) {
                        continue;
                    }
                    if griefing {
                        if world
                            .break_block(&target, None, BlockFlags::NOTIFY_ALL)
                            .is_some()
                            && world.level_info.load().game_rules.block_drops
                        {
                            InfestedBlock::spawn_silverfish(&world, &target);
                        }
                    } else if let Some(host) = InfestedBlock::host_state_for(block, state.id) {
                        world.set_block_state(&target, host, BlockFlags::NOTIFY_ALL);
                    }
                    if rand::rng().random::<bool>() {
                        return;
                    }
                }
            }
        }
    }
}

impl Mob for SilverfishEntity {
    fn mob_play_step_sound(&self, _pos: &BlockPos, _state: &BlockState) {
        self.play_entity_sound(Sound::EntitySilverfishStep, 0.15, 1.0);
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.entity
    }

    fn mob_tick(&self, _caller: &dyn EntityBase) {
        let entity = &self.entity.living_entity.entity;
        if !entity.is_alive() {
            return;
        }

        let yaw = entity.yaw.load();
        entity.body_yaw.store(yaw);
        entity.head_yaw.store(yaw);
    }

    fn custom_server_ai_step(&self, _caller: &dyn EntityBase) {
        let ticks = self.wake_up_friends_ticks.load(Ordering::Relaxed);
        if ticks > 0 {
            self.wake_up_friends_ticks
                .store(ticks - 1, Ordering::Relaxed);
            if ticks == 1 {
                self.wake_up_friends();
            }
        }
    }

    fn on_damage(&self, _damage_type: DamageType, _source: Option<&dyn EntityBase>) {
        if self.wake_up_friends_ticks.load(Ordering::Relaxed) == 0 {
            self.wake_up_friends_ticks.store(20, Ordering::Relaxed);
        }
    }
}
