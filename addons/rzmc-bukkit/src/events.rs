use std::sync::Arc;

use pumpkin_core::plugin::api::events::block::block_break::BlockBreakEvent;
use pumpkin_core::plugin::api::events::block::block_place::BlockPlaceEvent;
use pumpkin_core::plugin::api::events::entity::entity_damage::EntityDamageEvent;
use pumpkin_core::plugin::api::events::entity::entity_damage_by_entity::EntityDamageByEntityEvent;
use pumpkin_core::plugin::api::events::entity::entity_death::PlayerDeathEvent;
use pumpkin_core::plugin::api::events::player::inventory_interact::InventoryClickEvent;
use pumpkin_core::plugin::api::events::player::item_held::PlayerItemHeldEvent;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pumpkin_core::plugin::api::events::player::player_change_world::PlayerChangeWorldEvent;
use pumpkin_core::plugin::api::events::player::player_changed_world::PlayerChangedWorldEvent;
use pumpkin_core::plugin::api::events::player::player_custom_payload::PlayerCustomPayloadEvent;
use pumpkin_core::plugin::api::events::player::player_chat::PlayerChatEvent;
use pumpkin_core::plugin::api::events::player::player_command_preprocess::PlayerCommandPreprocessEvent;
use pumpkin_core::plugin::api::events::player::player_gamemode_change::PlayerGamemodeChangeEvent;
use pumpkin_core::plugin::api::events::player::player_interact_event::{InteractAction, PlayerInteractEvent};
use pumpkin_core::plugin::api::events::player::player_join::PlayerJoinEvent;
use pumpkin_core::plugin::api::events::player::player_kick::PlayerKickEvent;
use pumpkin_core::plugin::api::events::player::player_leave::PlayerLeaveEvent;
use pumpkin_core::plugin::api::events::player::player_move::PlayerMoveEvent;
use pumpkin_core::plugin::api::events::player::player_respawn::PlayerRespawnEvent;
use pumpkin_core::plugin::api::events::player::player_teleport::{PlayerTeleportEvent, TeleportCause};
use pumpkin_core::plugin::api::events::player::player_toggle_sneak_event::PlayerToggleSneakEvent;
use pumpkin_core::plugin::api::events::player::player_toggle_sprint_event::PlayerToggleSprintEvent;
use pumpkin_core::plugin::api::events::server::server_command::ServerCommandEvent;
use pumpkin_core::entity::EntityBase;
use pumpkin_core::plugin::{BoxFuture, Context, EventPriority, EventRwHandler, Payload};
use pumpkin_core::server::Server;
use pumpkin_util::text::TextComponent;
use uuid::Uuid;
use rzmc_plugin_host::{EventKind, EventOutcome, HostEvent, InteractAction as HostAction, wire};

use crate::facade::{component, component_json, game_mode_index};
use crate::runtime::Runtime;

type Callback<E> = for<'a> fn(&'a Arc<Runtime>, &'a mut E) -> BoxFuture<'a, ()>;

struct Forward<E> {
    rt: Arc<Runtime>,
    f: Callback<E>,
}

impl<E: Payload + 'static> EventRwHandler<E> for Forward<E> {
    fn handle<'a>(&'a self, _server: &'a Arc<Server>, event: &'a mut E) -> BoxFuture<'a, ()> {
        (self.f)(&self.rt, event)
    }
}

const DAMAGE_CAUSES: &[&str] = &[
    "KILL", "WORLD_BORDER", "CONTACT", "ENTITY_ATTACK", "ENTITY_SWEEP_ATTACK", "PROJECTILE", "SUFFOCATION", "FALL", "FIRE", "FIRE_TICK", "MELTING", "LAVA", "DROWNING", "BLOCK_EXPLOSION", "ENTITY_EXPLOSION", "VOID", "LIGHTNING", "SUICIDE", "STARVATION", "POISON", "MAGIC", "WITHER", "FALLING_BLOCK", "THORNS", "DRAGON_BREATH", "FLY_INTO_WALL", "HOT_FLOOR", "CAMPFIRE", "CRAMMING", "DRYOUT", "FREEZE", "SONIC_BOOM", "CUSTOM",
];

const CLICK_TYPES: &[&str] = &["LEFT", "SHIFT_LEFT", "RIGHT", "SHIFT_RIGHT", "WINDOW_BORDER_LEFT", "WINDOW_BORDER_RIGHT", "MIDDLE", "NUMBER_KEY", "DOUBLE_CLICK", "DROP", "CONTROL_DROP", "CREATIVE", "SWAP_OFFHAND", "UNKNOWN"];

const TELEPORT_UNKNOWN: i32 = 10;
pub const TELEPORT_COMMAND: i32 = 1;
pub const TELEPORT_PLUGIN: i32 = 2;

static CAUSES: std::sync::Mutex<Option<std::collections::HashMap<Uuid, i32>>> = std::sync::Mutex::new(None);

pub fn set_teleport_cause(id: Uuid, cause: i32) {
    if let Ok(mut g) = CAUSES.lock() {
        g.get_or_insert_with(std::collections::HashMap::new).insert(id, cause);
    }
}

fn take_teleport_cause(id: Uuid) -> i32 {
    CAUSES.lock().ok().and_then(|mut g| g.as_mut()?.remove(&id)).unwrap_or(TELEPORT_UNKNOWN)
}

fn face_towards(player: &pumpkin_core::entity::player::Player, pos: [i32; 3]) -> i32 {
    let eye = player.eye_position();
    let d = [eye.x - (f64::from(pos[0]) + 0.5), eye.y - (f64::from(pos[1]) + 0.5), eye.z - (f64::from(pos[2]) + 0.5)];
    let axis = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap_or(1);
    match (axis, d[axis] >= 0.0) {
        (0, true) => 5,
        (0, false) => 4,
        (1, true) => 1,
        (1, false) => 0,
        (_, true) => 3,
        (_, false) => 2,
    }
}

fn index_of(list: &[&str], name: &str) -> i32 {
    list.iter().position(|n| *n == name).unwrap_or(list.len() - 1) as i32
}

fn damage_cause_name(message_id: &str, has_attacker: bool) -> &'static str {
    match message_id {
        "inFire" => "FIRE",
        "campfire" => "CAMPFIRE",
        "onFire" => "FIRE_TICK",
        "lava" => "LAVA",
        "hotFloor" => "HOT_FLOOR",
        "inWall" => "SUFFOCATION",
        "cramming" => "CRAMMING",
        "drown" => "DROWNING",
        "starve" => "STARVATION",
        "cactus" | "sweetBerryBush" | "stalagmite" => "CONTACT",
        "fall" | "enderPearl" | "maceSmash" => "FALL",
        "flyIntoWall" => "FLY_INTO_WALL",
        "outOfWorld" => "VOID",
        "magic" | "indirectMagic" => "MAGIC",
        "wither" => "WITHER",
        "dragonBreath" => "DRAGON_BREATH",
        "dryout" => "DRYOUT",
        "freeze" => "FREEZE",
        "lightningBolt" => "LIGHTNING",
        "mob" | "player" | "sting" => "ENTITY_ATTACK",
        "arrow" | "trident" | "thrown" | "fireball" | "unattributedFireball" | "witherSkull" | "mobProjectile" | "spit" | "fireworks" | "windCharge" => "PROJECTILE",
        "explosion" | "playerExplosion" => {
            if has_attacker {
                "ENTITY_EXPLOSION"
            } else {
                "BLOCK_EXPLOSION"
            }
        }
        "badRespawnPoint" => "BLOCK_EXPLOSION",
        "fallingBlock" | "anvil" | "fallingStalactite" => "FALLING_BLOCK",
        "thorns" => "THORNS",
        "sonicBoom" => "SONIC_BOOM",
        "genericKill" => "KILL",
        "outsideBorder" => "WORLD_BORDER",
        _ => "CUSTOM",
    }
}

fn attacker_message_id(message_id: &str) -> bool {
    matches!(message_id, "mob" | "player" | "sting" | "arrow" | "trident" | "thrown" | "fireball" | "unattributedFireball" | "witherSkull" | "mobProjectile" | "spit" | "windCharge" | "thorns")
}

fn click_name(click: pumpkin_inventory::screen_handler::ClickType) -> &'static str {
    use pumpkin_inventory::screen_handler::ClickType as C;
    match click {
        C::Left => "LEFT",
        C::Right => "RIGHT",
        C::ShiftLeft => "SHIFT_LEFT",
        C::ShiftRight => "SHIFT_RIGHT",
        C::Middle => "MIDDLE",
        C::Drop => "DROP",
        C::ControlDrop => "CONTROL_DROP",
        C::DoubleClick => "DOUBLE_CLICK",
        C::NumberKey(_) => "NUMBER_KEY",
        C::Unknown => "UNKNOWN",
    }
}

fn entity_uuid(server: &Server, id: i32) -> Option<Uuid> {
    for w in server.worlds.load().iter() {
        if let Some(e) = w.get_entity_by_id(id) {
            return Some(e.get_entity().entity_uuid);
        }
    }
    None
}

fn item_json(stack: &pumpkin_data::item_stack::ItemStack) -> String {
    if stack.is_empty() {
        return String::new();
    }
    serde_json::json!({"id": format!("minecraft:{}", stack.item.registry_key), "count": stack.item_count}).to_string()
}

fn change<'a>(o: &'a EventOutcome, key: &str) -> Option<&'a str> {
    o.changes.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn en(name: &str) -> String {
    wire::enum_value("E", name)
}

fn on_join<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerJoinEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        crate::perms::joined(rt, &ev.player);
        crate::facade::remember(ev.player.gameprofile.id, &ev.player.gameprofile.name);
        let channels = ev.player.client.java().map_or_else(String::new, |c| c.plugin_channels.lock().unwrap_or_else(std::sync::PoisonError::into_inner).join("\0"));
        forward_plugin_message(rt, ev.player.gameprofile.id, "rzmc:join".to_string(), channels.as_bytes()).await;
        if !rt.listening(EventKind::PlayerJoin) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let json = component_json(&ev.join_message);
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerJoin { player: id, message_json: &json })).await else { return };
        if o.flag_a {
            ev.cancelled = true;
        } else if let Some(t) = o.text.filter(|t| !t.is_empty()) {
            ev.join_message = component(&t);
        }
    })
}

async fn forward_plugin_message(rt: &Arc<Runtime>, player: Uuid, channel: String, data: &[u8]) {
    let data = STANDARD.encode(data);
    let _ = rt.call_timeout(move |h| h.fire(&HostEvent::PluginMessage { player, channel: &channel, data_base64: &data })).await;
}

fn on_custom_payload<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerCustomPayloadEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        forward_plugin_message(rt, ev.player.gameprofile.id, ev.channel.clone(), &ev.data).await;
    })
}

static DESTINATIONS: std::sync::Mutex<Option<std::collections::HashMap<Uuid, ([f64; 3], String)>>> = std::sync::Mutex::new(None);

fn on_change_world<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerChangeWorldEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let name = crate::names::world_name(&ev.new_world);
        if let Ok(mut g) = DESTINATIONS.lock() {
            g.get_or_insert_with(Default::default).insert(ev.player.gameprofile.id, ([ev.position.x, ev.position.y, ev.position.z], name));
        }
    })
}

const fn bukkit_cause(cause: TeleportCause) -> i32 {
    match cause {
        TeleportCause::EnderPearl => 0,
        TeleportCause::Command => TELEPORT_COMMAND,
        TeleportCause::Plugin => TELEPORT_PLUGIN,
        TeleportCause::NetherPortal => 3,
        TeleportCause::EndPortal => 4,
        TeleportCause::Spectate => 5,
        TeleportCause::EndGateway => 6,
        TeleportCause::ConsumableEffect => 7,
        TeleportCause::Dismount => 8,
        TeleportCause::ExitBed => 9,
        TeleportCause::Unknown => TELEPORT_UNKNOWN,
    }
}

fn on_leave<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerLeaveEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::PlayerQuit) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let json = component_json(&ev.leave_message);
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerQuit { player: id, message_json: &json })).await else { return };
        if o.flag_a {
            ev.cancelled = true;
        } else if let Some(t) = o.text.filter(|t| !t.is_empty()) {
            ev.leave_message = component(&t);
        }
    })
}

fn on_chat<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerChatEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::AsyncChat) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let message = ev.message.clone();
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::AsyncChat { player: id, message: &message, asynchronous: false })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
            return;
        }
        if o.flag_a {
            let text = o.text.unwrap_or_default();
            let (line, rest) = match text.split_once('\u{1}') {
                Some((a, b)) => (a.to_string(), Some(b.to_string())),
                None => (text, None),
            };
            if line.is_empty() {
                return;
            }
            ev.cancelled = true;
            let recipients: Option<Vec<Uuid>> = rest.filter(|r| r != "*").map(|r| r.split(',').filter_map(|u| Uuid::parse_str(u).ok()).collect());
            let c = component(&line);
            tracing::info!("{}", c.clone().to_pretty_console());
            for p in rt.server.get_all_players() {
                if recipients.as_ref().is_none_or(|r| r.contains(&p.gameprofile.id)) {
                    p.send_system_message(&c);
                }
            }
        }
    })
}

fn on_command_preprocess<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerCommandPreprocessEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let id = ev.player.gameprofile.id;
        let head = ev.command.trim_start_matches('/').split(' ').next().unwrap_or("").to_ascii_lowercase();
        if head == "tp" || head == "teleport" {
            set_teleport_cause(id, TELEPORT_COMMAND);
        }
        if !rt.listening(EventKind::CommandPreprocess) {
            return;
        }
        let line = format!("/{}", ev.command.trim_start_matches('/'));
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::CommandPreprocess { player: id, line: &line })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(t) = o.text.filter(|t| !t.is_empty()) {
            ev.command = t.strip_prefix('/').unwrap_or(&t).to_string();
        }
    })
}

fn on_server_command<'a>(rt: &'a Arc<Runtime>, ev: &'a mut ServerCommandEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("ServerCommandEvent") {
            return;
        }
        let line = ev.command.clone();
        let Some(o) = rt.call_timeout(move |h| h.fire_named("ServerCommandEvent", &["#console".to_string(), wire::string(&line)])).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(c) = change(&o, "Command").and_then(|v| v.strip_prefix('s')) {
            ev.command = c.to_string();
        }
    })
}

fn on_block_break<'a>(rt: &'a Arc<Runtime>, ev: &'a mut BlockBreakEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let Some(player) = ev.player.clone() else { return };
        if !rt.listening(EventKind::BlockBreak) {
            return;
        }
        let id = player.gameprofile.id;
        let world = crate::names::world_name(&player.world());
        let p = ev.block_position.0;
        let state = u32::from(ev.block.default_state.id.as_u16());
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::BlockBreak { player: id, world: &world, pos: [p.x, p.y, p.z], state })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
            return;
        }
        ev.drop = !o.flag_a;
        if let Some(exp) = o.numbers.first() {
            ev.exp = (*exp).max(0.0) as u32;
        }
    })
}

fn on_block_place<'a>(rt: &'a Arc<Runtime>, ev: &'a mut BlockPlaceEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::BlockPlace) {
            return;
        }
        let player = ev.player.clone();
        let id = player.gameprofile.id;
        let world = crate::names::world_name(&player.world());
        let p = ev.block_position.0;
        let state = u32::from(ev.block_placed.default_state.id.as_u16());
        let item = item_json(&player.inventory().held_item());
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::BlockPlace { player: id, world: &world, pos: [p.x, p.y, p.z], state, against: [p.x, p.y - 1, p.z], item: &item })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        }
        if o.flag_a {
            ev.can_build = false;
        }
    })
}

fn on_interact<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerInteractEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::PlayerInteract) {
            return;
        }
        let player = ev.player.clone();
        let id = player.gameprofile.id;
        let world = crate::names::world_name(&player.world());
        let pos = ev.clicked_pos.map_or([0, 0, 0], |p| [p.0.x, p.0.y, p.0.z]);
        let action = match ev.action {
            InteractAction::LeftClickAir => HostAction::LeftClickAir,
            InteractAction::LeftClickBlock => HostAction::LeftClickBlock,
            InteractAction::RightClickAir => HostAction::RightClickAir,
            InteractAction::RightClickBlock => HostAction::RightClickBlock,
        };
        let item = item_json(&player.inventory().held_item());
        let face = if ev.clicked_pos.is_some() { face_towards(&player, pos) } else { -1 };
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerInteract { player: id, world: &world, pos, action, face, item: &item })).await else { return };
        if o.cancelled || o.flag_a {
            ev.cancelled = true;
        }
    })
}

fn on_move<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerMoveEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::PlayerMove) {
            return;
        }
        let player = ev.player.clone();
        let id = player.gameprofile.id;
        let world = crate::names::world_name(&player.world());
        let e = player.get_entity();
        let (yaw, pitch) = (f64::from(e.yaw.load()), f64::from(e.pitch.load()));
        let (f, t) = (ev.from, ev.to);
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerMove { player: id, world: &world, from: [f.x, f.y, f.z, yaw, pitch], to: [t.x, t.y, t.z, yaw, pitch] })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if o.numbers.len() >= 3 {
            ev.to = pumpkin_util::math::vector3::Vector3::new(o.numbers[0], o.numbers[1], o.numbers[2]);
        }
    })
}

fn on_teleport<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerTeleportEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let player = ev.player.clone();
        let id = player.gameprofile.id;
        let recorded = take_teleport_cause(id);
        let destination = DESTINATIONS.lock().ok().and_then(|mut g| g.as_mut()?.remove(&id)).filter(|(at, _)| *at == [ev.to.x, ev.to.y, ev.to.z]).map(|(_, name)| name);
        let portal = matches!(ev.cause, TeleportCause::NetherPortal | TeleportCause::EndPortal) && rt.listening_name("PlayerPortalEvent");
        if !portal && !rt.listening(EventKind::PlayerTeleport) {
            return;
        }
        let world = crate::names::world_name(&player.world());
        let to_world = destination.unwrap_or_else(|| world.clone());
        let e = player.get_entity();
        let (yaw, pitch) = (e.yaw.load(), e.pitch.load());
        let (f, t) = (ev.from, ev.to);
        let cause = if recorded == TELEPORT_UNKNOWN { bukkit_cause(ev.cause) } else { recorded };
        if portal {
            let name = if ev.cause == TeleportCause::NetherPortal { "NETHER_PORTAL" } else { "END_PORTAL" };
            let args = vec![wire::entity(id), wire::location(&world, f.x, f.y, f.z, yaw, pitch), wire::location(&to_world, t.x, t.y, t.z, yaw, pitch), en(name)];
            named_cancel(rt, "PlayerPortalEvent", args, &mut ev.cancelled).await;
            return;
        }
        let (yaw, pitch) = (f64::from(yaw), f64::from(pitch));
        let Some(o) = rt
            .call_timeout(move |h| h.fire(&HostEvent::PlayerTeleport { player: id, from_world: &world, to_world: &to_world, from: [f.x, f.y, f.z, yaw, pitch], to: [t.x, t.y, t.z, yaw, pitch], cause }))
            .await
        else {
            return;
        };
        if o.cancelled {
            ev.cancelled = true;
        }
    })
}

fn on_damage<'a>(rt: &'a Arc<Runtime>, ev: &'a mut EntityDamageEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::EntityDamage) {
            return;
        }
        let message_id = ev.damage_type.message_id;
        if attacker_message_id(message_id) {
            return;
        }
        let Some(entity) = entity_uuid(&rt.server, ev.entity_id) else { return };
        let cause = index_of(DAMAGE_CAUSES, damage_cause_name(message_id, false));
        let damage = f64::from(ev.damage);
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::EntityDamage { entity, cause, damage, damager: None })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(d) = o.numbers.first() {
            ev.damage = *d as f32;
        }
    })
}

fn on_damage_by_entity<'a>(rt: &'a Arc<Runtime>, ev: &'a mut EntityDamageByEntityEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::EntityDamage) {
            return;
        }
        let Some(entity) = entity_uuid(&rt.server, ev.entity_id) else { return };
        let damager = entity_uuid(&rt.server, ev.damager_id);
        let message_id = pumpkin_data::damage::DamageType::from_name(&camel_to_snake(&ev.cause)).map_or("player", |d| d.message_id);
        let cause = index_of(DAMAGE_CAUSES, damage_cause_name(message_id, damager.is_some()));
        let damage = f64::from(ev.damage);
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::EntityDamage { entity, cause, damage, damager })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(d) = o.numbers.first() {
            ev.damage = *d as f32;
        }
    })
}

pub fn camel_to_snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn on_death<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerDeathEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::PlayerDeath) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let json = component_json(&ev.death_message);
        let exp = ev.dropped_exp;
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerDeath { player: id, message_json: &json, exp })).await else { return };
        if o.flag_a {
            ev.death_message = TextComponent::empty();
        } else if let Some(t) = o.text.filter(|t| !t.is_empty()) {
            ev.death_message = component(&t);
        }
        if o.flag_b {
            ev.keep_inventory = true;
        }
    })
}

fn on_respawn<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerRespawnEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("PlayerRespawnEvent") {
            return;
        }
        let id = ev.player.gameprofile.id;
        let loc = wire::location(&crate::names::world_name(&ev.respawned_world), ev.position.x, ev.position.y, ev.position.z, ev.yaw, ev.pitch);
        let Some(o) = rt.call_timeout(move |h| h.fire_named("PlayerRespawnEvent", &[wire::entity(id), loc, wire::boolean(false), wire::boolean(false), wire::boolean(false), en("DEATH")])).await else { return };
        if let Some(l) = change(&o, "RespawnLocation").and_then(|v| v.strip_prefix('L')) {
            let p: Vec<&str> = l.split('|').collect();
            if p.len() >= 6
                && let (Ok(x), Ok(y), Ok(z), Ok(yaw), Ok(pitch)) = (p[1].parse::<f64>(), p[2].parse::<f64>(), p[3].parse::<f64>(), p[4].parse::<f32>(), p[5].parse::<f32>())
            {
                let worlds = rt.server.worlds.load();
                if let Some(w) = worlds.iter().find(|w| crate::names::world_name(&w) == p[0]) {
                    ev.respawned_world = w.clone();
                }
                ev.position = pumpkin_util::math::vector3::Vector3::new(x, y, z);
                ev.yaw = yaw;
                ev.pitch = pitch;
            }
        }
    })
}

fn on_inventory_click<'a>(rt: &'a Arc<Runtime>, ev: &'a mut InventoryClickEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::InventoryClick) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let slot = i32::from(ev.slot);
        let click = index_of(CLICK_TYPES, click_name(ev.click_type));
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::InventoryClick { player: id, slot, click })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        }
    })
}

fn on_toggle_sneak<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerToggleSneakEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        named_cancel(rt, "PlayerToggleSneakEvent", vec![wire::entity(ev.player.gameprofile.id), wire::boolean(ev.is_sneaking)], &mut ev.cancelled).await;
    })
}

fn on_toggle_sprint<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerToggleSprintEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        named_cancel(rt, "PlayerToggleSprintEvent", vec![wire::entity(ev.player.gameprofile.id), wire::boolean(ev.is_sprinting)], &mut ev.cancelled).await;
    })
}

fn on_item_held<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerItemHeldEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        named_cancel(rt, "PlayerItemHeldEvent", vec![wire::entity(ev.player.gameprofile.id), wire::int(i32::from(ev.previous_slot)), wire::int(i32::from(ev.new_slot))], &mut ev.cancelled).await;
    })
}

fn on_gamemode<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerGamemodeChangeEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let name = ["SURVIVAL", "CREATIVE", "ADVENTURE", "SPECTATOR"][game_mode_index(ev.new_gamemode) as usize];
        named_cancel(rt, "PlayerGameModeChangeEvent", vec![wire::entity(ev.player.gameprofile.id), en(name), en("UNKNOWN"), wire::null()], &mut ev.cancelled).await;
    })
}

fn on_kick<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerKickEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let reason = component_json(&TextComponent::text(ev.reason.clone()));
        named_cancel(rt, "PlayerKickEvent", vec![wire::entity(ev.player.gameprofile.id), wire::component(&reason), wire::component("\"\""), en("UNKNOWN")], &mut ev.cancelled).await;
    })
}

fn on_changed_world<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerChangedWorldEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("PlayerChangedWorldEvent") {
            return;
        }
        let args = vec![wire::entity(ev.player.gameprofile.id), wire::world(&crate::names::world_name(&ev.from_world))];
        let _ = rt.call_timeout(move |h| h.fire_named("PlayerChangedWorldEvent", &args)).await;
    })
}

async fn named_cancel(rt: &Arc<Runtime>, class: &'static str, args: Vec<String>, cancelled: &mut bool) {
    if !rt.listening_name(class) {
        return;
    }
    if let Some(o) = rt.call_timeout(move |h| h.fire_named(class, &args)).await
        && o.cancelled
    {
        *cancelled = true;
    }
}

macro_rules! forward {
    ($ctx:expr, $rt:expr, $ty:ty, $f:expr) => {
        $ctx.register_event_blocking::<$ty, _>(Arc::new(Forward::<$ty> { rt: $rt.clone(), f: $f }), EventPriority::Normal)
    };
}

pub fn register_all(ctx: &Context, rt: &Arc<Runtime>) {
    forward!(ctx, rt, PlayerJoinEvent, on_join);
    forward!(ctx, rt, PlayerLeaveEvent, on_leave);
    forward!(ctx, rt, PlayerChatEvent, on_chat);
    forward!(ctx, rt, PlayerCommandPreprocessEvent, on_command_preprocess);
    forward!(ctx, rt, ServerCommandEvent, on_server_command);
    forward!(ctx, rt, BlockBreakEvent, on_block_break);
    forward!(ctx, rt, BlockPlaceEvent, on_block_place);
    forward!(ctx, rt, PlayerInteractEvent, on_interact);
    forward!(ctx, rt, PlayerMoveEvent, on_move);
    forward!(ctx, rt, PlayerTeleportEvent, on_teleport);
    forward!(ctx, rt, EntityDamageEvent, on_damage);
    forward!(ctx, rt, EntityDamageByEntityEvent, on_damage_by_entity);
    forward!(ctx, rt, PlayerDeathEvent, on_death);
    forward!(ctx, rt, PlayerRespawnEvent, on_respawn);
    forward!(ctx, rt, InventoryClickEvent, on_inventory_click);
    forward!(ctx, rt, PlayerToggleSneakEvent, on_toggle_sneak);
    forward!(ctx, rt, PlayerToggleSprintEvent, on_toggle_sprint);
    forward!(ctx, rt, PlayerItemHeldEvent, on_item_held);
    forward!(ctx, rt, PlayerGamemodeChangeEvent, on_gamemode);
    forward!(ctx, rt, PlayerKickEvent, on_kick);
    forward!(ctx, rt, PlayerChangedWorldEvent, on_changed_world);
    forward!(ctx, rt, PlayerChangeWorldEvent, on_change_world);
    forward!(ctx, rt, PlayerCustomPayloadEvent, on_custom_payload);
}
