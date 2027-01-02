use std::sync::Arc;

use pumpkin_data::{
    Block, BlockDirection, BlockId, BlockStateId,
    block_properties::{
        GlowLichenLikeProperties, SculkSensorLikeProperties, SculkShriekerLikeProperties,
    },
    fluid::Fluid,
    sound::{Sound, SoundCategory},
    tag::{self, Taggable},
    world::WorldEvent,
};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::world::BlockFlags;
use rand::{Rng, RngExt, seq::SliceRandom};

use crate::world::World;

pub const MAX_CURSORS: usize = 32;
pub const MAX_CHARGE: i32 = 1000;
const GROWTH_SPAWN_COST: i32 = 1;
const NO_GROWTH_RADIUS: i32 = 4;
const ADDITIONAL_DECAY_RATE: i32 = 10;

#[derive(Clone, Debug)]
pub struct ChargeCursor {
    pub pos: BlockPos,
    pub charge: i32,
    decay_delay: i32,
    update_delay: i32,
    facings: Option<Vec<BlockDirection>>,
}

#[derive(Default)]
pub struct SculkSpreader {
    pub cursors: Vec<ChargeCursor>,
}

const fn direction_bit(direction: BlockDirection) -> i32 {
    match direction {
        BlockDirection::Down => 1,
        BlockDirection::Up => 2,
        BlockDirection::North => 4,
        BlockDirection::South => 8,
        BlockDirection::West => 16,
        BlockDirection::East => 32,
    }
}

fn step(pos: &BlockPos, direction: BlockDirection) -> BlockPos {
    pos.offset(direction.to_offset())
}

fn is_air_or_water(world: &World, pos: &BlockPos) -> bool {
    let id = world.get_block_state_id(pos);
    let block = Block::from_state_id(id);
    block.id == BlockId::AIR
        || block.id == BlockId::CAVE_AIR
        || block.id == BlockId::VOID_AIR
        || block.id == BlockId::WATER
}

fn is_water_source(world: &World, pos: &BlockPos) -> bool {
    let (fluid, state) = world.get_fluid_and_fluid_state(pos);
    fluid.id == Fluid::WATER.id && state.is_source
}

fn can_attach(world: &World, pos: &BlockPos, direction: BlockDirection) -> bool {
    world
        .get_block_state(&step(pos, direction))
        .is_side_solid(direction.opposite())
}

fn vein_faces(state_id: BlockStateId) -> Vec<BlockDirection> {
    let props = GlowLichenLikeProperties::from_state_id(state_id);
    let mut faces = Vec::new();
    for (present, direction) in [
        (props.down, BlockDirection::Down),
        (props.up, BlockDirection::Up),
        (props.north, BlockDirection::North),
        (props.south, BlockDirection::South),
        (props.west, BlockDirection::West),
        (props.east, BlockDirection::East),
    ] {
        if present {
            faces.push(direction);
        }
    }
    faces
}

const fn set_face(props: &mut GlowLichenLikeProperties, direction: BlockDirection, value: bool) {
    match direction {
        BlockDirection::Down => props.down = value,
        BlockDirection::Up => props.up = value,
        BlockDirection::North => props.north = value,
        BlockDirection::South => props.south = value,
        BlockDirection::West => props.west = value,
        BlockDirection::East => props.east = value,
    }
}

fn is_vein(id: BlockStateId) -> bool {
    Block::from_state_id(id).id == BlockId::SCULK_VEIN
}

fn is_sculk_like(id: BlockStateId) -> bool {
    let block = Block::from_state_id(id);
    block.id == BlockId::SCULK || block.id == BlockId::SCULK_VEIN
}

fn place_vein(world: &Arc<World>, pos: &BlockPos, directions: &[BlockDirection]) -> bool {
    if !is_air_or_water(world, pos) {
        return false;
    }
    let mut props = GlowLichenLikeProperties::default(&Block::SCULK_VEIN);
    let mut any = false;
    for direction in directions {
        if can_attach(world, pos, *direction) {
            set_face(&mut props, *direction, true);
            any = true;
        }
    }
    if !any {
        return false;
    }
    props.waterlogged = is_water_source(world, pos);
    world.set_block_state(
        pos,
        props.to_state_id(&Block::SCULK_VEIN),
        BlockFlags::NOTIFY_ALL,
    );
    true
}

fn add_vein_faces(world: &Arc<World>, pos: &BlockPos, directions: &[BlockDirection]) -> bool {
    let id = world.get_block_state_id(pos);
    let mut props = GlowLichenLikeProperties::from_state_id(id);
    let existing = vein_faces(id);
    let mut changed = false;
    for direction in directions {
        if !existing.contains(direction) && can_attach(world, pos, *direction) {
            set_face(&mut props, *direction, true);
            changed = true;
        }
    }
    if changed {
        world.set_block_state(
            pos,
            props.to_state_id(&Block::SCULK_VEIN),
            BlockFlags::NOTIFY_ALL,
        );
    }
    changed
}

fn spread_vein_all(world: &Arc<World>, pos: &BlockPos) -> bool {
    let id = world.get_block_state_id(pos);
    let faces = vein_faces(id);
    let mut changed = add_vein_faces(world, pos, &BlockDirection::all());
    for face in &faces {
        for edge in BlockDirection::all() {
            if edge == *face || edge == face.opposite() {
                continue;
            }
            let target = step(pos, edge);
            let target_id = world.get_block_state_id(&target);
            if is_vein(target_id) {
                changed |= add_vein_faces(world, &target, &[*face]);
            } else if is_air_or_water(world, &target) {
                changed |= place_vein(world, &target, &[*face]);
            }
        }
    }
    changed
}

fn attempt_spread_vein(
    world: &Arc<World>,
    pos: &BlockPos,
    id: BlockStateId,
    facings: Option<&[BlockDirection]>,
) -> bool {
    let block = Block::from_state_id(id);
    if block.id == BlockId::SCULK_VEIN {
        return spread_vein_all(world, pos);
    }
    if block.id == BlockId::SCULK {
        return false;
    }
    match facings {
        None => place_vein(world, pos, &BlockDirection::all()),
        Some(faces) if !faces.is_empty() => place_vein(world, pos, faces),
        Some(_) => false,
    }
}

fn has_substrate_access(world: &World, id: BlockStateId, pos: &BlockPos) -> bool {
    if !is_vein(id) {
        return false;
    }
    vein_faces(id).into_iter().any(|face| {
        world
            .get_block(&step(pos, face))
            .has_tag(&tag::Block::MINECRAFT_SCULK_REPLACEABLE)
    })
}

fn discharge_vein(world: &Arc<World>, pos: &BlockPos, id: BlockStateId) {
    if !is_vein(id) {
        return;
    }
    let mut props = GlowLichenLikeProperties::from_state_id(id);
    let mut faces_left = false;
    for face in vein_faces(id) {
        if world.get_block(&step(pos, face)).id == BlockId::SCULK {
            set_face(&mut props, face, false);
        } else {
            faces_left = true;
        }
    }
    let new_state = if faces_left {
        props.to_state_id(&Block::SCULK_VEIN)
    } else if props.waterlogged {
        Block::WATER.default_state.id
    } else {
        Block::AIR.default_state.id
    };
    world.set_block_state(pos, new_state, BlockFlags::NOTIFY_ALL);
}

fn attempt_place_sculk(world: &Arc<World>, pos: &BlockPos, id: BlockStateId) -> bool {
    let mut faces = vein_faces(id);
    faces.shuffle(&mut rand::rng());
    for face in faces {
        let target = step(pos, face);
        if !world
            .get_block(&target)
            .has_tag(&tag::Block::MINECRAFT_SCULK_REPLACEABLE)
        {
            continue;
        }
        world.set_block_state(
            &target,
            Block::SCULK.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        world.play_sound_fine(
            Sound::BlockSculkSpread,
            SoundCategory::Blocks,
            &target.to_centered_f64(),
            1.0,
            1.0,
        );
        spread_vein_all(world, &target);
        let opposite = face.opposite();
        for direction in BlockDirection::all() {
            if direction == opposite {
                continue;
            }
            let neighbour = step(&target, direction);
            let neighbour_id = world.get_block_state_id(&neighbour);
            if is_vein(neighbour_id) {
                discharge_vein(world, &neighbour, neighbour_id);
            }
        }
        return true;
    }
    false
}

fn can_place_growth(world: &World, pos: &BlockPos) -> bool {
    let above = pos.up();
    let above_id = world.get_block_state_id(&above);
    let above_block = Block::from_state_id(above_id);
    let open = above_block.id == BlockId::AIR
        || above_block.id == BlockId::CAVE_AIR
        || above_block.id == BlockId::VOID_AIR
        || (above_block.id == BlockId::WATER && is_water_source(world, &above));
    if !open {
        return false;
    }
    let mut nearby = 0;
    for dx in -NO_GROWTH_RADIUS..=NO_GROWTH_RADIUS {
        for dy in 0..=2 {
            for dz in -NO_GROWTH_RADIUS..=NO_GROWTH_RADIUS {
                let block = world.get_block(&pos.offset(Vector3::new(dx, dy, dz)));
                if block.id == BlockId::SCULK_SENSOR || block.id == BlockId::SCULK_SHRIEKER {
                    nearby += 1;
                    if nearby > 2 {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn growth_state(world: &World, pos: &BlockPos, rng: &mut impl Rng) -> BlockStateId {
    let waterlogged = is_water_source(world, pos);
    if rng.random_range(0..11) == 0 {
        let mut props = SculkShriekerLikeProperties::default(&Block::SCULK_SHRIEKER);
        props.can_summon = true;
        props.waterlogged = waterlogged;
        props.to_state_id(&Block::SCULK_SHRIEKER)
    } else {
        let mut props = SculkSensorLikeProperties::default(&Block::SCULK_SENSOR);
        props.waterlogged = waterlogged;
        props.to_state_id(&Block::SCULK_SENSOR)
    }
}

fn decay_penalty(cursor: &BlockPos, origin: &BlockPos, charge: i32) -> i32 {
    let radius = NO_GROWTH_RADIUS as f32;
    let distance = (cursor.squared_distance(origin) as f32).sqrt() - radius;
    let range = (24.0 - radius) * (24.0 - radius);
    let ratio = (distance * distance / range).min(1.0);
    ((charge as f32 * ratio * 0.5) as i32).max(1)
}

fn use_sculk_charge(
    world: &Arc<World>,
    cursor: &ChargeCursor,
    origin: &BlockPos,
    rng: &mut impl Rng,
) -> i32 {
    let charge = cursor.charge;
    if charge == 0 {
        return charge;
    }
    let near = cursor.pos.squared_distance(origin) < NO_GROWTH_RADIUS * NO_GROWTH_RADIUS;
    if !near && can_place_growth(world, &cursor.pos) {
        if rng.random_range(0..GROWTH_SPAWN_COST) < charge {
            let above = cursor.pos.up();
            let state = growth_state(world, &above, rng);
            world.set_block_state(&above, state, BlockFlags::NOTIFY_ALL);
            let sound = if Block::from_state_id(state).id == BlockId::SCULK_SHRIEKER {
                Sound::BlockSculkShriekerPlace
            } else {
                Sound::BlockSculkSensorPlace
            };
            world.play_sound_fine(
                sound,
                SoundCategory::Blocks,
                &cursor.pos.to_centered_f64(),
                1.0,
                1.0,
            );
        }
        return (charge - GROWTH_SPAWN_COST).max(0);
    }
    if rng.random_range(0..ADDITIONAL_DECAY_RATE) != 0 {
        charge
    } else if near {
        charge - 1
    } else {
        charge - decay_penalty(&cursor.pos, origin, charge)
    }
}

fn is_unobstructed(world: &World, pos: &BlockPos, direction: BlockDirection) -> bool {
    !world
        .get_block_state(&step(pos, direction))
        .is_side_solid(direction.opposite())
}

fn movement_unobstructed(world: &World, from: &BlockPos, to: &BlockPos) -> bool {
    let dx = to.0.x - from.0.x;
    let dy = to.0.y - from.0.y;
    let dz = to.0.z - from.0.z;
    if dx.abs() + dy.abs() + dz.abs() == 1 {
        return true;
    }
    let dir_x = if dx < 0 {
        BlockDirection::West
    } else {
        BlockDirection::East
    };
    let dir_y = if dy < 0 {
        BlockDirection::Down
    } else {
        BlockDirection::Up
    };
    let dir_z = if dz < 0 {
        BlockDirection::North
    } else {
        BlockDirection::South
    };
    if dx == 0 {
        is_unobstructed(world, from, dir_y) || is_unobstructed(world, from, dir_z)
    } else if dy == 0 {
        is_unobstructed(world, from, dir_x) || is_unobstructed(world, from, dir_z)
    } else {
        is_unobstructed(world, from, dir_x) || is_unobstructed(world, from, dir_y)
    }
}

fn neighbour_offsets() -> Vec<Vector3<i32>> {
    let mut offsets = Vec::with_capacity(18);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let non_zero = i32::from(dx != 0) + i32::from(dy != 0) + i32::from(dz != 0);
                if non_zero == 1 || non_zero == 2 {
                    offsets.push(Vector3::new(dx, dy, dz));
                }
            }
        }
    }
    offsets
}

impl ChargeCursor {
    #[must_use]
    pub const fn new(pos: BlockPos, charge: i32) -> Self {
        Self {
            pos,
            charge,
            decay_delay: 1,
            update_delay: 1,
            facings: None,
        }
    }

    fn next_position(&self, world: &World, rng: &mut impl Rng) -> Option<BlockPos> {
        let mut offsets = neighbour_offsets();
        offsets.shuffle(rng);
        let mut best = None;
        for offset in offsets {
            let candidate = self.pos.offset(offset);
            let Some(id) = world.get_block_state_id_if_loaded(&candidate) else {
                continue;
            };
            if is_sculk_like(id) && movement_unobstructed(world, &self.pos, &candidate) {
                best = Some(candidate);
                if has_substrate_access(world, id, &candidate) {
                    break;
                }
            }
        }
        best
    }

    fn update(&mut self, world: &Arc<World>, origin: &BlockPos, rng: &mut impl Rng) {
        if self.charge <= 0 {
            return;
        }
        let Some(mut state_id) = world.get_block_state_id_if_loaded(&self.pos) else {
            return;
        };
        if self.update_delay > 0 {
            self.update_delay -= 1;
            return;
        }
        if attempt_spread_vein(world, &self.pos, state_id, self.facings.as_deref()) {
            state_id = world.get_block_state_id(&self.pos);
            world.play_sound_fine(
                Sound::BlockSculkSpread,
                SoundCategory::Blocks,
                &self.pos.to_centered_f64(),
                1.0,
                1.0,
            );
        }
        let block = Block::from_state_id(state_id);
        let charge = if block.id == BlockId::SCULK {
            use_sculk_charge(world, self, origin, rng)
        } else if block.id == BlockId::SCULK_VEIN {
            if attempt_place_sculk(world, &self.pos, state_id) {
                self.charge - 1
            } else {
                self.charge / 2
            }
        } else {
            self.charge
        };
        self.charge = charge;
        if charge <= 0 {
            discharge_vein(world, &self.pos, state_id);
            return;
        }
        if let Some(next) = self.next_position(world, rng) {
            discharge_vein(world, &self.pos, state_id);
            self.pos = next;
            let next_id = world.get_block_state_id(&next);
            self.facings = Some(if is_vein(next_id) {
                vein_faces(next_id)
            } else {
                Vec::new()
            });
        } else {
            if block.id != BlockId::SCULK && block.id != BlockId::SCULK_VEIN {
                self.charge -= 1;
            }
            self.facings = Some(if is_vein(state_id) {
                vein_faces(state_id)
            } else {
                Vec::new()
            });
        }
        self.decay_delay = (self.decay_delay - 1).max(0);
        self.update_delay = 1;
    }

    fn particle_data(&self) -> i32 {
        let mask = self.facings.as_ref().map_or(0, |faces| {
            faces.iter().fold(0, |m, d| m | direction_bit(*d))
        });
        (self.charge << 6) | mask
    }
}

impl SculkSpreader {
    pub fn add_cursors(&mut self, pos: BlockPos, mut charge: i32) {
        while charge > 0 {
            let part = charge.min(MAX_CHARGE);
            if self.cursors.len() < MAX_CURSORS {
                self.cursors.push(ChargeCursor::new(pos, part));
            }
            charge -= part;
        }
    }

    pub fn update(&mut self, world: &Arc<World>, origin: &BlockPos) {
        if self.cursors.is_empty() {
            return;
        }
        let mut rng = rand::rng();
        let mut merged: Vec<ChargeCursor> = Vec::with_capacity(self.cursors.len());
        for mut cursor in std::mem::take(&mut self.cursors) {
            cursor.update(world, origin, &mut rng);
            if cursor.charge <= 0 {
                world.sync_world_event(WorldEvent::ParticlesSculkCharge, cursor.pos, 0);
                continue;
            }
            world.sync_world_event(
                WorldEvent::ParticlesSculkCharge,
                cursor.pos,
                cursor.particle_data(),
            );
            if let Some(existing) = merged.iter_mut().find(|e| e.pos == cursor.pos) {
                existing.charge = (existing.charge + cursor.charge).min(MAX_CHARGE);
                existing.decay_delay = existing.decay_delay.min(cursor.decay_delay);
            } else if merged.len() < MAX_CURSORS {
                merged.push(cursor);
            }
        }
        self.cursors = merged;
    }

    pub fn write_nbt(&self, nbt: &mut NbtCompound) {
        let list = self
            .cursors
            .iter()
            .map(|cursor| {
                let mut tag = NbtCompound::new();
                tag.put(
                    "pos",
                    NbtTag::IntArray(vec![cursor.pos.0.x, cursor.pos.0.y, cursor.pos.0.z]),
                );
                tag.put_int("charge", cursor.charge);
                tag.put_int("decay_delay", cursor.decay_delay);
                tag.put_int("update_delay", cursor.update_delay);
                NbtTag::Compound(tag)
            })
            .collect();
        nbt.put_list("cursors", list);
    }

    pub fn read_nbt(&mut self, nbt: &NbtCompound) {
        self.cursors.clear();
        let Some(list) = nbt.get_list("cursors") else {
            return;
        };
        for entry in list {
            let NbtTag::Compound(tag) = entry else {
                continue;
            };
            let Some(&[x, y, z]) = tag
                .get_int_array("pos")
                .and_then(|a| a.get(..3))
                .map(|a| <&[i32; 3]>::try_from(a).ok())
                .flatten()
            else {
                continue;
            };
            let charge = tag.get_int("charge").unwrap_or(0);
            if charge <= 0 || self.cursors.len() >= MAX_CURSORS {
                continue;
            }
            let mut cursor = ChargeCursor::new(BlockPos::new(x, y, z), charge.min(MAX_CHARGE));
            cursor.decay_delay = tag.get_int("decay_delay").unwrap_or(1);
            cursor.update_delay = tag.get_int("update_delay").unwrap_or(1);
            self.cursors.push(cursor);
        }
    }
}
