use std::sync::Arc;
use std::sync::atomic::Ordering;

use pumpkin_data::attributes::Attributes;

use super::{Controls, Goal, GoalReach};
use crate::entity::EntityBase;
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::ai::util::land_random_pos;
use crate::entity::mob::Mob;
use crate::entity::mob::piglin::PiglinEntity;

const FLEE_DISTANCE: i32 = 8;
const CLOSE_ENOUGH: f64 = 6.0;

pub struct PiglinBabyFleeGoal {
    speed: f64,
    threat: Option<Arc<dyn EntityBase>>,
}

impl PiglinBabyFleeGoal {
    #[must_use]
    pub const fn new(speed: f64) -> Self {
        Self {
            speed,
            threat: None,
        }
    }

    fn piglin(mob: &dyn Mob) -> Option<&PiglinEntity> {
        mob.cast_any().downcast_ref::<PiglinEntity>()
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

impl Goal for PiglinBabyFleeGoal {
    fn tick_reach(&self, mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        let range = mob
            .get_mob_entity()
            .living_entity
            .get_attribute_value(&Attributes::FOLLOW_RANGE);
        Some(GoalReach {
            entities: range,
            speed: self.speed,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(piglin) = Self::piglin(mob) else {
            return false;
        };
        if !piglin.is_baby() || piglin.avoid_timer.load(Ordering::Relaxed) <= 0 {
            return false;
        }
        let Some(threat) = piglin.avoid_target() else {
            return false;
        };
        self.threat = Some(threat);
        true
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        Self::piglin(mob).is_some_and(|piglin| piglin.avoid_timer.load(Ordering::Relaxed) > 0)
            && self
                .threat
                .as_ref()
                .is_some_and(|threat| threat.get_entity().is_alive())
    }

    fn start(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().set_target(None);
        if let Some(threat) = self.threat.as_ref() {
            self.flee(mob, threat.as_ref());
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(threat) = self.threat.as_ref() else {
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
