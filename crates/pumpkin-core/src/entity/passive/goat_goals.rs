use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::{EntityPose, EntityType};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::sound::Sound;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use rand::RngExt;

use crate::entity::EntityBase;
use crate::entity::ai::goal::{Controls, Goal, GoalReach};
use crate::entity::mob::Mob;
use crate::entity::passive::goat::GoatEntity;

const RAM_MIN_DISTANCE: f64 = 4.0;
const RAM_MAX_DISTANCE: f64 = 7.0;
const RAM_PREPARE_TICKS: i32 = 20;
const RAM_SPEED: f64 = 3.0;
const RAM_MAX_CHARGE_TICKS: i32 = 40;
const RAM_HIT_RANGE: f64 = 0.6;
const RAM_KNOCKBACK: f64 = 2.5;
const RAM_SCREAMING_KNOCKBACK: f64 = 3.0;
const RAM_COOLDOWN_MIN: i32 = 600;
const RAM_COOLDOWN_MAX: i32 = 6000;
const RAM_SCREAMING_COOLDOWN_MIN: i32 = 100;
const RAM_SCREAMING_COOLDOWN_MAX: i32 = 400;
const LONG_JUMP_PREPARE_TICKS: i32 = 20;
const LONG_JUMP_COOLDOWN_MIN: i32 = 600;
const LONG_JUMP_COOLDOWN_MAX: i32 = 1200;
const LONG_JUMP_RANGE: i32 = 5;
const LONG_JUMP_MIN_DISTANCE: f64 = 3.0;
const LONG_JUMP_ATTEMPTS: usize = 10;

fn as_goat(mob: &dyn Mob) -> Option<&GoatEntity> {
    mob.cast_any().downcast_ref::<GoatEntity>()
}

fn is_adult(mob: &dyn Mob) -> bool {
    mob.as_ageable().is_some_and(|ageable| !ageable.is_baby())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RamPhase {
    Prepare,
    Charge,
}

pub struct GoatRamGoal {
    next_ram_tick: i32,
    phase: RamPhase,
    target: Option<Weak<dyn EntityBase>>,
    end: Vector3<f64>,
    timer: i32,
    hit: bool,
}

impl GoatRamGoal {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_ram_tick: 0,
            phase: RamPhase::Prepare,
            target: None,
            end: Vector3::new(0.0, 0.0, 0.0),
            timer: 0,
            hit: false,
        }
    }

    fn find_target(mob: &dyn Mob) -> Option<Arc<dyn EntityBase>> {
        let mob_entity = mob.get_mob_entity();
        let entity = &mob_entity.living_entity.entity;
        let world = entity.world.load();
        let pos = entity.pos.load();
        let search =
            entity
                .bounding_box
                .load()
                .expand(RAM_MAX_DISTANCE, RAM_MAX_DISTANCE, RAM_MAX_DISTANCE);
        world
            .get_entities_at_box(&search)
            .into_iter()
            .filter(|other| {
                let other_entity = other.get_entity();
                if other_entity.entity_id == entity.entity_id
                    || other_entity.entity_type == &EntityType::GOAT
                    || other.get_living_entity().is_none()
                    || !other_entity.is_alive()
                {
                    return false;
                }
                if !mob_entity.living_entity.can_attack(other.as_ref()) {
                    return false;
                }
                let other_pos = other_entity.pos.load();
                let dx = other_pos.x - pos.x;
                let dz = other_pos.z - pos.z;
                let horizontal = dx.hypot(dz);
                (RAM_MIN_DISTANCE..=RAM_MAX_DISTANCE).contains(&horizontal)
                    && (other_pos.y - pos.y).abs() < 1.5
                    && mob.has_line_of_sight(other_entity)
            })
            .min_by(|a, b| {
                let da = a.get_entity().pos.load().squared_distance_to_vec(&pos);
                let db = b.get_entity().pos.load().squared_distance_to_vec(&pos);
                da.total_cmp(&db)
            })
    }

    fn schedule_next(&mut self, mob: &dyn Mob) {
        let screaming = as_goat(mob).is_some_and(GoatEntity::is_screaming);
        let (low, high) = if screaming {
            (RAM_SCREAMING_COOLDOWN_MIN, RAM_SCREAMING_COOLDOWN_MAX)
        } else {
            (RAM_COOLDOWN_MIN, RAM_COOLDOWN_MAX)
        };
        let now = mob.get_entity().tick_count.load(Ordering::Relaxed);
        self.next_ram_tick = now + mob.get_random().random_range(low..=high);
    }
}

impl Default for GoatRamGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl Goal for GoatRamGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach {
            entities: RAM_MAX_DISTANCE + 2.0,
            players: RAM_MAX_DISTANCE + 2.0,
            speed: RAM_SPEED,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let entity = mob.get_entity();
        if !is_adult(mob)
            || entity.tick_count.load(Ordering::Relaxed) < self.next_ram_tick
            || !entity.on_ground.load(Ordering::Relaxed)
            || mob.get_controlling_passenger().is_some()
        {
            return false;
        }
        let Some(target) = Self::find_target(mob) else {
            return false;
        };
        let pos = entity.pos.load();
        let target_pos = target.get_entity().pos.load();
        let dx = target_pos.x - pos.x;
        let dz = target_pos.z - pos.z;
        let length = dx.hypot(dz);
        if length < 1.0E-4 {
            return false;
        }
        self.end = Vector3::new(
            target_pos.x + dx / length * 2.0,
            pos.y,
            target_pos.z + dz / length * 2.0,
        );
        self.target = Some(Arc::downgrade(&target));
        true
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let entity = mob.get_entity();
        if self.hit || !entity.is_alive() {
            return false;
        }
        match self.phase {
            RamPhase::Prepare => true,
            RamPhase::Charge => {
                if self.timer > RAM_MAX_CHARGE_TICKS {
                    return false;
                }
                let pos = entity.pos.load();
                let dx = self.end.x - pos.x;
                let dz = self.end.z - pos.z;
                dx * dx + dz * dz > 0.5
            }
        }
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.phase = RamPhase::Prepare;
        self.timer = 0;
        self.hit = false;
        let screaming = as_goat(mob).is_some_and(GoatEntity::is_screaming);
        mob.play_entity_sound(
            if screaming {
                Sound::EntityGoatScreamingPrepareRam
            } else {
                Sound::EntityGoatPrepareRam
            },
            1.0,
            1.0,
        );
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.timer += 1;
        let mob_entity = mob.get_mob_entity();
        let entity = &mob_entity.living_entity.entity;
        match self.phase {
            RamPhase::Prepare => {
                if let Some(target) = self.target.as_ref().and_then(Weak::upgrade) {
                    mob_entity.look_at_entity(target.as_ref(), 30.0, 30.0);
                }
                if self.timer >= RAM_PREPARE_TICKS {
                    self.phase = RamPhase::Charge;
                    self.timer = 0;
                }
            }
            RamPhase::Charge => {
                mob_entity
                    .steered()
                    .move_control()
                    .set_wanted_position(self.end.x, self.end.y, self.end.z, RAM_SPEED);
                let world = entity.world.load();
                let search = entity
                    .bounding_box
                    .load()
                    .expand(RAM_HIT_RANGE, 0.0, RAM_HIT_RANGE);
                let screaming = as_goat(mob).is_some_and(GoatEntity::is_screaming);
                for other in world.get_entities_at_box(&search) {
                    let other_entity = other.get_entity();
                    if other_entity.entity_id == entity.entity_id
                        || other_entity.entity_type == &EntityType::GOAT
                        || other.get_living_entity().is_none()
                        || !other_entity.is_alive()
                        || !mob_entity.living_entity.can_attack(other.as_ref())
                    {
                        continue;
                    }
                    let damage = mob_entity
                        .living_entity
                        .get_attribute_value(&Attributes::ATTACK_DAMAGE)
                        as f32;
                    let strength = if screaming {
                        RAM_SCREAMING_KNOCKBACK
                    } else {
                        RAM_KNOCKBACK
                    };
                    let damaged = other.damage_with_context(
                        other.as_ref(),
                        damage,
                        DamageType::MOB_ATTACK,
                        None,
                        Some(mob),
                        Some(mob),
                    );
                    if damaged {
                        crate::entity::combat::handle_knockback(
                            entity,
                            other.as_ref(),
                            strength,
                            damage,
                        );
                    }
                    mob.play_entity_sound(
                        if screaming {
                            Sound::EntityGoatScreamingRamImpact
                        } else {
                            Sound::EntityGoatRamImpact
                        },
                        1.0,
                        1.0,
                    );
                    self.hit = true;
                    break;
                }
            }
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.target = None;
        self.schedule_next(mob);
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn controls(&self) -> Controls {
        Controls::MOVE.union(Controls::LOOK)
    }
}

pub struct GoatLongJumpGoal {
    next_jump_tick: i32,
    landing: Option<Vector3<f64>>,
    timer: i32,
    launched: bool,
}

impl GoatLongJumpGoal {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_jump_tick: 0,
            landing: None,
            timer: 0,
            launched: false,
        }
    }

    fn pick_landing(mob: &dyn Mob) -> Option<Vector3<f64>> {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let pos = entity.pos.load();
        let origin = BlockPos::new(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        );
        let mut rng = mob.get_random();
        for _ in 0..LONG_JUMP_ATTEMPTS {
            let dx = rng.random_range(-LONG_JUMP_RANGE..=LONG_JUMP_RANGE);
            let dz = rng.random_range(-LONG_JUMP_RANGE..=LONG_JUMP_RANGE);
            let dy = rng.random_range(-LONG_JUMP_RANGE..=LONG_JUMP_RANGE);
            if f64::from(dx).hypot(f64::from(dz)) < LONG_JUMP_MIN_DISTANCE {
                continue;
            }
            let feet = BlockPos::new(origin.0.x + dx, origin.0.y + dy, origin.0.z + dz);
            let below = BlockPos::new(feet.0.x, feet.0.y - 1, feet.0.z);
            let head = BlockPos::new(feet.0.x, feet.0.y + 1, feet.0.z);
            if world.get_block_state(&below).is_solid()
                && !world.get_block_state(&feet).is_solid()
                && !world.get_block_state(&head).is_solid()
                && world.get_fluid(&feet).id == Fluid::EMPTY.id
            {
                return Some(Vector3::new(
                    f64::from(feet.0.x) + 0.5,
                    f64::from(feet.0.y),
                    f64::from(feet.0.z) + 0.5,
                ));
            }
        }
        None
    }

    fn solve_velocity(from: Vector3<f64>, to: Vector3<f64>) -> Option<Vector3<f64>> {
        let dx = to.x - from.x;
        let dz = to.z - from.z;
        let dy = to.y - from.y;
        let horizontal = dx.hypot(dz);
        if horizontal < 1.0E-4 {
            return None;
        }
        let (ux, uz) = (dx / horizontal, dz / horizontal);
        let mut best: Option<(f64, Vector3<f64>)> = None;
        for angle_step in 0..=6 {
            let angle = (45.0 + f64::from(angle_step) * 5.0_f64).to_radians();
            for speed_step in 0..=40 {
                let speed = 0.4 + f64::from(speed_step) * 0.04;
                let mut vh = speed * angle.cos();
                let mut vy = speed * angle.sin();
                let mut travelled = 0.0;
                let mut height = 0.0;
                let mut error = f64::MAX;
                for _ in 0..60 {
                    travelled += vh;
                    height += vy;
                    vy = (vy - 0.08) * 0.98;
                    vh *= 0.91;
                    if vy < 0.0 && height <= dy {
                        error = (travelled - horizontal).abs();
                        break;
                    }
                }
                if error < 0.6 && best.is_none_or(|(e, _)| error < e) {
                    best = Some((
                        error,
                        Vector3::new(
                            ux * speed * angle.cos(),
                            speed * angle.sin(),
                            uz * speed * angle.cos(),
                        ),
                    ));
                }
            }
        }
        best.map(|(_, velocity)| velocity)
    }

    fn schedule_next(&mut self, mob: &dyn Mob) {
        let now = mob.get_entity().tick_count.load(Ordering::Relaxed);
        self.next_jump_tick = now
            + mob
                .get_random()
                .random_range(LONG_JUMP_COOLDOWN_MIN..=LONG_JUMP_COOLDOWN_MAX);
    }
}

impl Default for GoatLongJumpGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl Goal for GoatLongJumpGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach::default())
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let entity = mob.get_entity();
        if !is_adult(mob)
            || entity.tick_count.load(Ordering::Relaxed) < self.next_jump_tick
            || !entity.on_ground.load(Ordering::Relaxed)
            || mob.get_mob_entity().get_target().is_some()
            || !mob.is_navigator_idle()
        {
            return false;
        }
        let Some(landing) = Self::pick_landing(mob) else {
            return false;
        };
        self.landing = Some(landing);
        true
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        if !self.launched {
            return true;
        }
        self.timer < 80 && !(mob.get_entity().on_ground.load(Ordering::Relaxed) && self.timer > 3)
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.timer = 0;
        self.launched = false;
        mob.get_entity().set_pose(EntityPose::LongJumping);
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.timer += 1;
        if self.launched {
            return;
        }
        let entity = mob.get_entity();
        let Some(landing) = self.landing else {
            self.launched = true;
            return;
        };
        entity.look_at(landing);
        if self.timer < LONG_JUMP_PREPARE_TICKS {
            return;
        }
        let screaming = as_goat(mob).is_some_and(GoatEntity::is_screaming);
        if let Some(velocity) = Self::solve_velocity(entity.pos.load(), landing) {
            entity.set_velocity(velocity);
            mob.play_entity_sound(
                if screaming {
                    Sound::EntityGoatScreamingLongJump
                } else {
                    Sound::EntityGoatLongJump
                },
                1.0,
                1.0,
            );
        }
        self.launched = true;
        self.timer = 0;
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.landing = None;
        self.launched = false;
        mob.get_entity().set_pose(EntityPose::Standing);
        self.schedule_next(mob);
    }

    fn controls(&self) -> Controls {
        Controls::MOVE.union(Controls::JUMP).union(Controls::LOOK)
    }
}
