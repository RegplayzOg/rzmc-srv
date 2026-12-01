use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crossbeam::atomic::AtomicCell;

use crate::entity::player::Player;
use crate::entity::vehicle::minecart::container::{self, MinecartInventory};
use crate::entity::{Entity, EntityBase, living::LivingEntity};
use crate::server::Server;
use crate::world::game_event::GameEventContext;

use pumpkin_data::Block;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::CustomNameImpl;
use pumpkin_data::entity::{EntityType, MobCategory};
use pumpkin_data::fluid::Fluid;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_inventory::Inventory;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::java::client::play::Metadata;
use pumpkin_util::GameMode;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;

use crate::entity::vehicle::vehicle::VehicleEntity;

const FRONT_SEAT_OFFSET: f32 = 0.2;
const BACK_SEAT_OFFSET: f32 = -0.6;
const ANIMAL_SEAT_SHIFT: f32 = 0.2;
const CHEST_BOAT_CONTAINER_SIZE: usize = 27;
const OUT_OF_CONTROL_LIMIT: f32 = 60.0;
const BUBBLE_COLUMN_DELAY: i32 = 60;
const GRAVITY_ACCELERATION: f64 = 0.04;
const FLOWING_WATER_ACCELERATION: f64 = 7.0e-4;
const BUOYANCY_SCALE: f64 = 0.061_538_460_162_967_97;
const BUBBLE_DOWN_IMPULSE: f64 = -0.7;
const BUBBLE_UP_IMPULSE_PLAYER: f64 = 2.7;
const BUBBLE_UP_IMPULSE_MOB: f64 = 0.6;
const FALL_BREAK_DISTANCE: f64 = 3.0;
const PICKUP_INFLATE_XZ: f64 = 0.2;
const PICKUP_INFLATE_Y: f64 = -0.01;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoatStatus {
    InWater,
    UnderWater,
    UnderFlowingWater,
    OnLand,
    InAir,
}

#[must_use]
pub const fn is_chest_boat(entity_type: &EntityType) -> bool {
    entity_type.id == EntityType::ACACIA_CHEST_BOAT.id
        || entity_type.id == EntityType::BAMBOO_CHEST_RAFT.id
        || entity_type.id == EntityType::BIRCH_CHEST_BOAT.id
        || entity_type.id == EntityType::CHERRY_CHEST_BOAT.id
        || entity_type.id == EntityType::DARK_OAK_CHEST_BOAT.id
        || entity_type.id == EntityType::JUNGLE_CHEST_BOAT.id
        || entity_type.id == EntityType::MANGROVE_CHEST_BOAT.id
        || entity_type.id == EntityType::OAK_CHEST_BOAT.id
        || entity_type.id == EntityType::PALE_OAK_CHEST_BOAT.id
        || entity_type.id == EntityType::POPLAR_CHEST_BOAT.id
        || entity_type.id == EntityType::SPRUCE_CHEST_BOAT.id
}

pub struct BoatEntity {
    pub vehicle: VehicleEntity,
    out_of_control_ticks: AtomicCell<f32>,
    status: AtomicCell<BoatStatus>,
    water_level: AtomicCell<f64>,
    land_friction: AtomicCell<f32>,
    last_yd: AtomicCell<f64>,
    last_y: AtomicCell<f64>,
    fall_distance: AtomicCell<f64>,
    bubble_time: AtomicI32,
    in_bubble_column: AtomicBool,
    bubble_column_down: AtomicBool,
    left_paddle_moving: AtomicBool,
    right_paddle_moving: AtomicBool,
    inventory: Option<Arc<MinecartInventory>>,
}

impl BoatEntity {
    #[must_use]
    pub fn new(mut entity: Entity) -> Self {
        entity.blocks_building = true;
        let inventory = is_chest_boat(entity.entity_type)
            .then(|| Arc::new(MinecartInventory::new(CHEST_BOAT_CONTAINER_SIZE)));
        Self {
            vehicle: VehicleEntity::new(entity),
            out_of_control_ticks: AtomicCell::new(0.0),
            status: AtomicCell::new(BoatStatus::InAir),
            water_level: AtomicCell::new(f64::MIN),
            land_friction: AtomicCell::new(0.0),
            last_yd: AtomicCell::new(0.0),
            last_y: AtomicCell::new(f64::NAN),
            fall_distance: AtomicCell::new(0.0),
            bubble_time: AtomicI32::new(0),
            in_bubble_column: AtomicBool::new(false),
            bubble_column_down: AtomicBool::new(false),
            left_paddle_moving: AtomicBool::new(false),
            right_paddle_moving: AtomicBool::new(false),
            inventory,
        }
    }

    const fn max_passengers(&self) -> usize {
        if self.inventory.is_some() { 1 } else { 2 }
    }

    pub fn open_custom_inventory_screen(&self, player: &Arc<Player>) -> bool {
        let Some(inventory) = &self.inventory else {
            return false;
        };
        let entity_type = self.vehicle.entity.entity_type;
        let bedrock_key = if entity_type.id == EntityType::BAMBOO_CHEST_RAFT.id {
            translation::bedrock::ENTITY_CHEST_RAFT_NAME
        } else {
            translation::bedrock::ENTITY_CHEST_BOAT_NAME
        };
        let title = TextComponent::translate_cross(
            format!("entity.minecraft.{}", entity_type.resource_name),
            bedrock_key,
            [],
        );
        let opened = container::open(&self.vehicle.entity, player, inventory, title, false);
        if opened {
            let world = self.vehicle.entity.world.load();
            world.emit_game_event_with_context(
                GameEvent::ContainerOpen.name(),
                self.vehicle.entity.pos.load(),
                &GameEventContext {
                    source_entity: Some(player.as_ref()),
                },
            );
        }
        opened
    }

    pub fn set_paddles(&self, left: bool, right: bool) {
        self.left_paddle_moving.store(left, Ordering::Relaxed);
        self.right_paddle_moving.store(right, Ordering::Relaxed);

        self.vehicle.entity.send_meta_data(
            &[
                Metadata::new(pumpkin_data::tracked_data::boat::ID_PADDLE_LEFT, left),
                Metadata::new(pumpkin_data::tracked_data::boat::ID_PADDLE_RIGHT, right),
            ],
            None,
        );
    }

    #[must_use]
    pub fn status(&self) -> BoatStatus {
        self.status.load()
    }

    fn enter_bubble_column(&self, drag_down: bool) {
        self.in_bubble_column.store(true, Ordering::Relaxed);
        self.bubble_column_down.store(drag_down, Ordering::Relaxed);
        if self.bubble_time.load(Ordering::Relaxed) == 0 {
            self.set_bubble_time(BUBBLE_COLUMN_DELAY);
        }
    }

    fn is_driven_by_player(caller: &dyn EntityBase) -> bool {
        caller
            .get_controlling_passenger()
            .is_some_and(|passenger| passenger.get_player().is_some())
    }

    fn scan_bounds(bounds: &BoundingBox) -> (i32, i32, i32, i32) {
        (
            bounds.min.x.floor() as i32,
            bounds.max.x.ceil() as i32,
            bounds.min.z.floor() as i32,
            bounds.max.z.ceil() as i32,
        )
    }

    fn underwater_status(&self) -> Option<BoatStatus> {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let bounds = entity.bounding_box.load();
        let (x0, x1, z0, z1) = Self::scan_bounds(&bounds);
        let y0 = (bounds.max.y - self.last_yd.load()).floor() as i32;
        let y1 = bounds.max.y.ceil() as i32;
        let mut underwater = false;
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let pos = BlockPos::new(x, y, z);
                    let (fluid, state) = world.get_fluid_and_fluid_state(&pos);
                    if !fluid.matches_type(&Fluid::WATER) {
                        continue;
                    }
                    let surface =
                        f64::from(y) + f64::from(world.get_fluid_height(&pos, fluid, &state));
                    if bounds.max.y < surface {
                        if !state.is_source {
                            return Some(BoatStatus::UnderFlowingWater);
                        }
                        underwater = true;
                    }
                }
            }
        }
        underwater.then_some(BoatStatus::UnderWater)
    }

    fn check_in_water(&self) -> bool {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let bounds = entity.bounding_box.load();
        let (x0, x1, z0, z1) = Self::scan_bounds(&bounds);
        let y0 = bounds.min.y.floor() as i32;
        let y1 = (bounds.min.y + 0.001).ceil() as i32;
        let mut level = f64::MIN;
        let mut in_water = false;
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let pos = BlockPos::new(x, y, z);
                    let (fluid, state) = world.get_fluid_and_fluid_state(&pos);
                    if !fluid.matches_type(&Fluid::WATER) {
                        continue;
                    }
                    let surface =
                        f64::from(y) + f64::from(world.get_fluid_height(&pos, fluid, &state));
                    level = level.max(surface);
                    in_water |= bounds.min.y < surface;
                }
            }
        }
        self.water_level.store(level);
        in_water
    }

    fn ground_friction(&self, caller: &dyn EntityBase) -> f32 {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let bounds = entity.bounding_box.load();
        let probe = BoundingBox {
            min: Vector3::new(bounds.min.x, bounds.min.y - 0.001, bounds.min.z),
            max: Vector3::new(bounds.max.x, bounds.min.y, bounds.max.z),
        };
        let (_, positions) = world.get_block_collisions(probe, caller);
        let mut total = 0.0f32;
        let mut count = 0u32;
        let mut seen: Vec<BlockPos> = Vec::new();
        for (_, pos) in positions {
            if seen.contains(&pos) {
                continue;
            }
            seen.push(pos);
            let block = world.get_block(&pos);
            if block.id == Block::LILY_PAD.id {
                continue;
            }
            total += block.slipperiness;
            count += 1;
        }
        if count == 0 {
            0.0
        } else {
            total / count as f32
        }
    }

    fn compute_status(&self, caller: &dyn EntityBase) -> BoatStatus {
        if let Some(status) = self.underwater_status() {
            self.water_level
                .store(self.vehicle.entity.bounding_box.load().max.y);
            return status;
        }
        if self.check_in_water() {
            return BoatStatus::InWater;
        }
        let friction = self.ground_friction(caller);
        if friction > 0.0 {
            self.land_friction.store(friction);
            return BoatStatus::OnLand;
        }
        BoatStatus::InAir
    }

    fn water_level_above(&self) -> f64 {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let bounds = entity.bounding_box.load();
        let (x0, x1, z0, z1) = Self::scan_bounds(&bounds);
        let y0 = bounds.min.y.floor() as i32;
        let y1 = bounds.max.y.ceil() as i32;
        let mut top = f64::from(y0) + 1.0;
        for x in x0..x1 {
            for z in z0..z1 {
                let mut column_top = f64::from(y0);
                for y in y0..y1 {
                    let pos = BlockPos::new(x, y, z);
                    let (fluid, state) = world.get_fluid_and_fluid_state(&pos);
                    if fluid.matches_type(&Fluid::WATER) {
                        let height = world.get_fluid_height(&pos, fluid, &state);
                        column_top = f64::from(y) + f64::from(height);
                        if height < 1.0 {
                            break;
                        }
                    } else if column_top > f64::from(y0) {
                        break;
                    }
                }
                top = top.max(column_top);
            }
        }
        top
    }

    fn float_boat(&self, old_status: BoatStatus, status: BoatStatus) -> BoatStatus {
        let entity = &self.vehicle.entity;
        let mut status = status;
        let mut y_acceleration = if entity.has_no_gravity.load(Ordering::Relaxed) {
            0.0
        } else {
            -GRAVITY_ACCELERATION
        };
        let mut buoyancy = 0.0;
        let friction;
        if old_status == BoatStatus::InAir
            && status != BoatStatus::InAir
            && status != BoatStatus::OnLand
        {
            let pos = entity.pos.load();
            self.water_level.store(pos.y + f64::from(entity.height()));
            let target_y = self.water_level_above() - f64::from(entity.height()) + 0.101;
            entity.set_pos(Vector3::new(pos.x, target_y, pos.z));
            let mut velocity = entity.velocity.load();
            velocity.y = 0.0;
            entity.velocity.store(velocity);
            self.last_yd.store(0.0);
            status = BoatStatus::InWater;
        } else {
            match status {
                BoatStatus::InWater => {
                    buoyancy = (self.water_level.load() - entity.pos.load().y)
                        / f64::from(entity.height());
                    friction = 0.9;
                }
                BoatStatus::UnderFlowingWater => {
                    y_acceleration = -FLOWING_WATER_ACCELERATION;
                    friction = 0.9;
                }
                BoatStatus::UnderWater => {
                    buoyancy = 0.01;
                    friction = 0.45;
                }
                BoatStatus::InAir => friction = 0.9,
                BoatStatus::OnLand => {
                    friction = f64::from(self.land_friction.load());
                }
            }
            let velocity = entity.velocity.load();
            entity.velocity.store(Vector3::new(
                velocity.x * friction,
                velocity.y + y_acceleration,
                velocity.z * friction,
            ));
            if buoyancy > 0.0 {
                let velocity = entity.velocity.load();
                entity.velocity.store(Vector3::new(
                    velocity.x,
                    (velocity.y + buoyancy * BUOYANCY_SCALE) * 0.75,
                    velocity.z,
                ));
            }
        }
        status
    }

    fn eject_passengers(&self) {
        let ids: Vec<i32> = self
            .vehicle
            .entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|passenger| passenger.get_entity().entity_id)
            .collect();
        for id in ids {
            self.vehicle.entity.remove_passenger(id);
        }
    }

    fn set_bubble_time(&self, time: i32) {
        self.bubble_time.store(time, Ordering::Relaxed);
        self.vehicle.entity.send_meta_data(
            &[Metadata::new(
                pumpkin_data::tracked_data::boat::ID_BUBBLE_TIME,
                pumpkin_protocol::codec::var_int::VarInt(time),
            )],
            None,
        );
    }

    fn tick_bubble_column(&self) {
        let entity = &self.vehicle.entity;
        let mut time = self.bubble_time.load(Ordering::Relaxed);
        if time > 0 {
            time -= 1;
            self.set_bubble_time(time);
            if time == 0 {
                let velocity = entity.velocity.load();
                if self.bubble_column_down.load(Ordering::Relaxed) {
                    entity
                        .velocity
                        .store(velocity + Vector3::new(0.0, BUBBLE_DOWN_IMPULSE, 0.0));
                    self.eject_passengers();
                } else {
                    let has_player = entity
                        .passengers
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .iter()
                        .any(|passenger| passenger.get_player().is_some());
                    let up = if has_player {
                        BUBBLE_UP_IMPULSE_PLAYER
                    } else {
                        BUBBLE_UP_IMPULSE_MOB
                    };
                    entity
                        .velocity
                        .store(Vector3::new(velocity.x, up, velocity.z));
                }
                entity.send_velocity();
            }
            self.in_bubble_column.store(false, Ordering::Relaxed);
        }
    }

    fn track_fall(&self, delta_y: f64) {
        let entity = &self.vehicle.entity;
        if entity.has_vehicle() {
            self.fall_distance.store(0.0);
            return;
        }
        if entity.on_ground.load(Ordering::Relaxed) {
            let distance = self.fall_distance.swap(0.0);
            if distance > FALL_BREAK_DISTANCE && self.status.load() == BoatStatus::OnLand {
                self.break_from_fall(distance);
            }
        } else {
            let below = entity.block_pos.load().down();
            let over_water = entity
                .world
                .load()
                .get_fluid(&below)
                .matches_type(&Fluid::WATER);
            if !over_water && delta_y < 0.0 {
                self.fall_distance
                    .store(self.fall_distance.load() - delta_y);
            }
        }
    }

    fn break_from_fall(&self, distance: f64) {
        let passengers = self
            .vehicle
            .entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for passenger in passengers {
            if let Some(living) = passenger.get_living_entity() {
                living.handle_fall_damage(passenger.as_ref(), distance, 1.0);
            }
        }
        if self.vehicle.entity.is_removed() {
            return;
        }
        self.vehicle.entity.remove();
        self.drop_boat_items();
    }

    fn drop_boat_items(&self) {
        let world = self.vehicle.entity.world.load();
        if !world.level_info.load().game_rules.entity_drops {
            return;
        }
        let position = self.vehicle.entity.block_pos.load();
        if let Some(container) = &self.inventory
            && container.claim_drops()
        {
            container.unpack_loot(&crate::world::loot::LootContextParameters {
                world: Some(&world),
                position: Some(self.vehicle.entity.pos.load()),
                ..Default::default()
            });
            let inventory: Arc<dyn Inventory> = container.clone();
            world.scatter_inventory(&position, &inventory);
        }
        if let Some(item) = Item::from_registry_key(self.vehicle.entity.entity_type.resource_name) {
            let mut stack = ItemStack::new(1, item);
            if let Some(custom_name) = self.vehicle.entity.custom_name.load().as_ref() {
                stack.set_data_component(CustomNameImpl {
                    name: custom_name.clone(),
                });
            }
            world.drop_stack(&position, stack);
        }
    }

    fn is_water_animal(entity: &dyn EntityBase) -> bool {
        let category = entity.get_entity().entity_type.category;
        category == &MobCategory::WATER_CREATURE
            || category == &MobCategory::WATER_AMBIENT
            || category == &MobCategory::UNDERGROUND_WATER_CREATURE
    }

    fn collide_with_entities(&self, caller: &dyn EntityBase) {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let area = entity.bounding_box.load().expand(
            PICKUP_INFLATE_XZ,
            PICKUP_INFLATE_Y,
            PICKUP_INFLATE_XZ,
        );
        let can_pick_up = !Self::is_driven_by_player(caller);
        for other in world.get_entities_at_box(&area) {
            let other_entity = other.get_entity();
            if other_entity.entity_id == entity.entity_id
                || other.is_spectator()
                || !other.is_pushable()
                || other_entity.has_passenger(entity.entity_id)
            {
                continue;
            }
            let room = entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len()
                < self.max_passengers();
            if can_pick_up
                && room
                && !other_entity.has_vehicle()
                && f64::from(other_entity.width()) < f64::from(entity.width())
                && other.get_living_entity().is_some()
                && other.get_player().is_none()
                && !Self::is_water_animal(other.as_ref())
                && let Some(vehicle) = world.get_entity_by_id(entity.entity_id)
            {
                entity.add_passenger(vehicle, other.clone());
            } else {
                caller.push(other.as_ref());
            }
        }
    }
}

impl EntityBase for BoatEntity {
    fn get_gravity(&self) -> f64 {
        super::DEFAULT_GRAVITY
    }

    fn passenger_attachment_point(
        &self,
        passenger: &dyn EntityBase,
        index: usize,
    ) -> Option<Vector3<f64>> {
        let entity = self.get_entity();
        let seats = entity.entity_type.boat?;
        let mut offset = seats.single_passenger_x_offset;
        let passenger_count = entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len();
        if passenger_count > 1 {
            offset = if index == 0 {
                FRONT_SEAT_OFFSET
            } else {
                BACK_SEAT_OFFSET
            };
            if passenger
                .get_mob()
                .and_then(|mob| mob.as_animal())
                .is_some()
            {
                offset += ANIMAL_SEAT_SHIFT;
            }
        }
        Some(crate::entity::attachment_point(
            [0.0, seats.ride_height, f64::from(offset)],
            1.0,
            entity.yaw.load(),
        ))
    }

    fn get_controlling_passenger(&self) -> Option<Arc<dyn EntityBase>> {
        self.get_entity()
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .first()
            .filter(|passenger| passenger.get_living_entity().is_some())
            .cloned()
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(inventory) = &self.inventory {
            inventory.write_nbt(nbt);
        }
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        if let Some(inventory) = &self.inventory {
            inventory.read_nbt(nbt);
        }
    }

    fn dismount_location_for_passenger(&self, passenger: &dyn EntityBase) -> Vector3<f64> {
        crate::entity::dismount_helper::boat_dismount_location(&self.vehicle.entity, passenger)
    }

    /// Vanilla `AbstractBoat.checkFallDamage`: no `fallOn`, water below stops the fall.
    fn check_fall_damage(&self, caller: &dyn EntityBase, y_motion: f64, on_ground: bool) {
        let entity = &self.vehicle.entity;
        if caller.is_passenger() {
            return;
        }
        if on_ground {
            entity.fall_distance.store(0.0);
            return;
        }
        let water_below = entity.world.load().fluid_state_has_tag(
            &entity.block_pos.load().down(),
            &pumpkin_data::tag::Fluid::MINECRAFT_WATER,
        );
        if !water_below && y_motion < 0.0 {
            entity
                .fall_distance
                .store(entity.fall_distance.load() - f64::from(y_motion as f32));
        }
    }

    fn get_entity(&self) -> &Entity {
        &self.vehicle.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn has_container_inventory(&self) -> bool {
        self.inventory.is_some()
    }

    fn get_container_inventory(&self) -> Option<Arc<dyn Inventory>> {
        let container = self.inventory.as_ref()?;
        if container.has_loot_table() {
            let world = self.vehicle.entity.world.load();
            container.unpack_loot(&crate::world::loot::LootContextParameters {
                world: Some(&world),
                position: Some(self.vehicle.entity.pos.load()),
                ..Default::default()
            });
        }
        Some(container.clone() as Arc<dyn Inventory>)
    }

    fn tick(&self, caller: &dyn EntityBase, _server: &Server) {
        let entity = &self.vehicle.entity;
        entity.update_last_pos();
        entity.base_tick(caller);
        self.vehicle.tick();

        let old_status = self.status.load();
        let mut status = self.compute_status(caller);
        self.status.store(status);

        if matches!(
            status,
            BoatStatus::UnderWater | BoatStatus::UnderFlowingWater
        ) {
            self.out_of_control_ticks
                .store(self.out_of_control_ticks.load() + 1.0);
        } else {
            self.out_of_control_ticks.store(0.0);
        }
        if self.out_of_control_ticks.load() >= OUT_OF_CONTROL_LIMIT && entity.has_passengers() {
            self.eject_passengers();
        }

        self.last_yd.store(entity.velocity.load().y);

        if Self::is_driven_by_player(caller) {
            entity.velocity.store(Vector3::default());
        } else {
            let paddling = self.left_paddle_moving.load(Ordering::Relaxed)
                || self.right_paddle_moving.load(Ordering::Relaxed);
            if paddling {
                self.set_paddles(false, false);
            }
            status = self.float_boat(old_status, status);
            self.status.store(status);
            let velocity = entity.velocity.load();
            if velocity.length_squared() > 0.0 {
                entity.move_entity(caller, velocity);
            }
        }

        entity.tick_block_collisions(caller);
        self.tick_bubble_column();

        let y = entity.pos.load().y;
        let last_y = self.last_y.load();
        self.last_y.store(y);
        if !last_y.is_nan() {
            self.track_fall(y - last_y);
        }

        if !entity.is_removed() {
            self.collide_with_entities(caller);
        }
    }

    fn on_above_bubble_column(&self, drag_down: bool, pos: &BlockPos) {
        self.enter_bubble_column(drag_down);
        crate::block::blocks::bubble_column::send_bubble_column_particles(
            &self.vehicle.entity.world.load(),
            pos,
        );
    }

    fn on_inside_bubble_column(&self, drag_down: bool) {
        self.enter_bubble_column(drag_down);
    }

    fn can_hit(&self) -> bool {
        self.vehicle.entity.is_alive()
    }

    fn is_collidable(&self, _entity: Option<&dyn EntityBase>) -> bool {
        true
    }

    fn max_passengers(&self) -> usize {
        self.max_passengers()
    }

    fn damage_with_context(
        &self,
        _caller: &dyn EntityBase,
        amount: f32,
        _damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        _cause: Option<&dyn EntityBase>,
    ) -> bool {
        let creative = source
            .and_then(EntityBase::get_player)
            .is_some_and(|player| player.gamemode.load() == GameMode::Creative);
        let will_break = self.vehicle.entity.is_alive()
            && (creative || self.vehicle.get_damage() + amount * 10.0 > 40.0);

        let damaged = self.vehicle.damage_with_context(amount, source);

        if will_break && !creative && self.vehicle.entity.is_removed() {
            self.drop_boat_items();
        }

        damaged
    }

    fn interact(&self, player: &Arc<Player>, _item_stack: &mut ItemStack) -> bool {
        let can_add_passenger = self.out_of_control_ticks.load() < OUT_OF_CONTROL_LIMIT
            && !player.get_entity().has_vehicle()
            && self
                .vehicle
                .entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len()
                < self.max_passengers();

        if self.inventory.is_some() && (!can_add_passenger || player.get_entity().is_sneaking()) {
            let _ = self.open_custom_inventory_screen(player);
            return true;
        }

        if player.get_entity().is_sneaking() || !can_add_passenger {
            return false;
        }

        let world = self.vehicle.entity.world.load();
        let Some(vehicle) = world.get_entity_by_id(self.vehicle.entity.entity_id) else {
            return false;
        };

        let Some(passenger) = world.get_player_by_id(player.entity_id()) else {
            return false;
        };

        // TODO: vanilla `Entity.startRiding` also sets the rider's pose to standing and emits
        // `ENTITY_MOUNT`, like the minecart `start_riding`; a picked-up mob drops its leash.
        self.vehicle
            .entity
            .add_passenger(vehicle, passenger as Arc<dyn EntityBase>);

        true
    }

    fn set_paddle_state(&self, left: bool, right: bool) {
        self.set_paddles(left, right);
    }
    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    // TODO: vanilla `AbstractBoat.push` only lets an entity at or below the boat's bottom
    // (another boat: below its top) push it.
    fn is_pushable(&self) -> bool {
        true
    }
}
