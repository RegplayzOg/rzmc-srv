use std::path::PathBuf;
use std::sync::Arc;

use pumpkin_core::world::World;
use pumpkin_data::dimension::Dimension;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_world::generation::get_world_gen;
use pumpkin_world::world_info::FlatLevelGeneratorPreset;

use super::{Call, Table};
use crate::codec::*;
use crate::facade::PumpkinFacade;
use crate::names::{find_world, world_name};

fn dimension_of(environment: &str) -> Option<Dimension> {
    Some(match environment {
        "NORMAL" | "CUSTOM" => Dimension::OVERWORLD,
        "NETHER" => Dimension::THE_NETHER,
        "THE_END" => Dimension::THE_END,
        _ => return None,
    })
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && !name.contains("..") && !name.starts_with('/') && !name.contains(':')
}

fn create(f: &PumpkinFacade, a: &[String]) -> Option<String> {
    let name = a.first()?.clone();
    if find_world(&f.server, &name).is_some() {
        return Some(name);
    }
    if !safe_name(&name) {
        return Some("false".to_string());
    }
    let dimension = dimension_of(a.get(1)?)?;
    let main = f.server.basic_config.default_level_name.clone();
    let requested: i64 = a.get(2)?.parse().ok()?;
    let folder = if name == format!("{main}_nether") || name == format!("{main}_the_end") { main.clone() } else { name.clone() };
    let world_path = f.server.basic_config.get_world_path();
    let fresh = folder != main && !world_path.join(&folder).join("level.dat").exists();
    let seed = fresh.then_some(requested);
    if a.get(7).is_some_and(|g| !g.is_empty()) || a.get(8).is_some_and(|g| !g.is_empty()) {
        tracing::warn!("World '{name}': custom ChunkGenerator and BiomeProvider are not supported, using vanilla generation");
    }
    let created = if a.get(3)?.as_str() == "FLAT" && dimension.minecraft_name == Dimension::OVERWORLD.minecraft_name {
        f.server.create_world_with_generator(folder, dimension.clone(), seed, |default| {
            let settings = FlatLevelGeneratorPreset::from_name("classic_flat").ok_or("missing flat preset")?.settings;
            let layers = settings.to_flat_layers();
            let biome = settings.biome;
            Ok(Arc::from(get_world_gen(pumpkin_util::world_seed::Seed(default.seed()), dimension.clone(), true, layers, biome)))
        })
    } else {
        f.server.try_create_world_with_seed(folder, dimension, seed)
    };
    match created {
        Ok(world) => Some(world_name(&world)),
        Err(e) => {
            tracing::warn!("Could not create world '{name}': {e}");
            Some("false".to_string())
        }
    }
}

fn unload(f: &PumpkinFacade, a: &[String]) -> Option<String> {
    let world = find_world(&f.server, a.first()?)?;
    let target = if world.dimension.minecraft_name == Dimension::OVERWORLD.minecraft_name {
        world.level.level_folder.root_folder.to_string_lossy().into_owned()
    } else {
        world_name(&world)
    };
    let main = f.server.basic_config.default_level_name.clone();
    let target = if target == format!("{main}_nether") || target == format!("{main}_the_end") {
        world.dimension.minecraft_name.to_string()
    } else {
        target
    };
    let short = world.get_world_name().to_string();
    let lookup = if f.server.get_world_by_name(&target).is_some() { target } else { short };
    drop(world);
    match f.run(f.server.unload_world(&lookup)) {
        Ok(()) => Some("true".to_string()),
        Err(e) => {
            tracing::warn!("{e}");
            Some("false".to_string())
        }
    }
}

fn folder_of(world: &Arc<World>) -> PathBuf {
    let path = world.level.level_folder.root_folder.clone();
    std::path::absolute(&path).unwrap_or(path)
}

fn world_arg(f: &PumpkinFacade, a: &[String]) -> Option<Arc<World>> {
    find_world(&f.server, a.first()?)
}

fn chunk_arg(a: &[String]) -> Option<Vector2<i32>> {
    Some(Vector2::new(a.get(1)?.parse().ok()?, a.get(2)?.parse().ok()?))
}

static TICKETS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(String, i32, i32), std::collections::HashSet<String>>>> =
    std::sync::LazyLock::new(Default::default);

fn set_forced(world: &Arc<World>, pos: Vector2<i32>, forced: bool) {
    {
        let mut set = world.forced_chunks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut loading = world.level.chunk_loading.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if forced {
            if set.insert(pos) {
                loading.add_force_ticket(pos);
            }
        } else if set.remove(&pos) {
            loading.remove_force_ticket(pos);
        }
        loading.send_change();
    }
    world.update_active_chunks();
}

fn ticket(f: &PumpkinFacade, a: &[String]) -> Option<String> {
    let world = world_arg(f, a)?;
    let pos = chunk_arg(a)?;
    let plugin = a.get(3)?.clone();
    let add = a.get(4)?.as_str() == "add";
    let key = (world_name(&world), pos.x, pos.y);
    let change = {
        let mut tickets = TICKETS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let holders = tickets.entry(key.clone()).or_default();
        let was_empty = holders.is_empty();
        if add {
            holders.insert(plugin);
        } else {
            holders.remove(&plugin);
        }
        let now_empty = holders.is_empty();
        if now_empty {
            tickets.remove(&key);
        }
        (was_empty != now_empty).then_some(add)
    };
    if let Some(add) = change {
        {
            let mut loading = world.level.chunk_loading.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if add {
                loading.add_force_ticket(pos);
            } else {
                loading.remove_force_ticket(pos);
            }
            loading.send_change();
        }
        world.update_active_chunks();
    }
    ret_unit()
}

fn chunk_list(chunks: impl Iterator<Item = Vector2<i32>>) -> String {
    chunks.map(|c| format!("{}:{}", c.x, c.y)).collect::<Vec<_>>().join(",")
}

fn set_spawn(f: &PumpkinFacade, c: &Call) -> Option<String> {
    let world = f.world(c.owner(0))?;
    let (pos, yaw) = match location(c.arg(0)) {
        Some(l) => ((l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32), Some(l.yaw)),
        None => ((int(c.arg(0))?, int(c.arg(1))?, int(c.arg(2))?), float(c.arg(3))),
    };
    let mut info = (**world.level_info.load()).clone();
    info.spawn_dimension = world.dimension.minecraft_name.to_string();
    (info.spawn_x, info.spawn_y, info.spawn_z) = pos;
    if let Some(yaw) = yaw {
        info.spawn_yaw = yaw;
    }
    world.level_info.store(Arc::new(info));
    if let Err(e) = f.server.save_world_info() {
        tracing::warn!("Could not save world spawn: {e}");
    }
    ret_bool(true)
}

pub fn register(t: &mut Table) {
    t.named("world.create", create);
    t.named("world.unload", unload);
    t.named("world.folder", |f, a| Some(folder_of(&world_arg(f, a)?).to_string_lossy().into_owned()));
    t.named("world.loaded_chunks", |f, a| {
        let world = world_arg(f, a)?;
        Some(chunk_list(world.level.loaded_chunks.iter().map(|e| *e.key())))
    });
    t.named("world.forced_chunks", |f, a| {
        let world = world_arg(f, a)?;
        let set = world.forced_chunks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(chunk_list(set.iter().copied()))
    });
    t.named("chunk.force", |f, a| {
        let world = world_arg(f, a)?;
        set_forced(&world, chunk_arg(a)?, a.get(3)?.as_str() == "true");
        ret_unit()
    });
    t.named("chunk.forced", |f, a| {
        let world = world_arg(f, a)?;
        let pos = chunk_arg(a)?;
        let set = world.forced_chunks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(set.contains(&pos).to_string())
    });
    t.named("chunk.ticket", ticket);
    t.named("chunk.unload", |f, a| {
        let world = world_arg(f, a)?;
        let pos = chunk_arg(a)?;
        let held = world.forced_chunks.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&pos)
            || TICKETS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&(world_name(&world), pos.x, pos.y));
        Some((!held).to_string())
    });
    t.call("world", "setSpawnLocation", set_spawn);
}

#[cfg(test)]
mod tests {
    use super::{dimension_of, safe_name};

    #[test]
    fn environment_and_name_checks() {
        assert_eq!(dimension_of("NETHER").map(|d| d.minecraft_name), Some("minecraft:the_nether"));
        assert!(dimension_of("MOON").is_none());
        assert!(safe_name("arena"));
        assert!(!safe_name("../arena"));
        assert!(!safe_name(""));
    }
}
