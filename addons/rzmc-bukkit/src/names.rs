use std::sync::Arc;

use pumpkin_core::server::Server;
use pumpkin_core::world::World;

pub fn compose(folder: &str, dimension: &str, shares_overworld: bool) -> String {
    match dimension {
        "minecraft:the_nether" if shares_overworld => format!("{folder}_nether"),
        "minecraft:the_end" if shares_overworld => format!("{folder}_the_end"),
        _ => folder.to_string(),
    }
}

pub fn world_name(world: &World) -> String {
    let dimension = world.dimension.minecraft_name;
    let shares = dimension != "minecraft:overworld"
        && world.server.upgrade().is_some_and(|server| {
            server.worlds.load().iter().any(|other| {
                other.dimension.minecraft_name == "minecraft:overworld" && other.level.level_folder.root_folder == world.level.level_folder.root_folder
            })
        });
    compose(world.get_world_name(), dimension, shares)
}

pub fn find_world(server: &Server, name: &str) -> Option<Arc<World>> {
    let worlds = server.worlds.load();
    if name.is_empty() {
        return worlds.first().cloned();
    }
    worlds.iter().find(|w| world_name(w) == name).cloned()
}

#[cfg(test)]
mod tests {
    use super::compose;

    #[test]
    fn sibling_dimensions_get_bukkit_suffixes() {
        assert_eq!(compose("world", "minecraft:overworld", false), "world");
        assert_eq!(compose("world", "minecraft:the_nether", true), "world_nether");
        assert_eq!(compose("world", "minecraft:the_end", true), "world_the_end");
        assert_eq!(compose("hell", "minecraft:the_nether", false), "hell");
    }
}
