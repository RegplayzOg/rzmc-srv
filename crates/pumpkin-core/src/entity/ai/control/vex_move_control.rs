use crate::entity::ai::control::move_control::{MoveControl, Operation};
use crate::entity::ai::control::{Control, MoveControlTrait};
use crate::entity::mob::Mob;
use pumpkin_util::math::vector3::Vector3;

pub struct VexMoveControl {
    wanted: Vector3<f64>,
    speed_modifier: f64,
    operation: Operation,
}

impl VexMoveControl {
    #[must_use]
    pub fn new() -> Self {
        Self {
            wanted: Vector3::default(),
            speed_modifier: 0.0,
            operation: Operation::Wait,
        }
    }
}

impl Default for VexMoveControl {
    fn default() -> Self {
        Self::new()
    }
}

impl Control for VexMoveControl {}

impl MoveControlTrait for VexMoveControl {
    fn tick(&mut self, mob: &dyn Mob) {
        if self.operation != Operation::MoveTo {
            return;
        }
        let mob_entity = mob.get_mob_entity();
        let entity = &mob_entity.living_entity.entity;
        let pos = entity.pos.load();
        let offset = self.wanted - pos;
        let distance = offset.length();
        let size = entity.bounding_box.load().get_average_side_length();
        if distance < size {
            self.operation = Operation::Wait;
            entity.velocity.store(entity.velocity.load() * 0.5);
            return;
        }
        let speed = self.speed_modifier * 0.05;
        entity
            .velocity
            .store(entity.velocity.load() + offset * (speed / distance));
        let face = mob_entity
            .get_target()
            .map_or(offset, |target| target.get_entity().pos.load() - pos);
        let yaw = (face.z.atan2(face.x).to_degrees() as f32) - 90.0;
        entity
            .yaw
            .store(MoveControl::rotlerp(entity.yaw.load(), yaw, 90.0));
    }

    fn set_wanted_position(&mut self, x: f64, y: f64, z: f64, speed_modifier: f64) {
        self.wanted = Vector3::new(x, y, z);
        self.speed_modifier = speed_modifier;
        self.operation = Operation::MoveTo;
    }

    fn has_wanted(&self) -> bool {
        self.operation == Operation::MoveTo
    }

    fn get_speed_modifier(&self) -> f64 {
        self.speed_modifier
    }

    fn get_wanted_position(&self) -> Vector3<f64> {
        self.wanted
    }

    fn set_wait(&mut self) {
        self.operation = Operation::Wait;
    }
}
