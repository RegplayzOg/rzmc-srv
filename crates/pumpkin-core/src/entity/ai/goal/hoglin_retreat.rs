use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use pumpkin_data::attributes::Attributes;
use pumpkin_data::entity::EntityType;
use rand::RngExt;

use super::{Controls, Goal, GoalReach};
use crate::entity::EntityBase;
use crate::entity::ageable::AgeableMob;
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::ai::util::land_random_pos;
use crate::entity::mob::Mob;
use crate::entity::mob::hoglin::HoglinEntity;
use crate::entity::mob::piglin::PiglinEntity;

const SCAN_INTERVAL: i32 = 20;
const RETREAT_MIN_TICKS: i32 = 100;
const RETREAT_MAX_TICKS: i32 = 400;
const FLEE_DISTANCE: i32 = 8;
const CLOSE_ENOUGH: f64 = 6.0;

pub struct HoglinRetreatGoal {
    speed: f64,
    threat: Option<Weak<dyn EntityBase>>,
    retreat_until: i32,
}

impl HoglinRetreatGoal {
    #[must_use]
    pub const fn new(speed: f64) -> Self {
        Self {
            speed,
            threat: None,
            retreat_until: 0,
        }
    }

    fn follow_range(mob: &dyn Mob) -> f64 {
        mob.get_mob_entity()
            .living_entity
            .get_attribute_value(&Attributes::FOLLOW_RANGE)
    }

    fn outnumbered_by(mob: &dyn Mob) -> Option<Arc<dyn EntityBase>> {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let pos = entity.pos.load();
        let range = Self::follow_range(mob);
        let search = entity.bounding_box.load().expand(range, 4.0, range);
        let mut hoglins = 1;
        let mut piglins = 0;
        let mut nearest: Option<(f64, Arc<dyn EntityBase>)> = None;
        for other in world.get_entities_at_box(&search) {
            let other_entity = other.get_entity();
            if other_entity.entity_id == entity.entity_id || !other_entity.is_alive() {
                continue;
            }
            let Some(other_mob) = other.get_mob() else {
                continue;
            };
            if other_entity.entity_type == &EntityType::HOGLIN {
                if other_mob
                    .cast_any()
                    .downcast_ref::<HoglinEntity>()
                    .is_some_and(|hoglin| !hoglin.is_baby())
                {
                    hoglins += 1;
                }
            } else if other_entity.entity_type == &EntityType::PIGLIN
                && other_mob
                    .cast_any()
                    .downcast_ref::<PiglinEntity>()
                    .is_some_and(PiglinEntity::is_adult)
                && mob.has_line_of_sight(other_entity)
            {
                piglins += 1;
                let distance = other_entity.pos.load().squared_distance_to_vec(&pos);
                if nearest.as_ref().is_none_or(|(best, _)| distance < *best) {
                    nearest = Some((distance, other.clone()));
                }
            }
        }
        if piglins > hoglins {
            nearest.map(|(_, piglin)| piglin)
        } else {
            None
        }
    }

    fn flee(&self, mob: &dyn Mob, threat: &dyn EntityBase) {
        let threat_pos = threat.get_entity().pos.load();
        if let Some(destination) = land_random_pos::get_pos_away(mob, FLEE_DISTANCE, 4, threat_pos)
        {
            let pos = mob.get_entity().pos.load();
            mob.get_mob_entity()
                .steered()
                .navigator()
                .set_progress(NavigatorGoal::new(pos, destination, self.speed));
        }
    }
}

impl Goal for HoglinRetreatGoal {
    fn tick_reach(&self, mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        let range = Self::follow_range(mob);
        Some(GoalReach {
            entities: range,
            speed: self.speed,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let entity = mob.get_entity();
        let tick = entity.tick_count.load(Ordering::Relaxed);
        if mob
            .cast_any()
            .downcast_ref::<HoglinEntity>()
            .is_none_or(|hoglin| hoglin.is_baby())
        {
            return false;
        }
        if (tick + entity.entity_id).rem_euclid(SCAN_INTERVAL) != 0 {
            return false;
        }
        let Some(threat) = Self::outnumbered_by(mob) else {
            return false;
        };
        self.threat = Some(Arc::downgrade(&threat));
        self.retreat_until = tick
            + mob
                .get_random()
                .random_range(RETREAT_MIN_TICKS..=RETREAT_MAX_TICKS);
        true
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let tick = mob.get_entity().tick_count.load(Ordering::Relaxed);
        tick < self.retreat_until
            && self
                .threat
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|threat| threat.get_entity().is_alive())
    }

    fn start(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().set_target(None);
        if let Some(threat) = self.threat.as_ref().and_then(Weak::upgrade) {
            self.flee(mob, threat.as_ref());
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(threat) = self.threat.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        let close = threat
            .get_entity()
            .pos
            .load()
            .squared_distance_to_vec(&mob.get_entity().pos.load())
            < CLOSE_ENOUGH * CLOSE_ENOUGH;
        if close && mob.is_navigator_idle() {
            self.flee(mob, threat.as_ref());
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.threat = None;
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}
