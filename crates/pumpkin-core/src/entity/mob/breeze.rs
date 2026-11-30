use crate::entity::EntityBase;
use crate::entity::ai::goal::{Controls, Goal};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::projectile::ThrownItemEntity;
use crate::entity::projectile::wind_charge::{WIND_CHARGE_GRAVITY, WindChargeEntity};
use pumpkin_data::sound::SoundCategory;
use pumpkin_util::math::vector3::Vector3;
use rand::RngExt;
use std::sync::atomic::Ordering;
use crate::entity::projectile_deflection::{ProjectileDeflection, default_deflection};
use pumpkin_data::sound::Sound;
use std::sync::{Arc, Weak};

use pumpkin_data::entity::EntityType;

use crate::entity::{
    Entity,
    ai::goal::{
        active_target::ActiveTargetGoal, look_around::RandomLookAroundGoal,
        look_at_entity::LookAtEntityGoal, swim::SwimGoal, wander_around::WanderAroundGoal,
    },
    mob::{Mob, MobEntity},
};

pub struct BreezeEntity {
    pub mob_entity: MobEntity,
}

impl BreezeEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let breeze = Self { mob_entity };
        let mob_arc = Arc::new(breeze);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            goal_selector.add_goal(1, Box::new(BreezeShootGoal::default()));
            goal_selector.add_goal(2, Box::new(BreezeLongJumpGoal::default()));
            goal_selector.add_goal(3, Box::new(BreezeSlideGoal::default()));
            goal_selector.add_goal(5, Box::new(WanderAroundGoal::new(1.0)));
            goal_selector.add_goal(
                6,
                LookAtEntityGoal::with_default(mob_weak.clone(), &EntityType::PLAYER, 8.0),
            );
            goal_selector.add_goal(7, Box::new(RandomLookAroundGoal::default()));

            let target_selector = &mob_arc.mob_entity.target_selector;
            target_selector.add_goal(
                1,
                ActiveTargetGoal::with_default(&mob_arc.mob_entity, &EntityType::PLAYER, true),
            );
        };

        mob_arc
    }
}

impl Mob for BreezeEntity {
    fn cause_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
    ) -> bool {
        if fall_distance > 3.0 {
            caller.play_entity_sound(Sound::EntityBreezeLand, 1.0, 1.0);
        }
        self.mob_entity
            .living_entity
            .cause_fall_damage(caller, fall_distance, damage_modifier)
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn deflection(&self, projectile: &dyn EntityBase) -> ProjectileDeflection {
        let projectile_type = projectile.get_entity().entity_type;
        if projectile_type == &EntityType::WIND_CHARGE
            || projectile_type == &EntityType::BREEZE_WIND_CHARGE
        {
            ProjectileDeflection::None
        } else if default_deflection(&self.mob_entity.living_entity.entity)
            == ProjectileDeflection::Reverse
        {
            ProjectileDeflection::Breeze
        } else {
            ProjectileDeflection::None
        }
    }
}


const SHOOT_RANGE: f64 = 15.0;
const SHOOT_WINDUP_TICKS: i32 = 5;
const SHOOT_COOLDOWN_TICKS: i32 = 40;
const WIND_CHARGE_SPEED: f64 = 0.7;
const JUMP_COOLDOWN_TICKS: i32 = 80;
const SLIDE_MIN_RADIUS: f64 = 4.0;
const SLIDE_MAX_RADIUS: f64 = 8.0;

fn current_tick(mob: &dyn Mob) -> i32 {
    mob.get_entity().tick_count.load(Ordering::Relaxed)
}

fn on_ground(mob: &dyn Mob) -> bool {
    mob.get_entity().on_ground.load(Ordering::Relaxed)
}

fn live_target(mob: &dyn Mob) -> Option<Arc<dyn EntityBase>> {
    mob.get_mob_entity()
        .get_target()
        .filter(|target| target.get_entity().is_alive())
}

fn target_distance_sq(mob: &dyn Mob, target: &dyn EntityBase) -> f64 {
    mob.get_entity()
        .pos
        .load()
        .squared_distance_to_vec(&target.get_entity().pos.load())
}

fn face_target(mob: &dyn Mob, target: &Arc<dyn EntityBase>) {
    mob.get_mob_entity()
        .look_control
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .look_at_entity_with_range(target, 30.0, 30.0);
}

#[derive(Default)]
struct BreezeShootGoal {
    ticks: i32,
    next_shot_tick: i32,
}

impl BreezeShootGoal {
    fn shoot(mob: &dyn Mob, target: &Arc<dyn EntityBase>) {
        let entity = mob.get_entity();
        let world = entity.world.load_full();
        let pos = entity.pos.load();
        let snout = pos.y + entity.get_eye_height();
        let target_entity = target.get_entity();
        let target_pos = target_entity.pos.load();
        let dx = target_pos.x - pos.x;
        let dy =
            target_pos.y + f64::from(target_entity.entity_dimension.load().height) / 3.0 - snout;
        let dz = target_pos.z - pos.z;
        let spawn = Vector3::new(pos.x, snout, pos.z);
        let charge_entity = Entity::new(world.clone(), spawn, &EntityType::BREEZE_WIND_CHARGE);
        let thrown = ThrownItemEntity::new(charge_entity, entity, WIND_CHARGE_GRAVITY);
        thrown.entity.set_pos(spawn);
        let difficulty = world.level_info.load().difficulty as i32;
        thrown.set_velocity(
            dx,
            dy,
            dz,
            WIND_CHARGE_SPEED,
            f64::from(5 - difficulty * 4),
        );
        world.play_sound(Sound::EntityBreezeShoot, SoundCategory::Hostile, &pos);
        world.spawn_entity(Arc::new(WindChargeEntity::new_breeze(thrown)));
    }
}

impl Goal for BreezeShootGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if current_tick(mob) < self.next_shot_tick {
            return false;
        }
        let Some(target) = live_target(mob) else {
            return false;
        };
        target_distance_sq(mob, target.as_ref()) <= SHOOT_RANGE * SHOOT_RANGE
            && mob.has_line_of_sight(target.get_entity())
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.ticks < SHOOT_WINDUP_TICKS && live_target(mob).is_some()
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.ticks = 0;
        mob.get_mob_entity().steered().navigator().stop();
        mob.play_entity_sound(Sound::EntityBreezeInhale, 1.0, 1.0);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.next_shot_tick = current_tick(mob) + SHOOT_COOLDOWN_TICKS;
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(target) = live_target(mob) else {
            return;
        };
        face_target(mob, &target);
        self.ticks += 1;
        if self.ticks == SHOOT_WINDUP_TICKS {
            Self::shoot(mob, &target);
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }
}

#[derive(Default)]
struct BreezeLongJumpGoal {
    ticks: i32,
    next_jump_tick: i32,
}

impl Goal for BreezeLongJumpGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if current_tick(mob) < self.next_jump_tick || !on_ground(mob) {
            return false;
        }
        let Some(target) = live_target(mob) else {
            return false;
        };
        let distance_sq = target_distance_sq(mob, target.as_ref());
        distance_sq > SHOOT_RANGE * SHOOT_RANGE
            || (distance_sq > SLIDE_MAX_RADIUS * SLIDE_MAX_RADIUS
                && mob.get_random().random_range(0..20) == 0)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.ticks < 5 || !on_ground(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.ticks = 0;
        let Some(target) = live_target(mob) else {
            return;
        };
        let entity = mob.get_entity();
        let pos = entity.pos.load();
        let target_pos = target.get_entity().pos.load();
        let dx = target_pos.x - pos.x;
        let dz = target_pos.z - pos.z;
        let length = dx.hypot(dz).max(1.0e-4);
        let horizontal = (length / 18.0).clamp(0.4, 1.0);
        entity.velocity.store(Vector3::new(
            dx / length * horizontal,
            0.9,
            dz / length * horizontal,
        ));
        entity.velocity_dirty.store(true, Ordering::SeqCst);
        mob.play_entity_sound(Sound::EntityBreezeJump, 1.0, 1.0);
        face_target(mob, &target);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.next_jump_tick = current_tick(mob) + JUMP_COOLDOWN_TICKS;
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.ticks += 1;
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::JUMP
    }
}

#[derive(Default)]
struct BreezeSlideGoal {
    ticks: i32,
}

impl Goal for BreezeSlideGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(target) = live_target(mob) else {
            return false;
        };
        on_ground(mob)
            && target_distance_sq(mob, target.as_ref()) <= SHOOT_RANGE * SHOOT_RANGE
            && mob.get_random().random_range(0..6) == 0
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.ticks < 40 && !mob.is_navigator_idle() && live_target(mob).is_some()
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.ticks = 0;
        let Some(target) = live_target(mob) else {
            return;
        };
        let target_pos = target.get_entity().pos.load();
        let pos = mob.get_entity().pos.load();
        let (angle, radius) = {
            let mut rng = mob.get_random();
            (
                rng.random_range(0.0..std::f64::consts::TAU),
                rng.random_range(SLIDE_MIN_RADIUS..SLIDE_MAX_RADIUS),
            )
        };
        let destination = Vector3::new(
            target_pos.x + angle.cos() * radius,
            pos.y,
            target_pos.z + angle.sin() * radius,
        );
        mob.get_mob_entity()
            .steered()
            .navigator()
            .set_progress(NavigatorGoal::new(pos, destination, 1.2));
        mob.play_entity_sound(Sound::EntityBreezeSlide, 1.0, 1.0);
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.ticks += 1;
        if let Some(target) = live_target(mob) {
            face_target(mob, &target);
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}
