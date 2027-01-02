use std::collections::BTreeMap;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn from_i32(v: i32) -> LogLevel {
        match v {
            0 => LogLevel::Trace,
            1 => LogLevel::Debug,
            2 => LogLevel::Info,
            3 => LogLevel::Warn,
            _ => LogLevel::Error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerString {
    Name,
    MinecraftVersion,
    Motd,
    Ip,
    WorldContainer,
    MainLevelName,
}

impl ServerString {
    pub fn from_i32(v: i32) -> Option<ServerString> {
        Some(match v {
            0 => ServerString::Name,
            2 => ServerString::MinecraftVersion,
            3 => ServerString::Motd,
            4 => ServerString::Ip,
            5 => ServerString::WorldContainer,
            6 => ServerString::MainLevelName,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerInt {
    MaxPlayers,
    Port,
    ViewDistance,
    SimulationDistance,
    OnlineMode,
    DataVersion,
    ProtocolVersion,
}

impl ServerInt {
    pub fn from_i32(v: i32) -> Option<ServerInt> {
        Some(match v {
            0 => ServerInt::MaxPlayers,
            1 => ServerInt::Port,
            2 => ServerInt::ViewDistance,
            3 => ServerInt::SimulationDistance,
            5 => ServerInt::OnlineMode,
            6 => ServerInt::DataVersion,
            7 => ServerInt::ProtocolVersion,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageSlot {
    Chat,
    ActionBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    Console,
    Player(Uuid),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityInfo {
    pub world: String,
    pub type_key: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub network_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub name: String,
    pub plugin: String,
    pub description: String,
    pub usage: String,
    pub permission: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemData {
    pub id: String,
    pub count: i32,
}

pub trait ServerFacade: Send + Sync + 'static {
    fn log(&self, level: LogLevel, message: &str);
    fn server_string(&self, key: ServerString) -> String;
    fn server_int(&self, key: ServerInt) -> i32;
    fn register_command(&self, spec: CommandSpec);
    fn unregister_commands(&self, plugin: &str);
    fn dispatch_vanilla(&self, sender: Sender, line: &str) -> bool;
    fn broadcast(&self, json: &str);
    fn console_message(&self, json: &str);

    fn online_players(&self) -> Vec<Uuid>;
    fn player_name(&self, id: Uuid) -> Option<String>;
    fn player_send(&self, id: Uuid, json: &str, slot: MessageSlot);
    fn player_host_permission(&self, id: Uuid, permission: &str) -> bool;
    fn player_is_op(&self, id: Uuid) -> bool;
    fn player_set_op(&self, id: Uuid, op: bool);
    fn player_location(&self, id: Uuid) -> Option<Location>;
    fn player_teleport(&self, id: Uuid, to: &Location) -> bool;
    fn player_game_mode(&self, id: Uuid) -> i32;
    fn player_set_game_mode(&self, id: Uuid, mode: i32);
    fn player_health(&self, id: Uuid) -> f64;
    fn player_set_health(&self, id: Uuid, health: f64);
    fn player_food(&self, id: Uuid) -> i32;
    fn player_kick(&self, id: Uuid, json: &str);
    fn player_item(&self, id: Uuid, slot: i32) -> Option<ItemData>;
    fn player_set_item(&self, id: Uuid, slot: i32, item: Option<ItemData>);
    fn player_held_slot(&self, id: Uuid) -> i32;
    fn player_set_held_slot(&self, id: Uuid, slot: i32);
    fn player_address(&self, id: Uuid) -> Option<String>;

    fn world_names(&self) -> Vec<String>;
    fn block_state(&self, world: &str, x: i32, y: i32, z: i32) -> u32;
    fn set_block_state(&self, world: &str, x: i32, y: i32, z: i32, state: u32) -> bool;
    fn state_name(&self, state: u32) -> String;
    fn state_from_name(&self, name: &str) -> Option<u32>;
    fn default_state(&self, block: &str) -> Option<u32>;
    fn world_time(&self, world: &str) -> i64;
    fn set_world_time(&self, world: &str, time: i64);
    fn world_full_time(&self, world: &str) -> i64;
    fn world_environment(&self, world: &str) -> i32;
    fn world_weather(&self, world: &str) -> i32;
    fn set_world_weather(&self, world: &str, weather: i32);
    fn world_height_range(&self, world: &str) -> (i32, i32);
    fn world_sea_level(&self, world: &str) -> i32;
    fn highest_block_y(&self, world: &str, x: i32, z: i32) -> i32;
    fn world_spawn(&self, world: &str) -> Location;
    fn world_players(&self, world: &str) -> Vec<Uuid>;

    fn entity_info(&self, id: Uuid) -> Option<EntityInfo>;
    fn registry_keys(&self, registry: &str) -> Vec<String>;

    fn op(&self, _name: &str, _args: &[String]) -> Option<String> {
        None
    }
}

#[derive(Default)]
pub struct MockState {
    pub logs: Vec<(LogLevel, String)>,
    pub commands: Vec<CommandSpec>,
    pub broadcasts: Vec<String>,
    pub console: Vec<String>,
    pub player_messages: Vec<(Uuid, String, MessageSlot)>,
    pub blocks: BTreeMap<(String, i32, i32, i32), u32>,
    pub players: Vec<(Uuid, String)>,
    pub vanilla: Vec<(Sender, String)>,
    pub kicks: Vec<(Uuid, String)>,
    pub teleports: Vec<(Uuid, Location)>,
    pub ops: Vec<Uuid>,
    pub time: i64,
    pub block_writes: u64,
    pub op_log: Vec<(String, Vec<String>)>,
    pub kv: BTreeMap<String, String>,
    pub spawned: BTreeMap<Uuid, (String, String, f64, f64, f64)>,
    pub spawn_counter: u128,
    pub created_worlds: Vec<String>,
}

pub const MOCK_STONE: u32 = 1;
pub const MOCK_AIR: u32 = 0;
pub const MOCK_DIRT: u32 = 10;

pub struct MockFacade {
    pub state: Mutex<MockState>,
    pub dir: std::path::PathBuf,
}

impl MockFacade {
    pub fn new(dir: std::path::PathBuf) -> MockFacade {
        let mut st = MockState::default();
        st.players.push((Uuid::from_u128(0x1111), "Alex".to_string()));
        MockFacade { state: Mutex::new(st), dir }
    }

    pub fn logs_text(&self) -> String {
        let st = self.state.lock().unwrap();
        st.logs.iter().map(|(l, m)| format!("{l:?} {m}")).collect::<Vec<_>>().join("\n")
    }

    pub fn alex() -> Uuid {
        Uuid::from_u128(0x1111)
    }

    pub fn set_block(&self, world: &str, x: i32, y: i32, z: i32, state: u32) {
        self.state.lock().unwrap().blocks.insert((world.to_string(), x, y, z), state);
    }
}

fn mock_state_name(state: u32) -> &'static str {
    match state {
        0 => "minecraft:air",
        1 => "minecraft:stone",
        10 => "minecraft:dirt",
        20 => "minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]",
        30 => "minecraft:oak_sign[rotation=0,waterlogged=false]",
        31 => "minecraft:chest[facing=north,type=single,waterlogged=false]",
        _ => "minecraft:air",
    }
}

impl ServerFacade for MockFacade {
    fn log(&self, level: LogLevel, message: &str) {
        self.state.lock().unwrap().logs.push((level, message.to_string()));
    }

    fn server_string(&self, key: ServerString) -> String {
        match key {
            ServerString::Name => "Rzmc".into(),
            ServerString::MinecraftVersion => "26.4.1".into(),
            ServerString::Motd => "A Rzmc Server".into(),
            ServerString::Ip => "".into(),
            ServerString::WorldContainer => self.dir.to_string_lossy().into_owned(),
            ServerString::MainLevelName => "world".into(),
        }
    }

    fn server_int(&self, key: ServerInt) -> i32 {
        match key {
            ServerInt::MaxPlayers => 20,
            ServerInt::Port => 25565,
            ServerInt::ViewDistance => 10,
            ServerInt::SimulationDistance => 10,
            ServerInt::OnlineMode => 1,
            ServerInt::DataVersion => 4900,
            ServerInt::ProtocolVersion => 777,
        }
    }

    fn register_command(&self, spec: CommandSpec) {
        self.state.lock().unwrap().commands.push(spec);
    }

    fn unregister_commands(&self, plugin: &str) {
        self.state.lock().unwrap().commands.retain(|c| c.plugin != plugin);
    }

    fn dispatch_vanilla(&self, sender: Sender, line: &str) -> bool {
        self.state.lock().unwrap().vanilla.push((sender, line.to_string()));
        true
    }

    fn broadcast(&self, json: &str) {
        self.state.lock().unwrap().broadcasts.push(json.to_string());
    }

    fn console_message(&self, json: &str) {
        self.state.lock().unwrap().console.push(json.to_string());
    }

    fn online_players(&self) -> Vec<Uuid> {
        self.state.lock().unwrap().players.iter().map(|p| p.0).collect()
    }

    fn player_name(&self, id: Uuid) -> Option<String> {
        self.state.lock().unwrap().players.iter().find(|p| p.0 == id).map(|p| p.1.clone())
    }

    fn player_send(&self, id: Uuid, json: &str, slot: MessageSlot) {
        self.state.lock().unwrap().player_messages.push((id, json.to_string(), slot));
    }

    fn player_host_permission(&self, id: Uuid, permission: &str) -> bool {
        self.state.lock().unwrap().ops.contains(&id) || permission == "minecraft.command.help"
    }

    fn player_is_op(&self, id: Uuid) -> bool {
        self.state.lock().unwrap().ops.contains(&id)
    }

    fn player_set_op(&self, id: Uuid, op: bool) {
        let mut st = self.state.lock().unwrap();
        st.ops.retain(|o| *o != id);
        if op {
            st.ops.push(id);
        }
    }

    fn player_location(&self, id: Uuid) -> Option<Location> {
        if self.player_name(id).is_some() {
            Some(Location { world: "world".into(), x: 1.5, y: 64.0, z: -2.5, yaw: 90.0, pitch: 10.0 })
        } else {
            None
        }
    }

    fn player_teleport(&self, id: Uuid, to: &Location) -> bool {
        self.state.lock().unwrap().teleports.push((id, to.clone()));
        true
    }

    fn player_game_mode(&self, _id: Uuid) -> i32 {
        0
    }

    fn player_set_game_mode(&self, _id: Uuid, _mode: i32) {}

    fn player_health(&self, _id: Uuid) -> f64 {
        20.0
    }

    fn player_set_health(&self, _id: Uuid, _health: f64) {}

    fn player_food(&self, _id: Uuid) -> i32 {
        20
    }

    fn player_kick(&self, id: Uuid, json: &str) {
        self.state.lock().unwrap().kicks.push((id, json.to_string()));
    }

    fn player_item(&self, _id: Uuid, slot: i32) -> Option<ItemData> {
        if slot == 0 { Some(ItemData { id: "minecraft:diamond".into(), count: 3 }) } else { None }
    }

    fn player_set_item(&self, _id: Uuid, _slot: i32, _item: Option<ItemData>) {}

    fn player_held_slot(&self, _id: Uuid) -> i32 {
        0
    }

    fn player_set_held_slot(&self, _id: Uuid, _slot: i32) {}

    fn player_address(&self, _id: Uuid) -> Option<String> {
        Some("127.0.0.1:50000".into())
    }

    fn world_names(&self) -> Vec<String> {
        let mut v = vec!["world".to_string()];
        v.extend(self.state.lock().unwrap().created_worlds.iter().cloned());
        v
    }

    fn block_state(&self, world: &str, x: i32, y: i32, z: i32) -> u32 {
        let st = self.state.lock().unwrap();
        *st.blocks.get(&(world.to_string(), x, y, z)).unwrap_or(&MOCK_AIR)
    }

    fn set_block_state(&self, world: &str, x: i32, y: i32, z: i32, state: u32) -> bool {
        let mut st = self.state.lock().unwrap();
        st.block_writes += 1;
        st.blocks.insert((world.to_string(), x, y, z), state);
        true
    }

    fn state_name(&self, state: u32) -> String {
        mock_state_name(state).to_string()
    }

    fn state_from_name(&self, name: &str) -> Option<u32> {
        [0u32, 1, 10, 20, 30, 31].into_iter().find(|s| mock_state_name(*s) == name)
    }

    fn default_state(&self, block: &str) -> Option<u32> {
        [0u32, 1, 10, 20, 30, 31].into_iter().find(|s| mock_state_name(*s).split('[').next() == Some(block))
    }

    fn world_time(&self, _world: &str) -> i64 {
        self.state.lock().unwrap().time % 24000
    }

    fn set_world_time(&self, _world: &str, time: i64) {
        self.state.lock().unwrap().time = time;
    }

    fn world_full_time(&self, _world: &str) -> i64 {
        self.state.lock().unwrap().time
    }

    fn world_environment(&self, _world: &str) -> i32 {
        0
    }

    fn world_weather(&self, _world: &str) -> i32 {
        0
    }

    fn set_world_weather(&self, _world: &str, _weather: i32) {}

    fn world_height_range(&self, _world: &str) -> (i32, i32) {
        (-64, 320)
    }

    fn world_sea_level(&self, _world: &str) -> i32 {
        63
    }

    fn highest_block_y(&self, world: &str, x: i32, z: i32) -> i32 {
        let st = self.state.lock().unwrap();
        st.blocks
            .iter()
            .filter(|((w, bx, _, bz), s)| w == world && *bx == x && *bz == z && **s != MOCK_AIR)
            .map(|((_, _, y, _), _)| *y)
            .max()
            .unwrap_or(-64)
    }

    fn world_spawn(&self, world: &str) -> Location {
        Location { world: world.to_string(), x: 0.5, y: 80.0, z: 0.5, yaw: 0.0, pitch: 0.0 }
    }

    fn world_players(&self, _world: &str) -> Vec<Uuid> {
        self.online_players()
    }

    fn entity_info(&self, id: Uuid) -> Option<EntityInfo> {
        if let Some((world, ty, x, y, z)) = self.state.lock().unwrap().spawned.get(&id).cloned() {
            return Some(EntityInfo { world, type_key: ty, x, y, z, yaw: 0.0, pitch: 0.0, network_id: 1000 + (id.as_u128() & 0xffff) as i32 });
        }
        if self.player_name(id).is_some() {
            return Some(EntityInfo { world: "world".into(), type_key: "minecraft:player".into(), x: 1.5, y: 64.0, z: -2.5, yaw: 90.0, pitch: 10.0, network_id: 7 });
        }
        if id.as_u128() == 0x2222 {
            return Some(EntityInfo { world: "world".into(), type_key: "minecraft:zombie".into(), x: 5.0, y: 64.0, z: 5.0, yaw: 0.0, pitch: 0.0, network_id: 42 });
        }
        None
    }

    fn registry_keys(&self, registry: &str) -> Vec<String> {
        if registry == "damage_type" { vec!["minecraft:generic".into(), "minecraft:fall".into()] } else { Vec::new() }
    }

    fn op(&self, name: &str, args: &[String]) -> Option<String> {
        let mut st = self.state.lock().unwrap();
        st.op_log.push((name.to_string(), args.to_vec()));
        mock_op(&mut st, name, args)
    }
}

fn mock_op(st: &mut MockState, name: &str, args: &[String]) -> Option<String> {
    if let Some(base) = name.strip_suffix(".get") {
        return st.kv.get(&format!("{base}|{}", args.join("|"))).cloned();
    }
    if let Some(base) = name.strip_suffix(".set") {
        if let Some((value, keys)) = args.split_last() {
            st.kv.insert(format!("{base}|{}", keys.join("|")), value.clone());
        }
        return Some(String::new());
    }
    if name == "server.call" {
        return Some(
            match args.first().map(String::as_str).unwrap_or("") {
                "getDefaultGameMode" => "eGameMode.SURVIVAL",
                "getAllowEnd" | "getAllowNether" | "getAllowFlight" | "getGenerateStructures" => "z1",
                "isHardcore" | "isPaused" | "isTickingWorlds" | "isLoggingIPs" => "z0",
                "getSpawnRadius" => "i16",
                "getMaxWorldSize" => "i29999984",
                "getIdleTimeout" => "i0",
                "getTPS" => "A[\"d20.0\",\"d20.0\",\"d20.0\"]",
                "getAverageTickTime" => "d4.5",
                "hasWhitelist" | "isWhitelistEnforced" => "z0",
                _ => return None,
            }
            .to_string(),
        );
    }
    if name == "world.call" {
        return match args.get(1).map(String::as_str).unwrap_or("") {
            "getSeed" => Some("l1234567".into()),
            "getPVP" | "getAllowAnimals" | "getAllowMonsters" => Some("z1".into()),
            "getDifficulty" => Some("eDifficulty.NORMAL".into()),
            "getViewDistance" | "getSimulationDistance" => Some("i10".into()),
            "getSendViewDistance" => Some("i10".into()),
            "isHardcore" | "isAutoSave" => Some("z0".into()),
            _ => None,
        };
    }
    if name.ends_with(".call") {
        return None;
    }
    match name {
        "world.create" => {
            st.created_worlds.push(args[0].clone());
            Some(args[0].clone())
        }
        "world.spawn" => {
            st.spawn_counter += 1;
            let id = Uuid::from_u128(0x3000 + st.spawn_counter);
            let f = |i: usize| args.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            st.spawned.insert(id, (args[0].clone(), args[1].clone(), f(2), f(3), f(4)));
            Some(id.to_string())
        }
        "world.entities" => {
            let ids: Vec<String> = st.spawned.iter().filter(|(_, v)| v.0 == args[0]).map(|(k, _)| k.to_string()).collect();
            Some(ids.join(","))
        }
        "entity.remove" => {
            if let Ok(id) = args[0].parse::<Uuid>() {
                st.spawned.remove(&id);
            }
            Some(String::new())
        }
        _ => Some(String::new()),
    }
}

#[cfg(test)]
mod mock_tests {
    use super::*;

    #[test]
    fn mock_op_roundtrips_get_and_set() {
        let m = MockFacade::new(std::path::PathBuf::from("."));
        assert_eq!(m.op("pdc.get", &["entity".into(), "k".into()]), None);
        m.op("pdc.set", &["entity".into(), "k".into(), "{a:1}".into()]);
        assert_eq!(m.op("pdc.get", &["entity".into(), "k".into()]).as_deref(), Some("{a:1}"));
        let id = m.op("world.spawn", &["world".into(), "minecraft:zombie".into(), "1".into(), "64".into(), "2".into()]).unwrap();
        let uuid: Uuid = id.parse().unwrap();
        assert_eq!(m.entity_info(uuid).unwrap().type_key, "minecraft:zombie");
        assert_eq!(m.op("world.entities", &["world".into()]).unwrap(), id);
    }
}
