use std::sync::atomic::Ordering;

use pumpkin_data::tag::{self, Taggable};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use super::{Controls, Goal, GoalReach};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::ai::util::land_random_pos;
use crate::entity::mob::Mob;

const SCAN_INTERVAL: i32 = 20;
const HORIZONTAL_RANGE: i32 = 8;
const VERTICAL_RANGE: i32 = 4;
const FLEE_DISTANCE: i32 = 8;

pub struct AvoidRepellentGoal {
    repellent_tag: &'static tag::Tag,
    speed: f64,
    repellent: Option<BlockPos>,
    destination: Option<Vector3<f64>>,
}

impl AvoidRepellentGoal {
    #[must_use]
    pub const fn new(repellent_tag: &'static tag::Tag, speed: f64) -> Self {
        Self {
            repellent_tag,
            speed,
            repellent: None,
            destination: None,
        }
    }

    fn scan(&self, mob: &dyn Mob) -> Option<BlockPos> {
        let entity = mob.get_entity();
        let world = entity.world.load();
        let center = entity.block_pos.load();
        let mut nearest: Option<(i32, BlockPos)> = None;
        for dy in -VERTICAL_RANGE..=VERTICAL_RANGE {
            for dx in -HORIZONTAL_RANGE..=HORIZONTAL_RANGE {
                for dz in -HORIZONTAL_RANGE..=HORIZONTAL_RANGE {
                    let pos = BlockPos::new(center.0.x + dx, center.0.y + dy, center.0.z + dz);
                    let block = world.get_block(&pos);
                    if !block.has_tag(self.repellent_tag) {
                        continue;
                    }
                    let distance = dx * dx + dy * dy + dz * dz;
                    if nearest.is_none_or(|(best, _)| distance < best) {
                        nearest = Some((distance, pos));
                    }
                }
            }
        }
        nearest.map(|(_, pos)| pos)
    }

    fn is_still_repellent(&self, mob: &dyn Mob) -> bool {
        self.repellent.is_some_and(|pos| {
            mob.get_entity()
                .world
                .load()
                .get_block(&pos)
                .has_tag(self.repellent_tag)
        })
    }
}

impl Goal for AvoidRepellentGoal {
    fn tick_reach(&self, _mob: &dyn Mob, _running: bool) -> Option<GoalReach> {
        Some(GoalReach {
            speed: self.speed,
            ..GoalReach::default()
        })
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let entity = mob.get_entity();
        let tick = entity.tick_count.load(Ordering::Relaxed) + entity.entity_id;
        if tick.rem_euclid(SCAN_INTERVAL) != 0 {
            return false;
        }
        let Some(repellent) = self.scan(mob) else {
            return false;
        };
        let center = Vector3::new(
            f64::from(repellent.0.x) + 0.5,
            f64::from(repellent.0.y) + 0.5,
            f64::from(repellent.0.z) + 0.5,
        );
        let Some(destination) = land_random_pos::get_pos_away(mob, FLEE_DISTANCE, 4, center) else {
            return false;
        };
        self.repellent = Some(repellent);
        self.destination = Some(destination);
        true
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        !mob.is_navigator_idle() && self.is_still_repellent(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        if let Some(destination) = self.destination {
            let pos = mob.get_entity().pos.load();
            mob.get_mob_entity()
                .steered()
                .navigator()
                .set_progress(NavigatorGoal::new(pos, destination, self.speed));
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.repellent = None;
        self.destination = None;
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}
