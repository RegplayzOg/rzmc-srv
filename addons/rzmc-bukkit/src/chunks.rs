use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pumpkin_core::world::World;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_world::level::{FetchTicket, Level};

use crate::facade::PumpkinFacade;

const HOLD: Duration = Duration::from_secs(1);
const LIMIT: Duration = Duration::from_secs(30);

static HELD: Mutex<Vec<(Instant, FetchTicket)>> = Mutex::new(Vec::new());

pub async fn load(level: Arc<Level>, pos: Vector2<i32>, generate: bool) -> bool {
    if level.loaded_chunks.contains_key(&pos) {
        return true;
    }
    if !generate && !level.is_chunk_generated(pos).await {
        return false;
    }
    let Ok(Some(ticket)) = tokio::time::timeout(LIMIT, level.retain_chunk(pos)).await else { return false };
    HELD.lock().unwrap_or_else(PoisonError::into_inner).push((Instant::now(), ticket));
    true
}

pub fn load_blocking(f: &PumpkinFacade, world: &World, pos: Vector2<i32>, generate: bool) -> bool {
    world.level.loaded_chunks.contains_key(&pos) || f.run(load(world.level.clone(), pos, generate))
}

pub fn release_expired() {
    let expired: Vec<_> = {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let count = held.partition_point(|(at, _)| at.elapsed() >= HOLD);
        held.drain(..count).collect()
    };
    drop(expired);
}

pub fn release_all() {
    let held = std::mem::take(&mut *HELD.lock().unwrap_or_else(PoisonError::into_inner));
    drop(held);
}
