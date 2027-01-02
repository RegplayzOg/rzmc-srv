use std::future::Future;
use std::sync::Arc;

use pumpkin_core::command::CommandSender;
use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::player::Player;
use pumpkin_core::server::Server;
use pumpkin_core::world::World;
use pumpkin_data::Block;
use pumpkin_data::block_properties::Property;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use uuid::Uuid;
use rzmc_plugin_host::{CommandSpec, EntityInfo, ItemData, Location, LogLevel, MessageSlot, Sender, ServerFacade, ServerInt, ServerString};

use crate::commands;

static KNOWN: std::sync::Mutex<Option<std::collections::HashMap<Uuid, String>>> = std::sync::Mutex::new(None);

pub fn remember(id: Uuid, name: &str) {
    if let Ok(mut g) = KNOWN.lock() {
        g.get_or_insert_with(std::collections::HashMap::new).insert(id, name.to_string());
    }
}

fn remembered(id: Uuid) -> Option<String> {
    KNOWN.lock().ok()?.as_ref()?.get(&id).cloned()
}

pub struct PumpkinFacade {
    pub server: Arc<Server>,
}

pub fn component(json: &str) -> TextComponent {
    serde_json::from_str::<TextComponent>(json).unwrap_or_else(|_| TextComponent::text(json.to_string()))
}

pub fn component_json(c: &TextComponent) -> String {
    serde_json::to_string(c).unwrap_or_else(|_| "\"\"".to_string())
}

impl PumpkinFacade {
    pub fn new(server: Arc<Server>) -> Self {
        Self { server }
    }

    pub fn run<F: Future>(&self, fut: F) -> F::Output {
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| self.server.runtime.block_on(fut))
        } else {
            self.server.runtime.block_on(fut)
        }
    }

    pub fn player(&self, id: Uuid) -> Option<Arc<Player>> {
        self.server.get_player_by_uuid(id)
    }

    pub fn world(&self, name: &str) -> Option<Arc<World>> {
        crate::names::find_world(&self.server, name)
    }

    pub fn console_command(&self, line: &str) {
        let source = CommandSender::Console.into_source(&self.server);
        self.server.command_dispatcher.load().handle_command(&source, line);
    }
}


pub fn game_mode_index(mode: GameMode) -> i32 {
    match mode {
        GameMode::Survival => 0,
        GameMode::Creative => 1,
        GameMode::Adventure => 2,
        GameMode::Spectator => 3,
    }
}

fn game_mode_from(index: i32) -> GameMode {
    match index {
        1 => GameMode::Creative,
        2 => GameMode::Adventure,
        3 => GameMode::Spectator,
        _ => GameMode::Survival,
    }
}

pub fn host_permission(level: u8, permission: &str) -> bool {
    if matches!(
        permission,
        "minecraft.command.help" | "minecraft.command.list" | "minecraft.command.me" | "minecraft.command.msg" | "minecraft.command.tell" | "minecraft.command.w" | "minecraft.command.teammsg" | "minecraft.command.tm" | "minecraft.command.trigger" | "minecraft.command.random" | "minecraft.command.place" | "minecraft.command.seed" | "bukkit.command.help" | "bukkit.command.plugins" | "bukkit.command.version" | "bukkit.broadcast.user"
    ) {
        return true;
    }
    if permission.starts_with("minecraft.command.") || permission.starts_with("bukkit.") || permission.starts_with("minecraft.") {
        return level >= 2;
    }
    level >= 4 && permission.starts_with("op.")
}

fn block_pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos(Vector3::new(x, y, z))
}

fn base_name(block: &Block) -> String {
    format!("minecraft:{}", block.name)
}

impl ServerFacade for PumpkinFacade {
    fn log(&self, level: LogLevel, message: &str) {
        match level {
            LogLevel::Trace => tracing::trace!("{message}"),
            LogLevel::Debug => tracing::debug!("{message}"),
            LogLevel::Info => tracing::info!("{message}"),
            LogLevel::Warn => tracing::warn!("{message}"),
            LogLevel::Error => tracing::error!("{message}"),
        }
    }

    fn server_string(&self, key: ServerString) -> String {
        let java = &self.server.advanced_config.networking.java;
        match key {
            ServerString::Name => "Pumpkin".to_string(),
            ServerString::MinecraftVersion => pumpkin_data::packet::CURRENT_MC_VERSION.to_string(),
            ServerString::Motd => java.motd.clone(),
            ServerString::Ip => java.address.ip().to_string(),
            ServerString::WorldContainer => ".".to_string(),
            ServerString::MainLevelName => self.server.basic_config.default_level_name.clone(),
        }
    }

    fn server_int(&self, key: ServerInt) -> i32 {
        let java = &self.server.advanced_config.networking.java;
        match key {
            ServerInt::MaxPlayers => java.max_players as i32,
            ServerInt::Port => i32::from(java.address.port()),
            ServerInt::ViewDistance => i32::from(java.view_distance.get()),
            ServerInt::SimulationDistance => i32::from(java.simulation_distance.get()),
            ServerInt::OnlineMode => i32::from(java.online_mode),
            ServerInt::DataVersion => 4900,
            ServerInt::ProtocolVersion => pumpkin_data::packet::CURRENT_MC_VERSION.protocol_version(),
        }
    }

    fn register_command(&self, spec: CommandSpec) {
        commands::register(&self.server, &spec);
    }

    fn unregister_commands(&self, plugin: &str) {
        commands::unregister(&self.server, plugin);
    }

    fn dispatch_vanilla(&self, sender: Sender, line: &str) -> bool {
        let line = line.trim_start_matches('/');
        match sender {
            Sender::Console => {
                self.console_command(line);
                true
            }
            Sender::Player(id) => match self.player(id) {
                Some(p) => {
                    self.server.command_dispatcher.load().handle_command(&p.get_command_source(&self.server), line);
                    true
                }
                None => false,
            },
        }
    }

    fn broadcast(&self, json: &str) {
        let c = component(json);
        tracing::info!("{}", c.clone().to_pretty_console());
        for p in self.server.get_all_players() {
            p.send_system_message(&c);
        }
    }

    fn console_message(&self, json: &str) {
        let c = component(json);
        if crate::commands::rcon_capture(&c.clone().get_text()) {
            return;
        }
        tracing::info!("{}", c.to_pretty_console());
    }

    fn online_players(&self) -> Vec<Uuid> {
        self.server.get_all_players().iter().map(|p| p.gameprofile.id).collect()
    }

    fn player_name(&self, id: Uuid) -> Option<String> {
        self.player(id).map(|p| p.gameprofile.name.clone()).or_else(|| remembered(id))
    }

    fn player_send(&self, id: Uuid, json: &str, slot: MessageSlot) {
        if let Some(p) = self.player(id) {
            p.send_system_message_raw(&component(json), slot == MessageSlot::ActionBar);
        }
    }

    fn player_host_permission(&self, id: Uuid, permission: &str) -> bool {
        let Some(p) = self.player(id) else { return false };
        let node = permission.replacen('.', ":", 1);
        let manager = &self.server.permission_manager;
        if manager.has_permission_set(&id, &node).is_some() || manager.has_registered_permission(&node) {
            return p.has_permission(&self.server, &node);
        }
        host_permission(p.permission_lvl.load() as u8, permission)
    }

    fn player_is_op(&self, id: Uuid) -> bool {
        self.player(id).is_some_and(|p| p.permission_lvl.load() as u8 >= 2)
    }

    fn player_set_op(&self, id: Uuid, op: bool) {
        if let Some(p) = self.player(id) {
            let verb = if op { "op" } else { "deop" };
            self.console_command(&format!("{verb} {}", p.gameprofile.name));
        }
    }

    fn player_location(&self, id: Uuid) -> Option<Location> {
        let p = self.player(id)?;
        let pos = p.position();
        let e = p.get_entity();
        Some(Location { world: crate::names::world_name(&p.world()), x: pos.x, y: pos.y, z: pos.z, yaw: e.yaw.load(), pitch: e.pitch.load() })
    }

    fn player_teleport(&self, id: Uuid, to: &Location) -> bool {
        let Some(p) = self.player(id) else { return false };
        let Some(world) = self.world(&to.world) else { return false };
        let pos = Vector3::new(to.x, to.y, to.z);
        let current = p.world();
        if Arc::ptr_eq(&current, &world) {
            p.teleport(pos, Some(to.yaw), Some(to.pitch), world);
        } else {
            self.run(p.teleport_world(world, pos, Some(to.yaw), Some(to.pitch)));
        }
        true
    }

    fn player_game_mode(&self, id: Uuid) -> i32 {
        self.player(id).map_or(0, |p| game_mode_index(p.gamemode.load()))
    }

    fn player_set_game_mode(&self, id: Uuid, mode: i32) {
        if let Some(p) = self.player(id) {
            p.set_gamemode(game_mode_from(mode));
        }
    }

    fn player_health(&self, id: Uuid) -> f64 {
        self.player(id).map_or(0.0, |p| f64::from(p.living_entity.health.load()))
    }

    fn player_set_health(&self, id: Uuid, health: f64) {
        if let Some(p) = self.player(id) {
            p.set_health(health as f32);
        }
    }

    fn player_food(&self, id: Uuid) -> i32 {
        self.player(id).map_or(0, |p| i32::from(p.hunger_manager.level.load()))
    }

    fn player_kick(&self, id: Uuid, json: &str) {
        if let Some(p) = self.player(id) {
            p.kick(pumpkin_core::net::DisconnectReason::Kicked, &component(json));
        }
    }

    fn player_item(&self, id: Uuid, slot: i32) -> Option<ItemData> {
        let p = self.player(id)?;
        let slot = usize::try_from(slot).ok()?;
        let stack = pumpkin_inventory::Inventory::get_stack(p.inventory().as_ref(), slot);
        if stack.is_empty() {
            return None;
        }
        Some(ItemData { id: format!("minecraft:{}", stack.item.registry_key), count: i32::from(stack.item_count) })
    }

    fn player_set_item(&self, id: Uuid, slot: i32, item: Option<ItemData>) {
        let Some(p) = self.player(id) else { return };
        let Ok(slot) = usize::try_from(slot) else { return };
        let stack = match item {
            Some(i) => Item::from_registry_key(i.id.strip_prefix("minecraft:").unwrap_or(&i.id)).map_or_else(|| ItemStack::EMPTY.clone(), |it| ItemStack::new(u8::try_from(i.count.clamp(1, 99)).unwrap_or(1), it)),
            None => ItemStack::EMPTY.clone(),
        };
        pumpkin_inventory::Inventory::set_stack(p.inventory().as_ref(), slot, stack);
    }

    fn player_held_slot(&self, id: Uuid) -> i32 {
        self.player(id).map_or(0, |p| i32::from(p.inventory().get_selected_slot()))
    }

    fn player_set_held_slot(&self, id: Uuid, slot: i32) {
        if let Some(p) = self.player(id)
            && (0..=8).contains(&slot)
        {
            p.inventory().set_selected_slot(slot as u8);
        }
    }

    fn player_address(&self, id: Uuid) -> Option<String> {
        self.player(id).map(|p| p.get_ip())
    }

    fn world_names(&self) -> Vec<String> {
        self.server.worlds.load().iter().map(|w| crate::names::world_name(&w)).collect()
    }

    fn block_state(&self, world: &str, x: i32, y: i32, z: i32) -> u32 {
        let Some(w) = self.world(world) else { return 0 };
        crate::chunks::load_blocking(self, &w, pumpkin_util::math::vector2::Vector2::new(x >> 4, z >> 4), true);
        u32::from(self.run(w.get_block_state_id_async(&block_pos(x, y, z))).as_u16())
    }

    fn set_block_state(&self, world: &str, x: i32, y: i32, z: i32, state: u32) -> bool {
        let Some(w) = self.world(world) else { return false };
        let Ok(raw) = u16::try_from(state) else { return false };
        let Some(id) = pumpkin_data::BlockStateId::new(raw) else { return false };
        w.set_block_state(&block_pos(x, y, z), id, pumpkin_world::world::BlockFlags::NOTIFY_ALL);
        true
    }

    fn state_name(&self, state: u32) -> String {
        let Ok(raw) = u16::try_from(state) else { return "minecraft:air".to_string() };
        let Some(id) = pumpkin_data::BlockStateId::new(raw) else { return "minecraft:air".to_string() };
        let block = Block::from_state_id(id);
        let base = base_name(block);
        match block.properties(id) {
            Some(props) => {
                let list: Vec<String> = props.to_props().iter().map(|p| format!("{}={}", p.key().to_str(), p.value_str())).collect();
                if list.is_empty() { base } else { format!("{base}[{}]", list.join(",")) }
            }
            None => base,
        }
    }

    fn state_from_name(&self, name: &str) -> Option<u32> {
        let (base, rest) = match name.split_once('[') {
            Some((b, r)) => (b, r.trim_end_matches(']')),
            None => (name, ""),
        };
        let block = Block::from_registry_key(base.strip_prefix("minecraft:").unwrap_or(base))?;
        let props: Vec<Property> = rest.split(',').filter(|p| !p.is_empty()).filter_map(|p| p.split_once('=')).filter_map(|(k, v)| Property::from_str_pair(k, v)).collect();
        if props.is_empty() {
            return Some(u32::from(block.default_state.id.as_u16()));
        }
        Some(u32::from(block.from_properties(&props).to_state_id(block).as_u16()))
    }

    fn default_state(&self, block: &str) -> Option<u32> {
        Block::from_registry_key(block.strip_prefix("minecraft:").unwrap_or(block)).map(|b| u32::from(b.default_state.id.as_u16()))
    }

    fn world_time(&self, world: &str) -> i64 {
        self.world(world).map_or(0, |w| w.level_time.lock().map_or(0, |t| t.time_of_day.rem_euclid(24000)))
    }

    fn set_world_time(&self, world: &str, time: i64) {
        if let Some(w) = self.world(world)
            && let Ok(mut t) = w.level_time.lock()
        {
            t.time_of_day = time;
        }
    }

    fn world_full_time(&self, world: &str) -> i64 {
        self.world(world).map_or(0, |w| w.level_time.lock().map_or(0, |t| t.time_of_day))
    }

    fn world_environment(&self, world: &str) -> i32 {
        match self.world(world).map(|w| w.dimension.minecraft_name) {
            Some("minecraft:the_nether") => 1,
            Some("minecraft:the_end") => 2,
            _ => 0,
        }
    }

    fn world_weather(&self, world: &str) -> i32 {
        self.world(world).map_or(0, |w| {
            w.weather.lock().map_or(0, |wt| {
                if wt.thundering {
                    2
                } else {
                    i32::from(wt.raining)
                }
            })
        })
    }

    fn set_world_weather(&self, _world: &str, weather: i32) {
        let line = match weather {
            1 => "weather rain",
            2 => "weather thunder",
            _ => "weather clear",
        };
        self.console_command(line);
    }

    fn world_height_range(&self, world: &str) -> (i32, i32) {
        self.world(world).map_or((-64, 320), |w| (w.dimension.min_y, w.dimension.min_y + w.dimension.height))
    }

    fn world_sea_level(&self, world: &str) -> i32 {
        self.world(world).map_or(63, |w| w.sea_level)
    }

    fn highest_block_y(&self, world: &str, x: i32, z: i32) -> i32 {
        self.world(world).map_or(-64, |w| {
            crate::chunks::load_blocking(self, &w, pumpkin_util::math::vector2::Vector2::new(x >> 4, z >> 4), true);
            w.get_top_block(pumpkin_util::math::vector2::Vector2::new(x, z))
        })
    }

    fn world_spawn(&self, world: &str) -> Location {
        match self.world(world) {
            Some(w) => {
                let info = w.level_info.load();
                Location { world: crate::names::world_name(&w), x: f64::from(info.spawn_x) + 0.5, y: f64::from(info.spawn_y), z: f64::from(info.spawn_z) + 0.5, yaw: info.spawn_yaw, pitch: info.spawn_pitch }
            }
            None => Location { world: world.to_string(), x: 0.5, y: 80.0, z: 0.5, yaw: 0.0, pitch: 0.0 },
        }
    }

    fn world_players(&self, world: &str) -> Vec<Uuid> {
        self.world(world).map(|w| w.players.load().iter().map(|p| p.gameprofile.id).collect()).unwrap_or_default()
    }

    fn entity_info(&self, id: Uuid) -> Option<EntityInfo> {
        for w in self.server.worlds.load().iter() {
            let found = w.get_player_by_uuid(id).map(|p| p as Arc<dyn pumpkin_core::entity::EntityBase>).or_else(|| w.get_entity_by_uuid(id));
            if let Some(ent) = found {
                let e = ent.get_entity();
                let pos = e.pos.load();
                return Some(EntityInfo { world: crate::names::world_name(&w), type_key: format!("minecraft:{}", e.entity_type.resource_name), x: pos.x, y: pos.y, z: pos.z, yaw: e.yaw.load(), pitch: e.pitch.load(), network_id: e.entity_id });
            }
        }
        None
    }

    fn registry_keys(&self, registry: &str) -> Vec<String> {
        let wanted = match registry {
            "biome" => "worldgen/biome",
            "art" => "painting_variant",
            other => other,
        };
        if matches!(registry, "item_type" | "material") {
            return (0..u16::MAX).map_while(Item::from_id).map(|i| format!("minecraft:{}", i.registry_key)).collect();
        }
        pumpkin_data::registry::REGISTRY_V_26_4
            .iter()
            .find(|r| r.registry_id == wanted || r.registry_id.rsplit('/').next() == Some(wanted))
            .map(|r| r.entries.iter().map(|e| format!("minecraft:{}", e.name)).collect())
            .unwrap_or_default()
    }

    fn op(&self, name: &str, args: &[String]) -> Option<String> {
        crate::ops::dispatch(self, name, args)
    }
}
