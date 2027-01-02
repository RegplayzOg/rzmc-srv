use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EventKind {
    PlayerJoin = 0,
    PlayerQuit,
    AsyncChat,
    CommandPreprocess,
    BlockBreak,
    BlockPlace,
    PlayerInteract,
    PlayerMove,
    EntityDamage,
    PlayerDeath,
    InventoryClick,
    InventoryOpen,
    InventoryClose,
    PlayerTeleport,
    ServerListPing,
    PlayerLogin,
    AsyncPreLogin,
    ServerLoad,
    WorldLoad,
    EntitySpawn,
    CreatureSpawn,
    PluginMessage,
}

impl EventKind {
    pub const COUNT: usize = 22;
    pub const NAMES: [&'static str; 22] = [
        "PlayerJoin",
        "PlayerQuit",
        "AsyncChat",
        "CommandPreprocess",
        "BlockBreak",
        "BlockPlace",
        "PlayerInteract",
        "PlayerMove",
        "EntityDamage",
        "PlayerDeath",
        "InventoryClick",
        "InventoryOpen",
        "InventoryClose",
        "PlayerTeleport",
        "ServerListPing",
        "PlayerLogin",
        "AsyncPreLogin",
        "ServerLoad",
        "WorldLoad",
        "EntitySpawn",
        "CreatureSpawn",
        "PluginMessage",
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractAction {
    LeftClickAir = 0,
    LeftClickBlock = 1,
    RightClickAir = 2,
    RightClickBlock = 3,
    Physical = 4,
}

pub type Pose = [f64; 5];

#[derive(Debug, Clone)]
pub enum HostEvent<'a> {
    PlayerJoin { player: Uuid, message_json: &'a str },
    PlayerQuit { player: Uuid, message_json: &'a str },
    AsyncChat { player: Uuid, message: &'a str, asynchronous: bool },
    CommandPreprocess { player: Uuid, line: &'a str },
    BlockBreak { player: Uuid, world: &'a str, pos: [i32; 3], state: u32 },
    BlockPlace { player: Uuid, world: &'a str, pos: [i32; 3], state: u32, against: [i32; 3], item: &'a str },
    PlayerInteract { player: Uuid, world: &'a str, pos: [i32; 3], action: InteractAction, face: i32, item: &'a str },
    PlayerMove { player: Uuid, world: &'a str, from: Pose, to: Pose },
    PlayerTeleport { player: Uuid, from_world: &'a str, to_world: &'a str, from: Pose, to: Pose, cause: i32 },
    EntityDamage { entity: Uuid, cause: i32, damage: f64, damager: Option<Uuid> },
    PlayerDeath { player: Uuid, message_json: &'a str, exp: i32 },
    InventoryClick { player: Uuid, slot: i32, click: i32 },
    InventoryOpen { player: Uuid },
    InventoryClose { player: Uuid },
    ServerListPing { address: &'a str, motd_json: &'a str, online: i32, max: i32, version: &'a str, protocol: i32 },
    PlayerLogin { player: Uuid, name: &'a str, address: &'a str },
    AsyncPreLogin { player: Uuid, name: &'a str, address: &'a str },
    ServerLoad { reload: bool },
    WorldLoad { world: &'a str },
    EntitySpawn { entity: Uuid },
    CreatureSpawn { entity: Uuid, reason: i32 },
    PluginMessage { player: Uuid, channel: &'a str, data_base64: &'a str },
}

pub struct EventArgs<'a> {
    pub kind: EventKind,
    pub id: Uuid,
    pub a: &'a str,
    pub b: String,
    pub ints: Vec<i32>,
    pub doubles: Vec<f64>,
}

impl<'a> HostEvent<'a> {
    pub fn kind(&self) -> EventKind {
        match self {
            HostEvent::PlayerJoin { .. } => EventKind::PlayerJoin,
            HostEvent::PlayerQuit { .. } => EventKind::PlayerQuit,
            HostEvent::AsyncChat { .. } => EventKind::AsyncChat,
            HostEvent::CommandPreprocess { .. } => EventKind::CommandPreprocess,
            HostEvent::BlockBreak { .. } => EventKind::BlockBreak,
            HostEvent::BlockPlace { .. } => EventKind::BlockPlace,
            HostEvent::PlayerInteract { .. } => EventKind::PlayerInteract,
            HostEvent::PlayerMove { .. } => EventKind::PlayerMove,
            HostEvent::PlayerTeleport { .. } => EventKind::PlayerTeleport,
            HostEvent::EntityDamage { .. } => EventKind::EntityDamage,
            HostEvent::PlayerDeath { .. } => EventKind::PlayerDeath,
            HostEvent::InventoryClick { .. } => EventKind::InventoryClick,
            HostEvent::InventoryOpen { .. } => EventKind::InventoryOpen,
            HostEvent::InventoryClose { .. } => EventKind::InventoryClose,
            HostEvent::ServerListPing { .. } => EventKind::ServerListPing,
            HostEvent::PlayerLogin { .. } => EventKind::PlayerLogin,
            HostEvent::AsyncPreLogin { .. } => EventKind::AsyncPreLogin,
            HostEvent::ServerLoad { .. } => EventKind::ServerLoad,
            HostEvent::WorldLoad { .. } => EventKind::WorldLoad,
            HostEvent::EntitySpawn { .. } => EventKind::EntitySpawn,
            HostEvent::CreatureSpawn { .. } => EventKind::CreatureSpawn,
            HostEvent::PluginMessage { .. } => EventKind::PluginMessage,
        }
    }

    pub fn args(&self) -> EventArgs<'a> {
        let kind = self.kind();
        let mut out = EventArgs { kind, id: Uuid::nil(), a: "", b: String::new(), ints: Vec::new(), doubles: Vec::new() };
        match *self {
            HostEvent::PlayerJoin { player, message_json } | HostEvent::PlayerQuit { player, message_json } => {
                out.id = player;
                out.a = message_json;
            }
            HostEvent::AsyncChat { player, message, asynchronous } => {
                out.id = player;
                out.a = message;
                out.ints = vec![asynchronous as i32];
            }
            HostEvent::CommandPreprocess { player, line } => {
                out.id = player;
                out.a = line;
            }
            HostEvent::BlockBreak { player, world, pos, state } => {
                out.id = player;
                out.a = world;
                out.ints = vec![pos[0], pos[1], pos[2], state as i32];
            }
            HostEvent::BlockPlace { player, world, pos, state, against, item } => {
                out.id = player;
                out.a = world;
                out.b = item.to_string();
                out.ints = vec![pos[0], pos[1], pos[2], state as i32, against[0], against[1], against[2]];
            }
            HostEvent::PlayerInteract { player, world, pos, action, face, item } => {
                out.id = player;
                out.a = world;
                out.b = item.to_string();
                out.ints = vec![pos[0], pos[1], pos[2], action as i32, face];
            }
            HostEvent::PlayerMove { player, world, from, to } => {
                out.id = player;
                out.a = world;
                out.doubles = from.iter().chain(to.iter()).copied().collect();
            }
            HostEvent::PlayerTeleport { player, from_world, to_world, from, to, cause } => {
                out.id = player;
                out.a = from_world;
                out.b = to_world.to_string();
                out.ints = vec![cause];
                out.doubles = from.iter().chain(to.iter()).copied().collect();
            }
            HostEvent::EntityDamage { entity, cause, damage, damager } => {
                out.id = entity;
                out.b = damager.map(|d| d.to_string()).unwrap_or_default();
                out.ints = vec![cause, damager.is_some() as i32];
                out.doubles = vec![damage];
            }
            HostEvent::PlayerDeath { player, message_json, exp } => {
                out.id = player;
                out.a = message_json;
                out.ints = vec![exp];
            }
            HostEvent::InventoryClick { player, slot, click } => {
                out.id = player;
                out.ints = vec![slot, click];
            }
            HostEvent::InventoryOpen { player } | HostEvent::InventoryClose { player } => out.id = player,
            HostEvent::ServerListPing { address, motd_json, online, max, version, protocol } => {
                out.a = address;
                out.b = format!("{motd_json}\u{1}{version}");
                out.ints = vec![online, max, protocol];
            }
            HostEvent::PlayerLogin { player, name, address } | HostEvent::AsyncPreLogin { player, name, address } => {
                out.id = player;
                out.a = name;
                out.b = address.to_string();
            }
            HostEvent::ServerLoad { reload } => out.ints = vec![reload as i32],
            HostEvent::WorldLoad { world } => out.a = world,
            HostEvent::EntitySpawn { entity } => out.id = entity,
            HostEvent::CreatureSpawn { entity, reason } => {
                out.id = entity;
                out.ints = vec![reason];
            }
            HostEvent::PluginMessage { player, channel, data_base64 } => {
                out.id = player;
                out.a = channel;
                out.b = data_base64.to_string();
            }
        }
        out
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventOutcome {
    pub cancelled: bool,
    pub flag_a: bool,
    pub flag_b: bool,
    pub text: Option<String>,
    pub numbers: Vec<f64>,
    pub changes: Vec<(String, String)>,
}

impl EventOutcome {
    pub const CANCELLED: i32 = 1;
    pub const HAS_STRING: i32 = 2;
    pub const HAS_DOUBLES: i32 = 4;
    pub const FLAG_A: i32 = 8;
    pub const FLAG_B: i32 = 16;
}

pub mod wire {
    use uuid::Uuid;

    pub fn null() -> String {
        "n".to_string()
    }

    pub fn int(v: i32) -> String {
        format!("i{v}")
    }

    pub fn long(v: i64) -> String {
        format!("l{v}")
    }

    pub fn float(v: f32) -> String {
        format!("f{v}")
    }

    pub fn double(v: f64) -> String {
        format!("d{v}")
    }

    pub fn boolean(v: bool) -> String {
        if v { "z1".to_string() } else { "z0".to_string() }
    }

    pub fn string(v: &str) -> String {
        format!("s{v}")
    }

    pub fn entity(id: Uuid) -> String {
        format!("E{id}")
    }

    pub fn uuid(id: Uuid) -> String {
        format!("u{id}")
    }

    pub fn world(name: &str) -> String {
        format!("w{name}")
    }

    pub fn block(world: &str, x: i32, y: i32, z: i32) -> String {
        format!("B{world}|{x}|{y}|{z}")
    }

    pub fn location(world: &str, x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> String {
        format!("L{world}|{x}|{y}|{z}|{yaw}|{pitch}")
    }

    pub fn vector(x: f64, y: f64, z: f64) -> String {
        format!("V{x}|{y}|{z}")
    }

    pub fn item(json: &str) -> String {
        format!("I{json}")
    }

    pub fn component(json: &str) -> String {
        format!("C{json}")
    }

    pub fn material(key: &str) -> String {
        format!("M{key}")
    }

    pub fn key(key: &str) -> String {
        format!("K{key}")
    }

    pub fn enum_value(class: &str, name: &str) -> String {
        format!("e{class}.{name}")
    }

    pub fn list(items: &[String]) -> String {
        let quoted: Vec<String> = items.iter().map(|i| format!("\"{}\"", i.replace('\\', "\\\\").replace('"', "\\\""))).collect();
        format!("A[{}]", quoted.join(","))
    }
}
