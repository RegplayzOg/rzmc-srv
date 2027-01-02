use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, LazyLock, Mutex};

use pumpkin_core::entity::Entity;
use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::item::ItemEntity;
use pumpkin_core::plugin::api::events::dialog::dialog_click_action::DialogClickActionEvent;
use pumpkin_core::plugin::api::events::entity::creature_spawn::CreatureSpawnEvent;
use pumpkin_core::plugin::api::events::entity::entity_death::EntityDeathEvent;
use pumpkin_core::plugin::api::events::entity::entity_regain_health::EntityRegainHealthEvent;
use pumpkin_core::plugin::api::events::entity::entity_spawn::EntitySpawnEvent;
use pumpkin_core::plugin::api::events::entity::food_level_change::FoodLevelChangeEvent;
use pumpkin_core::plugin::api::events::inventory::inventory_open::InventoryOpenEvent;
use pumpkin_core::plugin::api::events::player::inventory_close::InventoryCloseEvent;
use pumpkin_core::plugin::api::events::player::player_bed::PlayerBedEnterEvent;
use pumpkin_core::plugin::api::events::player::player_configure::{PlayerConfigureClickEvent, PlayerConfigureCloseEvent, PlayerConfigureEvent};
use pumpkin_core::plugin::api::events::player::player_drop_item::PlayerDropItemEvent;
use pumpkin_core::plugin::api::events::player::player_item_consume::PlayerItemConsumeEvent;
use pumpkin_core::plugin::api::events::player::player_login::PlayerLoginEvent;
use pumpkin_core::plugin::api::events::player::async_player_pre_login::AsyncPlayerPreLoginEvent as PlayerPreLoginEvent;
use pumpkin_core::plugin::api::events::server::list_ping::ServerListPingEvent;
use pumpkin_core::plugin::api::events::world::weather_change::{ThunderChangeEvent, WeatherChangeEvent};
use pumpkin_core::plugin::api::events::world::world_load::WorldLoadEvent;
use pumpkin_core::plugin::{BoxFuture, Context, EventPriority, EventRwHandler, Payload};
use pumpkin_core::server::Server;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_nbt::deserializer::{NbtReadHelper, NbtReadHelperJava};
use pumpkin_nbt::tag::NbtTag;
use uuid::Uuid;
use rzmc_plugin_host::{EventKind, EventOutcome, HostEvent, wire};

use crate::facade::{component, component_json};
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

pub static PLUGIN_SPAWNED: LazyLock<Mutex<std::collections::HashSet<Uuid>>> = LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

pub fn mark_plugin_spawned(id: Uuid) {
    if let Ok(mut s) = PLUGIN_SPAWNED.lock() {
        s.insert(id);
    }
}

pub static PENDING: LazyLock<Mutex<HashMap<Uuid, Arc<dyn EntityBase>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn en(name: &str) -> String {
    wire::enum_value("E", name)
}

fn change_num(o: &EventOutcome, key: &str) -> Option<f64> {
    o.changes.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.get(1..)?.parse().ok())
}

fn entity_by_id(server: &Server, id: i32) -> Option<Arc<dyn EntityBase>> {
    server.worlds.load().iter().find_map(|w| w.get_entity_by_id(id))
}

fn on_login<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerLoginEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::PlayerLogin) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let name = ev.player.gameprofile.name.clone();
        let raw = ev.player.get_ip();
        let addr = raw.rsplit_once(':').map_or(raw.clone(), |(h, _)| h.trim_matches(|c| c == '[' || c == ']').to_string());
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::PlayerLogin { player: id, name: &name, address: &addr })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
            if let Some(t) = o.text.filter(|t| !t.is_empty()) {
                ev.kick_message = component(&t);
            }
        }
    })
}

fn on_pre_login<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerPreLoginEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::AsyncPreLogin) {
            return;
        }
        let id = ev.player_uuid;
        let name = ev.player_name.clone();
        let addr = ev.ip_address.ip().to_string();
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::AsyncPreLogin { player: id, name: &name, address: &addr })).await else { return };
        if o.cancelled {
            ev.cancelled = true;
            if let Some(t) = o.text.filter(|t| !t.is_empty()) {
                ev.kick_message = component(&t);
            }
        }
    })
}

fn on_ping<'a>(rt: &'a Arc<Runtime>, ev: &'a mut ServerListPingEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::ServerListPing) {
            return;
        }
        let address = ev.address.host().to_string();
        let motd = component_json(&ev.motd);
        let (online, max) = (ev.num_players as i32, ev.max_players as i32);
        let version = pumpkin_data::packet::CURRENT_MC_VERSION.to_string();
        let protocol = pumpkin_data::packet::CURRENT_MC_VERSION.protocol_version();
        let Some(o) = rt.call_timeout(move |h| h.fire(&HostEvent::ServerListPing { address: &address, motd_json: &motd, online, max, version: &version, protocol })).await else { return };
        if let Some(text) = o.text.as_deref()
            && let Some(m) = text.split('\u{1}').next().filter(|m| !m.is_empty())
        {
            ev.motd = component(m);
        }
        if let Some(n) = o.numbers.first() {
            ev.num_players = (*n).max(0.0) as u32;
        }
        if let Some(n) = o.numbers.get(1) {
            ev.max_players = (*n).max(0.0) as u32;
        }
    })
}

fn on_world_load<'a>(rt: &'a Arc<Runtime>, ev: &'a mut WorldLoadEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::WorldLoad) {
            return;
        }
        let name = crate::names::world_name(&ev.world);
        let _ = rt.call_timeout(move |h| h.fire(&HostEvent::WorldLoad { world: &name })).await;
    })
}

fn deferred_spawn(rt: &Arc<Runtime>, entity_id: i32, creature: bool, reason: i32) {
    let rt = rt.clone();
    let server = rt.server.clone();
    server.runtime.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        let Some(e) = entity_by_id(&rt.server, entity_id) else { return };
        let uuid = e.get_entity().entity_uuid;
        if PLUGIN_SPAWNED.lock().is_ok_and(|mut s| s.remove(&uuid)) {
            return;
        }
        let mut cancelled = false;
        if creature && rt.listening(EventKind::CreatureSpawn) && e.get_living_entity().is_some() {
            cancelled |= rt.call_timeout(move |h| h.fire(&HostEvent::CreatureSpawn { entity: uuid, reason })).await.is_some_and(|o| o.cancelled);
        }
        if !cancelled && rt.listening(EventKind::EntitySpawn) {
            cancelled |= rt.call_timeout(move |h| h.fire(&HostEvent::EntitySpawn { entity: uuid })).await.is_some_and(|o| o.cancelled);
        }
        if cancelled {
            e.get_entity().remove();
        }
    });
}

fn on_entity_spawn<'a>(rt: &'a Arc<Runtime>, ev: &'a mut EntitySpawnEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::EntitySpawn) || ev.entity_type == EntityType::PLAYER.id.to_string() {
            return;
        }
        deferred_spawn(rt, ev.entity_id, false, 0);
    })
}

fn spawn_reason_index(reason: &str) -> i32 {
    const REASONS: &[&str] = &["NATURAL", "JOCKEY", "CHUNK_GEN", "SPAWNER", "EGG", "SPAWNER_EGG", "LIGHTNING", "BUILD_SNOWMAN", "BUILD_IRONGOLEM", "BUILD_WITHER", "VILLAGE_DEFENSE", "VILLAGE_INVASION", "BREEDING", "SLIME_SPLIT", "REINFORCEMENTS", "NETHER_PORTAL", "DISPENSE_EGG", "INFECTION", "CURED", "OCELOT_BABY", "SILVERFISH_BLOCK", "MOUNT", "TRAP", "ENDER_PEARL", "SHOULDER_ENTITY", "DROWNED", "SHEARED", "EXPLOSION", "RAID", "PATROL", "BEEHIVE", "PIGLIN_ZOMBIFIED", "SPELL", "FROZEN", "METAMORPHOSIS", "DUPLICATION", "COMMAND", "ENCHANTMENT", "DEFAULT", "CUSTOM"];
    let upper = reason.to_ascii_uppercase();
    REASONS.iter().position(|r| *r == upper).unwrap_or(REASONS.len() - 2) as i32
}

fn on_creature_spawn<'a>(rt: &'a Arc<Runtime>, ev: &'a mut CreatureSpawnEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::CreatureSpawn) {
            return;
        }
        deferred_spawn(rt, ev.entity_id, true, spawn_reason_index(&ev.spawn_reason));
    })
}

fn on_inventory_open<'a>(rt: &'a Arc<Runtime>, ev: &'a mut InventoryOpenEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::InventoryOpen) {
            return;
        }
        let id = ev.player.gameprofile.id;
        if rt.call_timeout(move |h| h.fire(&HostEvent::InventoryOpen { player: id })).await.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

fn on_inventory_close<'a>(rt: &'a Arc<Runtime>, ev: &'a mut InventoryCloseEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening(EventKind::InventoryClose) {
            return;
        }
        let id = ev.player.gameprofile.id;
        let _ = rt.call_timeout(move |h| h.fire(&HostEvent::InventoryClose { player: id })).await;
    })
}

fn on_entity_death<'a>(rt: &'a Arc<Runtime>, ev: &'a mut EntityDeathEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("EntityDeathEvent") {
            return;
        }
        let Some(e) = entity_by_id(&rt.server, ev.entity_id) else { return };
        if e.get_player().is_some() {
            return;
        }
        let uuid = e.get_entity().entity_uuid;
        let exp = ev.dropped_exp;
        let source = e.get_living_entity().and_then(|l| l.get_last_damage_type()).map_or_else(
            || "generic".to_string(),
            |d| match d.message_id {
                "player" => "player_attack".to_string(),
                "mob" => "mob_attack".to_string(),
                other => crate::events::camel_to_snake(other),
            },
        );
        let args = vec![wire::entity(uuid), format!("#dmg:{source}"), "#empty:list".to_string(), wire::int(exp)];
        let Some(o) = rt.call_timeout(move |h| h.fire_named("EntityDeathEvent", &args)).await else { return };
        if let Some(v) = change_num(&o, "DroppedExp") {
            ev.dropped_exp = v as i32;
        }
    })
}

fn on_weather<'a>(rt: &'a Arc<Runtime>, ev: &'a mut WeatherChangeEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("WeatherChangeEvent") {
            return;
        }
        let args = vec![wire::world(&crate::names::world_name(&ev.world)), wire::boolean(ev.to_weather_state), en("NATURAL")];
        if rt.call_timeout(move |h| h.fire_named("WeatherChangeEvent", &args)).await.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

fn on_thunder<'a>(rt: &'a Arc<Runtime>, ev: &'a mut ThunderChangeEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("ThunderChangeEvent") {
            return;
        }
        let args = vec![wire::world(&crate::names::world_name(&ev.world)), wire::boolean(ev.to_thunder_state), en("NATURAL")];
        if rt.call_timeout(move |h| h.fire_named("ThunderChangeEvent", &args)).await.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

fn on_food<'a>(rt: &'a Arc<Runtime>, ev: &'a mut FoodLevelChangeEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("FoodLevelChangeEvent") {
            return;
        }
        let Some(e) = entity_by_id(&rt.server, ev.entity_id) else { return };
        let uuid = e.get_entity().entity_uuid;
        let args = vec![wire::entity(uuid), wire::int(i32::from(ev.food_level)), wire::null()];
        let Some(o) = rt.call_timeout(move |h| h.fire_named("FoodLevelChangeEvent", &args)).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(v) = change_num(&o, "FoodLevel") {
            ev.food_level = v.clamp(0.0, 20.0) as u8;
        }
    })
}

fn on_regain<'a>(rt: &'a Arc<Runtime>, ev: &'a mut EntityRegainHealthEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("EntityRegainHealthEvent") {
            return;
        }
        let Some(e) = entity_by_id(&rt.server, ev.entity_id) else { return };
        let uuid = e.get_entity().entity_uuid;
        let args = vec![wire::entity(uuid), wire::double(f64::from(ev.amount)), en("CUSTOM"), wire::boolean(false)];
        let Some(o) = rt.call_timeout(move |h| h.fire_named("EntityRegainHealthEvent", &args)).await else { return };
        if o.cancelled {
            ev.cancelled = true;
        } else if let Some(v) = change_num(&o, "Amount") {
            ev.amount = v as f32;
        }
    })
}

fn on_drop<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerDropItemEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("PlayerDropItemEvent") {
            return;
        }
        let key = ev.item_name.strip_prefix("minecraft:").unwrap_or(&ev.item_name).to_string();
        let Some(item) = Item::from_registry_key(&key) else { return };
        let player = ev.player.clone();
        let uuid = Uuid::new_v4();
        let entity = Entity::from_uuid(uuid, player.world(), player.position(), &EntityType::ITEM);
        let drop: Arc<dyn EntityBase> = Arc::new(ItemEntity::new(entity, ItemStack::new(ev.count.max(1), item)));
        if let Ok(mut p) = PENDING.lock() {
            p.insert(uuid, drop);
        }
        let args = vec![wire::entity(player.gameprofile.id), wire::entity(uuid)];
        let o = rt.call_timeout(move |h| h.fire_named("PlayerDropItemEvent", &args)).await;
        if let Ok(mut p) = PENDING.lock() {
            p.remove(&uuid);
        }
        if o.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

fn on_consume<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerItemConsumeEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("PlayerItemConsumeEvent") {
            return;
        }
        let player = ev.player.clone();
        let stack = player.inventory().held_item();
        let item = if stack.is_empty() { "{\"id\":\"minecraft:air\",\"count\":1}".to_string() } else { crate::items::stack_to_json(&stack) };
        let args = vec![wire::entity(player.gameprofile.id), wire::item(&item), en("HAND")];
        if rt.call_timeout(move |h| h.fire_named("PlayerItemConsumeEvent", &args)).await.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

fn on_bed<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerBedEnterEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("PlayerBedEnterEvent") {
            return;
        }
        let player = ev.player.clone();
        let p = ev.bed_pos.0;
        let args = vec![wire::entity(player.gameprofile.id), wire::block(&crate::names::world_name(&player.world()), p.x, p.y, p.z), en("OK"), en("BED_USE")];
        if rt.call_timeout(move |h| h.fire_named("PlayerBedEnterEvent", &args)).await.is_some_and(|o| o.cancelled) {
            ev.cancelled = true;
        }
    })
}

macro_rules! forward {
    ($ctx:expr, $rt:expr, $ty:ty, $f:expr) => {
        $ctx.register_event_blocking::<$ty, _>(Arc::new(Forward::<$ty> { rt: $rt.clone(), f: $f }), EventPriority::Normal)
    };
}

pub(crate) fn click_snbt(payload: &[u8]) -> Option<String> {
    let mut reader = NbtReadHelperJava::new(Cursor::new(payload));
    let id = reader.get_u8().ok()?;
    let tag = NbtTag::deserialize_data(&mut reader, id).ok()?;
    Some(crate::snbt::write(&tag))
}

fn on_dialog_click<'a>(rt: &'a Arc<Runtime>, ev: &'a mut DialogClickActionEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let args = [
            ev.player.gameprofile.id.to_string(),
            ev.id.clone(),
            ev.payload.as_deref().and_then(click_snbt).unwrap_or_default(),
        ];
        rt.call_timeout(move |h| h.dispatch_named("PlayerCustomClickEvent", &args)).await;
    })
}

pub fn register_all(ctx: &Context, rt: &Arc<Runtime>) {
    forward!(ctx, rt, PlayerConfigureEvent, crate::configure::on_configure);
    forward!(ctx, rt, PlayerConfigureClickEvent, crate::configure::on_click);
    forward!(ctx, rt, PlayerConfigureCloseEvent, crate::configure::on_close);
    forward!(ctx, rt, DialogClickActionEvent, on_dialog_click);
    forward!(ctx, rt, PlayerLoginEvent, on_login);
    forward!(ctx, rt, PlayerPreLoginEvent, on_pre_login);
    forward!(ctx, rt, ServerListPingEvent, on_ping);
    forward!(ctx, rt, WorldLoadEvent, on_world_load);
    forward!(ctx, rt, EntitySpawnEvent, on_entity_spawn);
    forward!(ctx, rt, CreatureSpawnEvent, on_creature_spawn);
    forward!(ctx, rt, InventoryOpenEvent, on_inventory_open);
    forward!(ctx, rt, InventoryCloseEvent, on_inventory_close);
    forward!(ctx, rt, EntityDeathEvent, on_entity_death);
    forward!(ctx, rt, WeatherChangeEvent, on_weather);
    forward!(ctx, rt, ThunderChangeEvent, on_thunder);
    forward!(ctx, rt, FoodLevelChangeEvent, on_food);
    forward!(ctx, rt, EntityRegainHealthEvent, on_regain);
    forward!(ctx, rt, PlayerDropItemEvent, on_drop);
    forward!(ctx, rt, PlayerItemConsumeEvent, on_consume);
    forward!(ctx, rt, PlayerBedEnterEvent, on_bed);
}
