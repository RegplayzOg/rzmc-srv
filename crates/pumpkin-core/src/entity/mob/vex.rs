use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, Weak};

use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_data::tracked_data;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use rand::RngExt;

use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::control::vex_move_control::VexMoveControl;
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::mob::raider;
use crate::entity::projectile::owner::EntityReference;
use crate::entity::{
    Entity, EntityBase,
    ai::goal::{Controls, Goal, look_at_entity::LookAtEntityGoal, swim::SwimGoal},
    mob::{Mob, MobEntity},
};
use crate::plugin::api::events::entity::entity_target::TargetReason;

const VEX_HUNTS: &[Hunt] = &[Hunt::new(3, TargetMatch::Type(&EntityType::PLAYER), true)];

const CHARGING_FLAG: i8 = 1;

pub struct VexEntity {
    pub mob_entity: MobEntity,
    owner: EntityReference,
    bound_origin: Mutex<Option<BlockPos>>,
    has_limited_life: AtomicBool,
    limited_life_ticks: AtomicI32,
    charging: AtomicBool,
}

impl VexEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let vex = Self {
            mob_entity,
            owner: EntityReference::none(),
            bound_origin: Mutex::new(None),
            has_limited_life: AtomicBool::new(false),
            limited_life_ticks: AtomicI32::new(0),
            charging: AtomicBool::new(false),
        };
        let mob_arc = Arc::new(vex);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        *mob_arc
            .mob_entity
            .move_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Box::new(VexMoveControl::new());

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            goal_selector.add_goal(4, Box::new(VexChargeAttackGoal));
            goal_selector.add_goal(8, Box::new(VexRandomMoveGoal));
            goal_selector.add_goal(
                9,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 3.0),
            );

            let target_selector = &mob_arc.mob_entity.target_selector;
            target_selector.add_goal(1, raider::revenge_goal());
            target_selector.add_goal(2, Box::new(VexCopyOwnerTargetGoal));
            hunting::apply(target_selector, &mob_arc.mob_entity, VEX_HUNTS);
        };

        mob_arc
    }

    pub fn set_owner(&self, owner: &Entity) {
        self.owner.set_uuid(Some(owner.entity_uuid));
    }

    pub fn set_bound_origin(&self, pos: BlockPos) {
        *self
            .bound_origin
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(pos);
    }

    pub fn bound_origin(&self) -> Option<BlockPos> {
        *self
            .bound_origin
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_limited_life(&self, ticks: i32) {
        self.has_limited_life.store(true, Ordering::Relaxed);
        self.limited_life_ticks.store(ticks, Ordering::Relaxed);
    }

    pub fn is_charging(&self) -> bool {
        self.charging.load(Ordering::Relaxed)
    }

    pub fn set_charging(&self, charging: bool) {
        self.charging.store(charging, Ordering::Relaxed);
        self.mob_entity.living_entity.entity.set_synced_data(
            tracked_data::vex::DATA_FLAGS_ID,
            if charging { CHARGING_FLAG } else { 0 },
        );
    }

    fn owner_entity(&self) -> Option<Arc<dyn EntityBase>> {
        let world = self.mob_entity.living_entity.entity.world.load();
        self.owner.get(&world)
    }
}

impl Mob for VexEntity {
    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn get_mob_gravity(&self) -> f64 {
        0.0
    }

    fn should_check_fall_damage(&self) -> bool {
        false
    }

    fn travel(&self, caller: &dyn EntityBase) -> bool {
        self.mob_entity
            .living_entity
            .travel_flying_with_speed(caller, 0.0);
        true
    }

    fn mob_tick(&self, caller: &dyn EntityBase) {
        let entity = &self.mob_entity.living_entity.entity;
        entity.no_physics.store(true, Ordering::Relaxed);
        if self.has_limited_life.load(Ordering::Relaxed) {
            let remaining = self.limited_life_ticks.fetch_sub(1, Ordering::Relaxed) - 1;
            if remaining <= 0 {
                self.limited_life_ticks.store(20, Ordering::Relaxed);
                caller.damage(caller, 1.0, DamageType::STARVE);
            }
        }
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        self.owner.write_nbt(nbt, "owner");
        if self.has_limited_life.load(Ordering::Relaxed) {
            nbt.put_int("life_ticks", self.limited_life_ticks.load(Ordering::Relaxed));
        }
        if let Some(pos) = self.bound_origin() {
            nbt.put_int("bound_x", pos.0.x);
            nbt.put_int("bound_y", pos.0.y);
            nbt.put_int("bound_z", pos.0.z);
        }
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.owner.read_nbt(nbt, "owner");
        if let Some(ticks) = nbt.get_int("life_ticks") {
            self.set_limited_life(ticks);
        }
        if let (Some(x), Some(y), Some(z)) = (
            nbt.get_int("bound_x"),
            nbt.get_int("bound_y"),
            nbt.get_int("bound_z"),
        ) {
            self.set_bound_origin(BlockPos::new(x, y, z));
        }
    }
}

fn as_vex(mob: &dyn Mob) -> Option<&VexEntity> {
    mob.cast_any().downcast_ref::<VexEntity>()
}

fn has_wanted_position(mob: &dyn Mob) -> bool {
    mob.get_mob_entity()
        .move_control
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .has_wanted()
}

fn set_wanted_position(mob: &dyn Mob, pos: Vector3<f64>, speed: f64) {
    mob.get_mob_entity()
        .move_control
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .set_wanted_position(pos.x, pos.y, pos.z, speed);
}

struct VexChargeAttackGoal;

impl Goal for VexChargeAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(target) = mob.get_mob_entity().get_target() else {
            return false;
        };
        if has_wanted_position(mob) || mob.get_random().random_range(0..7) != 0 {
            return false;
        }
        mob.get_entity()
            .pos
            .load()
            .squared_distance_to_vec(&target.get_entity().pos.load())
            > 4.0
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        has_wanted_position(mob)
            && as_vex(mob).is_some_and(VexEntity::is_charging)
            && mob
                .get_mob_entity()
                .get_target()
                .is_some_and(|target| target.get_entity().is_alive())
    }

    fn start(&mut self, mob: &dyn Mob) {
        if let Some(target) = mob.get_mob_entity().get_target() {
            set_wanted_position(mob, target.get_entity().get_eye_pos(), 1.0);
        }
        if let Some(vex) = as_vex(mob) {
            vex.set_charging(true);
        }
        mob.play_entity_sound(Sound::EntityVexCharge, 1.0, 1.0);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        if let Some(vex) = as_vex(mob) {
            vex.set_charging(false);
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(target) = mob.get_mob_entity().get_target() else {
            return;
        };
        let entity = mob.get_entity();
        let target_entity = target.get_entity();
        if entity
            .bounding_box
            .load()
            .intersects(&target_entity.bounding_box.load())
        {
            mob.get_mob_entity().try_attack(mob, target.as_ref());
            if let Some(vex) = as_vex(mob) {
                vex.set_charging(false);
            }
        } else {
            let distance = entity
                .pos
                .load()
                .squared_distance_to_vec(&target_entity.pos.load());
            if distance < 9.0 {
                set_wanted_position(mob, target_entity.get_eye_pos(), 1.0);
            }
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}

struct VexRandomMoveGoal;

impl Goal for VexRandomMoveGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        !has_wanted_position(mob) && mob.get_random().random_range(0..7) == 0
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        false
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let entity = mob.get_entity();
        let origin = as_vex(mob)
            .and_then(VexEntity::bound_origin)
            .unwrap_or_else(|| entity.block_pos.load());
        let world = entity.world.load();
        for _ in 0..3 {
            let pos = {
                let mut rng = mob.get_random();
                BlockPos::new(
                    origin.0.x - 7 + rng.random_range(0..15),
                    origin.0.y - 5 + rng.random_range(0..11),
                    origin.0.z - 7 + rng.random_range(0..15),
                )
            };
            if world.get_block_state(&pos).is_air() {
                let wanted = Vector3::new(
                    f64::from(pos.0.x) + 0.5,
                    f64::from(pos.0.y) + 0.5,
                    f64::from(pos.0.z) + 0.5,
                );
                set_wanted_position(mob, wanted, 0.25);
                if mob.get_mob_entity().get_target().is_none() {
                    mob.get_mob_entity()
                        .look_control
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .look_at_with_range(wanted.x, wanted.y, wanted.z, 180.0, 20.0);
                }
                break;
            }
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}

struct VexCopyOwnerTargetGoal;

impl VexCopyOwnerTargetGoal {
    fn owner_target(mob: &dyn Mob) -> Option<Arc<dyn EntityBase>> {
        let owner = as_vex(mob)?.owner_entity()?;
        owner.get_mob()?.get_mob_entity().get_target()
    }
}

impl Goal for VexCopyOwnerTargetGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        Self::owner_target(mob).is_some_and(|target| mob.can_attack(target.as_ref()))
    }

    fn start(&mut self, mob: &dyn Mob) {
        mob.set_mob_target(Self::owner_target(mob), TargetReason::Unknown);
    }

    fn controls(&self) -> Controls {
        Controls::TARGET
    }
}
