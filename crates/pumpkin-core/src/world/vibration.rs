use std::sync::{Arc, Mutex};

use pumpkin_data::{
    BlockDirection,
    game_event::{GameEvent, PositionSourceType},
    particle::Particle,
    tag::{self, Taggable},
};
use pumpkin_protocol::{codec::var_int::VarInt, java::client::play::CParticle, ser::WritingError};
use pumpkin_util::math::{position::BlockPos, vector2::Vector2, vector3::Vector3};
use uuid::Uuid;

use super::{World, game_event::GameEventContext};
use crate::block::entities::BlockEntity;
use crate::entity::EntityBase;

pub const MAX_REDSTONE_SIGNAL: i32 = 15;
const PARTICLE_SEND_DISTANCE: f64 = 32.0;
const CHUNK_SHIFT: i32 = 4;

#[must_use]
pub const fn vibration_frequency(event: GameEvent) -> u8 {
    match event {
        GameEvent::Step => 1,
        GameEvent::Swim | GameEvent::Flap => 2,
        GameEvent::ProjectileLand | GameEvent::HitGround => 3,
        GameEvent::Splash | GameEvent::ItemInteractFinish => 4,
        GameEvent::ProjectileShoot | GameEvent::InstrumentPlay => 5,
        GameEvent::ElytraGlide | GameEvent::EntityAction | GameEvent::Unequip => 6,
        GameEvent::EntityDismount | GameEvent::Equip => 7,
        GameEvent::EntityInteract | GameEvent::Shear | GameEvent::EntityMount => 8,
        GameEvent::EntityDamage => 9,
        GameEvent::Drink | GameEvent::Eat => 10,
        GameEvent::ContainerClose
        | GameEvent::BlockClose
        | GameEvent::BlockDeactivate
        | GameEvent::BlockDetach => 11,
        GameEvent::ContainerOpen
        | GameEvent::BlockOpen
        | GameEvent::BlockActivate
        | GameEvent::BlockAttach
        | GameEvent::PrimeFuse
        | GameEvent::NoteBlockPlay => 12,
        GameEvent::BlockChange | GameEvent::BlockDestroy | GameEvent::FluidPickup => 13,
        GameEvent::BlockPlace | GameEvent::FluidPlace | GameEvent::EntityPlace => 14,
        GameEvent::EntityDie | GameEvent::Explode | GameEvent::LightningStrike => 15,
        GameEvent::Resonate1 => 1,
        GameEvent::Resonate2 => 2,
        GameEvent::Resonate3 => 3,
        GameEvent::Resonate4 => 4,
        GameEvent::Resonate5 => 5,
        GameEvent::Resonate6 => 6,
        GameEvent::Resonate7 => 7,
        GameEvent::Resonate8 => 8,
        GameEvent::Resonate9 => 9,
        GameEvent::Resonate10 => 10,
        GameEvent::Resonate11 => 11,
        GameEvent::Resonate12 => 12,
        GameEvent::Resonate13 => 13,
        GameEvent::Resonate14 => 14,
        GameEvent::Resonate15 => 15,
        _ => 0,
    }
}

#[must_use]
pub fn redstone_strength_for_distance(distance: f32, range: i32) -> u8 {
    let scaled = (distance / range as f32 * MAX_REDSTONE_SIGNAL as f32).floor() as i32;
    (MAX_REDSTONE_SIGNAL - scaled).clamp(1, MAX_REDSTONE_SIGNAL) as u8
}

#[must_use]
pub fn source_allows_vibration(event: GameEvent, context: &GameEventContext<'_>) -> bool {
    let Some(source) = context.source_entity else {
        return true;
    };
    let ignored_while_sneaking = tag::GameEvent::MINECRAFT_IGNORE_VIBRATIONS_SNEAKING
        .0
        .contains(&event.name());
    !source.is_spectator()
        && (!source.is_stepping_carefully() || !ignored_while_sneaking)
        && !source.dampens_vibrations()
}

#[must_use]
pub fn is_occluded(world: &World, origin: Vector3<f64>, destination: Vector3<f64>) -> bool {
    let from = BlockPos::floored_v(origin).to_centered_f64();
    let to = BlockPos::floored_v(destination).to_centered_f64();
    BlockDirection::all().iter().all(|direction| {
        let nudged_source = from + direction.to_offset().to_f64() * f64::from(1.0e-5f32);
        pumpkin_world::clip::traverse_blocks(nudged_source, to, |pos| {
            world
                .get_block(pos)
                .has_tag(&tag::Block::MINECRAFT_OCCLUDES_VIBRATION_SIGNALS)
                .then_some(())
        })
        .is_some()
    })
}

#[derive(Clone)]
pub struct VibrationInfo {
    pub event: GameEvent,
    pub distance: f32,
    pub pos: Vector3<f64>,
    pub source: Option<Uuid>,
}

#[derive(Default)]
struct ReceiverState {
    current: Option<VibrationInfo>,
    candidate: Option<(VibrationInfo, i64)>,
    delay: i32,
}

#[derive(Default)]
pub struct VibrationReceiver {
    state: Mutex<ReceiverState>,
}

impl VibrationReceiver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ReceiverState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.lock().current.is_some()
    }

    pub fn offer(&self, info: VibrationInfo, time: i64) {
        let mut state = self.lock();
        if state
            .candidate
            .as_ref()
            .is_none_or(|(previous, tick)| *tick == time && info.distance < previous.distance)
        {
            state.candidate = Some((info, time));
        }
    }

    pub fn tick(&self, world: &World, listener: BlockPos) -> Option<VibrationInfo> {
        let mut state = self.lock();
        if state.current.is_none()
            && state
                .candidate
                .as_ref()
                .is_some_and(|(_, time)| *time < world.get_world_age())
            && let Some((info, _)) = state.candidate.take()
        {
            state.delay = info.distance.floor() as i32;
            send_vibration_particle(world, info.pos, listener, state.delay);
            state.current = Some(info);
        }
        state.current.as_ref()?;
        state.delay = (state.delay - 1).max(0);
        if state.delay == 0 {
            return state.current.take();
        }
        None
    }
}

fn block_source_payload(pos: BlockPos, delay: i32) -> Result<Vec<u8>, WritingError> {
    let mut payload = Vec::new();
    VarInt(PositionSourceType::Block.to_id()).encode(&mut payload)?;
    payload.extend_from_slice(&pos.as_long().to_be_bytes());
    VarInt(delay).encode(&mut payload)?;
    Ok(payload)
}

fn send_vibration_particle(world: &World, from: Vector3<f64>, listener: BlockPos, delay: i32) {
    let Ok(payload) = block_source_payload(listener, delay) else {
        return;
    };
    let packet = CParticle::new(
        false,
        false,
        from,
        Vector3::new(0.0, 0.0, 0.0),
        0.0,
        1,
        VarInt(i32::from(Particle::Vibration.to_id())),
        &payload,
    );
    for player in world.players.load().iter() {
        if player.position().squared_distance_to_vec(&from)
            <= PARTICLE_SEND_DISTANCE * PARTICLE_SEND_DISTANCE
        {
            player.try_send_client_packet(&packet);
        }
    }
}

pub trait BlockVibrationListener {
    fn vibration_receiver(&self) -> &VibrationReceiver;

    fn vibration_range(&self) -> i32;

    fn listens_to(&self, event: GameEvent) -> bool;

    fn can_receive_vibration(
        &self,
        world: &World,
        event: GameEvent,
        source_position: Vector3<f64>,
        source: Option<&dyn EntityBase>,
    ) -> bool;

    fn on_receive_vibration(&self, world: &Arc<World>, info: &VibrationInfo);
}

pub fn tick_vibration_listener(
    listener: &dyn BlockVibrationListener,
    world: &Arc<World>,
    position: BlockPos,
) {
    if let Some(info) = listener.vibration_receiver().tick(world, position) {
        listener.on_receive_vibration(world, &info);
    }
}

impl World {
    pub(super) fn dispatch_block_vibrations(
        &self,
        event: GameEvent,
        position: Vector3<f64>,
        context: &GameEventContext<'_>,
    ) {
        let name = event.name();
        if !tag::GameEvent::MINECRAFT_VIBRATIONS.0.contains(&name)
            && !tag::GameEvent::MINECRAFT_SHRIEKER_CAN_LISTEN
                .0
                .contains(&name)
        {
            return;
        }
        let event_radius = event.notification_radius();
        let center = BlockPos::floored_v(position);
        let min_chunk_x = (center.0.x - event_radius) >> CHUNK_SHIFT;
        let max_chunk_x = (center.0.x + event_radius) >> CHUNK_SHIFT;
        let min_chunk_z = (center.0.z - event_radius) >> CHUNK_SHIFT;
        let max_chunk_z = (center.0.z + event_radius) >> CHUNK_SHIFT;
        let mut candidates: Vec<Arc<dyn BlockEntity>> = Vec::new();
        for chunk_x in min_chunk_x..=max_chunk_x {
            for chunk_z in min_chunk_z..=max_chunk_z {
                if let Some(chunk_block_entities) =
                    self.block_entities.get(&Vector2::new(chunk_x, chunk_z))
                {
                    candidates.extend(
                        chunk_block_entities
                            .values()
                            .filter(|block_entity| block_entity.as_vibration_listener().is_some())
                            .cloned(),
                    );
                }
            }
        }
        for block_entity in candidates {
            let Some(listener) = block_entity.as_vibration_listener() else {
                continue;
            };
            let listener_pos = block_entity.get_position();
            let radius = listener.vibration_range().min(event_radius);
            if listener_pos.squared_distance(&center) > radius * radius
                || listener.vibration_receiver().is_busy()
                || !listener.listens_to(event)
                || !source_allows_vibration(event, context)
                || !listener.can_receive_vibration(self, event, position, context.source_entity)
            {
                continue;
            }
            let destination = listener_pos.to_centered_f64();
            if is_occluded(self, position, destination) {
                continue;
            }
            let info = VibrationInfo {
                event,
                distance: (position - destination).length() as f32,
                pos: position,
                source: context
                    .source_entity
                    .map(|source| source.get_entity().entity_uuid),
            };
            listener
                .vibration_receiver()
                .offer(info, self.get_world_age());
        }
    }
}
