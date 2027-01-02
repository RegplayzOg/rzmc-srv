use crate::facade::{CommandSpec, ItemData, Location, LogLevel, MessageSlot, Sender, ServerFacade, ServerInt, ServerString};
use crate::raw::*;
use jni::objects::JClass;
use jni::sys::{jboolean, jclass, jdouble, jdoubleArray, jfloat, jint, jlong, jlongArray, jobject, jobjectArray, jstring};
use jni::{Env, NativeMethod, jni_str};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use uuid::Uuid;

pub const MAX_EVENT_KINDS: usize = 64;

static FACADE: RwLock<Option<Arc<dyn ServerFacade>>> = RwLock::new(None);
static STRING_CLASS: AtomicUsize = AtomicUsize::new(0);
static LISTENING: [AtomicBool; MAX_EVENT_KINDS] = [const { AtomicBool::new(false) }; MAX_EVENT_KINDS];
static INIT: OnceLock<()> = OnceLock::new();
static LISTEN_CLASSES: RwLock<Option<HashSet<String>>> = RwLock::new(None);
static LISTEN_ANY: AtomicBool = AtomicBool::new(false);

pub fn is_listening_class(name: &str) -> bool {
    LISTEN_ANY.load(Ordering::Relaxed) && LISTEN_CLASSES.read().unwrap().as_ref().is_some_and(|s| s.contains(name))
}

pub fn listening_classes() -> Vec<String> {
    LISTEN_CLASSES.read().unwrap().as_ref().map(|s| s.iter().cloned().collect()).unwrap_or_default()
}

pub fn install_facade(facade: Arc<dyn ServerFacade>) {
    *FACADE.write().unwrap() = Some(facade);
    INIT.get_or_init(|| ());
}

pub fn clear_facade() {
    *FACADE.write().unwrap() = None;
}

pub fn set_string_class(class: jclass) {
    STRING_CLASS.store(class as usize, Ordering::Release);
}

pub fn is_listening(kind: usize) -> bool {
    kind < MAX_EVENT_KINDS && LISTENING[kind].load(Ordering::Relaxed)
}

pub fn reset_listening() {
    *LISTEN_CLASSES.write().unwrap() = None;
    LISTEN_ANY.store(false, Ordering::Relaxed);
    for l in LISTENING.iter() {
        l.store(false, Ordering::Relaxed);
    }
}

fn facade() -> Arc<dyn ServerFacade> {
    match FACADE.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
        Some(facade) => facade.clone(),
        None => resume_unwind(Box::new("no facade installed")),
    }
}

fn uid(hi: jlong, lo: jlong) -> Uuid {
    Uuid::from_u64_pair(hi as u64, lo as u64)
}

fn string_class() -> jclass {
    STRING_CLASS.load(Ordering::Acquire) as jclass
}

macro_rules! guard {
    ($default:expr, $body:expr) => {
        catch_unwind(AssertUnwindSafe(|| $body)).unwrap_or($default)
    };
}

extern "system" fn n_log(env: RawEnv, _c: jclass, level: jint, msg: jstring) {
    guard!((), {
        let m = unsafe { get_string(env, msg) };
        facade().log(LogLevel::from_i32(level), &m);
    })
}

extern "system" fn n_server_string(env: RawEnv, _c: jclass, key: jint) -> jstring {
    guard!(ptr::null_mut(), {
        match ServerString::from_i32(key) {
            Some(k) => unsafe { new_string(env, &facade().server_string(k)) },
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_server_int(_env: RawEnv, _c: jclass, key: jint) -> jint {
    guard!(0, ServerInt::from_i32(key).map(|k| facade().server_int(k)).unwrap_or(0))
}

extern "system" fn n_set_listening(_env: RawEnv, _c: jclass, kind: jint, on: jboolean) {
    if (kind as usize) < MAX_EVENT_KINDS {
        LISTENING[kind as usize].store(on, Ordering::Relaxed);
    }
}

extern "system" fn n_set_listening_class(env: RawEnv, _c: jclass, name: jstring, on: jboolean) {
    guard!((), unsafe {
        let n = get_string(env, name);
        let mut g = LISTEN_CLASSES.write().unwrap();
        let set = g.get_or_insert_with(HashSet::new);
        if on {
            set.insert(n);
        } else {
            set.remove(&n);
        }
        LISTEN_ANY.store(!set.is_empty(), Ordering::Relaxed);
    })
}

extern "system" fn n_op(env: RawEnv, _c: jclass, name: jstring, args: jobjectArray) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        let n = get_string(env, name);
        let a = read_string_array(env, args);
        match facade().op(&n, &a) {
            Some(r) => new_string(env, &r),
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_register_command(env: RawEnv, _c: jclass, name: jstring, plugin: jstring, desc: jstring, usage: jstring, perm: jstring, aliases: jobjectArray) {
    guard!((), unsafe {
        let spec = CommandSpec {
            name: get_string(env, name),
            plugin: get_string(env, plugin),
            description: get_string(env, desc),
            usage: get_string(env, usage),
            permission: get_string(env, perm),
            aliases: read_string_array(env, aliases),
        };
        facade().register_command(spec);
    })
}

extern "system" fn n_unregister_commands(env: RawEnv, _c: jclass, plugin: jstring) {
    guard!((), unsafe { facade().unregister_commands(&get_string(env, plugin)) })
}

extern "system" fn n_dispatch_vanilla(env: RawEnv, _c: jclass, console: jboolean, hi: jlong, lo: jlong, line: jstring) -> jboolean {
    guard!(false, unsafe {
        let sender = if console { Sender::Console } else { Sender::Player(uid(hi, lo)) };
        jbool(facade().dispatch_vanilla(sender, &get_string(env, line)))
    })
}

extern "system" fn n_broadcast(env: RawEnv, _c: jclass, json: jstring) {
    guard!((), unsafe { facade().broadcast(&get_string(env, json)) })
}

extern "system" fn n_console_message(env: RawEnv, _c: jclass, json: jstring) {
    guard!((), unsafe { facade().console_message(&get_string(env, json)) })
}

extern "system" fn n_player_uuids(env: RawEnv, _c: jclass) -> jlongArray {
    guard!(ptr::null_mut(), unsafe {
        let mut flat = Vec::new();
        for id in facade().online_players() {
            let (hi, lo) = id.as_u64_pair();
            flat.push(hi as i64);
            flat.push(lo as i64);
        }
        new_long_array(env, &flat)
    })
}

extern "system" fn n_player_name(env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        match facade().player_name(uid(hi, lo)) {
            Some(n) => new_string(env, &n),
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_player_send(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, json: jstring, slot: jint) {
    guard!((), unsafe {
        let s = if slot == 1 { MessageSlot::ActionBar } else { MessageSlot::Chat };
        facade().player_send(uid(hi, lo), &get_string(env, json), s);
    })
}

extern "system" fn n_player_host_permission(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, perm: jstring) -> jboolean {
    guard!(false, unsafe { jbool(facade().player_host_permission(uid(hi, lo), &get_string(env, perm))) })
}

extern "system" fn n_player_is_op(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jboolean {
    guard!(false, jbool(facade().player_is_op(uid(hi, lo))))
}

extern "system" fn n_player_set_op(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong, op: jboolean) {
    guard!((), facade().player_set_op(uid(hi, lo), op))
}

extern "system" fn n_player_location(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, out: jdoubleArray) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        match facade().player_location(uid(hi, lo)) {
            Some(l) => {
                set_doubles(env, out, &[l.x, l.y, l.z, l.yaw as f64, l.pitch as f64]);
                new_string(env, &l.world)
            }
            None => ptr::null_mut(),
        }
    })
}

#[allow(clippy::too_many_arguments)]
extern "system" fn n_player_teleport(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, world: jstring, x: jdouble, y: jdouble, z: jdouble, yaw: jfloat, pitch: jfloat) -> jboolean {
    guard!(false, unsafe {
        let loc = Location { world: get_string(env, world), x, y, z, yaw, pitch };
        jbool(facade().player_teleport(uid(hi, lo), &loc))
    })
}

extern "system" fn n_player_game_mode(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jint {
    guard!(0, facade().player_game_mode(uid(hi, lo)))
}

extern "system" fn n_player_set_game_mode(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong, mode: jint) {
    guard!((), facade().player_set_game_mode(uid(hi, lo), mode))
}

extern "system" fn n_player_health(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jdouble {
    guard!(0.0, facade().player_health(uid(hi, lo)))
}

extern "system" fn n_player_set_health(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong, h: jdouble) {
    guard!((), facade().player_set_health(uid(hi, lo), h))
}

extern "system" fn n_player_food(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jint {
    guard!(0, facade().player_food(uid(hi, lo)))
}

extern "system" fn n_player_kick(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, json: jstring) {
    guard!((), unsafe { facade().player_kick(uid(hi, lo), &get_string(env, json)) })
}

extern "system" fn n_player_item_id(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, slot: jint) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        match facade().player_item(uid(hi, lo), slot) {
            Some(i) => new_string(env, &i.id),
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_player_item_count(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong, slot: jint) -> jint {
    guard!(0, facade().player_item(uid(hi, lo), slot).map(|i| i.count).unwrap_or(0))
}

extern "system" fn n_player_set_item(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, slot: jint, id: jstring, count: jint) {
    guard!((), unsafe {
        let id = get_string(env, id);
        let item = if count <= 0 || id == "minecraft:air" { None } else { Some(ItemData { id, count }) };
        facade().player_set_item(uid(hi, lo), slot, item);
    })
}

extern "system" fn n_player_held_slot(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jint {
    guard!(0, facade().player_held_slot(uid(hi, lo)))
}

extern "system" fn n_player_set_held_slot(_env: RawEnv, _c: jclass, hi: jlong, lo: jlong, slot: jint) {
    guard!((), facade().player_set_held_slot(uid(hi, lo), slot))
}

extern "system" fn n_player_address(env: RawEnv, _c: jclass, hi: jlong, lo: jlong) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        match facade().player_address(uid(hi, lo)) {
            Some(a) => new_string(env, &a),
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_world_names(env: RawEnv, _c: jclass) -> jobjectArray {
    guard!(ptr::null_mut(), unsafe { new_string_array(env, string_class(), &facade().world_names()) })
}

extern "system" fn n_block_state(env: RawEnv, _c: jclass, world: jstring, x: jint, y: jint, z: jint) -> jint {
    guard!(0, unsafe { facade().block_state(&get_string(env, world), x, y, z) as jint })
}

extern "system" fn n_set_block_state(env: RawEnv, _c: jclass, world: jstring, x: jint, y: jint, z: jint, state: jint) -> jboolean {
    guard!(false, unsafe { jbool(facade().set_block_state(&get_string(env, world), x, y, z, state as u32)) })
}

extern "system" fn n_state_name(env: RawEnv, _c: jclass, state: jint) -> jstring {
    guard!(ptr::null_mut(), unsafe { new_string(env, &facade().state_name(state as u32)) })
}

extern "system" fn n_state_from_name(env: RawEnv, _c: jclass, name: jstring) -> jint {
    guard!(-1, unsafe { facade().state_from_name(&get_string(env, name)).map(|s| s as jint).unwrap_or(-1) })
}

extern "system" fn n_default_state(env: RawEnv, _c: jclass, block: jstring) -> jint {
    guard!(-1, unsafe { facade().default_state(&get_string(env, block)).map(|s| s as jint).unwrap_or(-1) })
}

extern "system" fn n_world_time(env: RawEnv, _c: jclass, world: jstring) -> jlong {
    guard!(0, unsafe { facade().world_time(&get_string(env, world)) })
}

extern "system" fn n_set_world_time(env: RawEnv, _c: jclass, world: jstring, t: jlong) {
    guard!((), unsafe { facade().set_world_time(&get_string(env, world), t) })
}

extern "system" fn n_world_full_time(env: RawEnv, _c: jclass, world: jstring) -> jlong {
    guard!(0, unsafe { facade().world_full_time(&get_string(env, world)) })
}

extern "system" fn n_world_int(env: RawEnv, _c: jclass, world: jstring, key: jint) -> jint {
    guard!(0, unsafe {
        let w = get_string(env, world);
        let f = facade();
        match key {
            0 => f.world_height_range(&w).0,
            1 => f.world_height_range(&w).1,
            2 => f.world_sea_level(&w),
            3 => f.world_environment(&w),
            4 => f.world_weather(&w),
            _ => 0,
        }
    })
}

extern "system" fn n_highest_y(env: RawEnv, _c: jclass, world: jstring, x: jint, z: jint) -> jint {
    guard!(0, unsafe { facade().highest_block_y(&get_string(env, world), x, z) })
}

extern "system" fn n_world_spawn(env: RawEnv, _c: jclass, world: jstring, out: jdoubleArray) {
    guard!((), unsafe {
        let l = facade().world_spawn(&get_string(env, world));
        set_doubles(env, out, &[l.x, l.y, l.z, l.yaw as f64, l.pitch as f64]);
    })
}

extern "system" fn n_world_players(env: RawEnv, _c: jclass, world: jstring) -> jlongArray {
    guard!(ptr::null_mut(), unsafe {
        let mut flat = Vec::new();
        for id in facade().world_players(&get_string(env, world)) {
            let (hi, lo) = id.as_u64_pair();
            flat.push(hi as i64);
            flat.push(lo as i64);
        }
        new_long_array(env, &flat)
    })
}

extern "system" fn n_set_weather(env: RawEnv, _c: jclass, world: jstring, weather: jint) {
    guard!((), unsafe { facade().set_world_weather(&get_string(env, world), weather) })
}

extern "system" fn n_entity_info(env: RawEnv, _c: jclass, hi: jlong, lo: jlong, out: jdoubleArray) -> jstring {
    guard!(ptr::null_mut(), unsafe {
        match facade().entity_info(uid(hi, lo)) {
            Some(i) => {
                set_doubles(env, out, &[i.x, i.y, i.z, i.yaw as f64, i.pitch as f64, i.network_id as f64]);
                new_string(env, &format!("{}|{}", i.world, i.type_key))
            }
            None => ptr::null_mut(),
        }
    })
}

extern "system" fn n_registry_keys(env: RawEnv, _c: jclass, registry: jstring) -> jobjectArray {
    guard!(ptr::null_mut(), unsafe { new_string_array(env, string_class(), &facade().registry_keys(&get_string(env, registry))) })
}

unsafe fn direct_buffer<'a>(env: RawEnv, buffer: jobject) -> Option<&'a mut [u8]> {
    if buffer.is_null() {
        return None;
    }
    unsafe {
        let f = &(**env).v1_4;
        let address = (f.GetDirectBufferAddress)(env, buffer).cast::<u8>();
        let capacity = usize::try_from((f.GetDirectBufferCapacity)(env, buffer)).ok()?;
        (!address.is_null()).then(|| std::slice::from_raw_parts_mut(address, capacity))
    }
}

extern "system" fn n_net_poll(env: RawEnv, _c: jclass, out: jobject, timeout_ms: jlong) -> jint {
    guard!(crate::netq::POLL_STOPPED, unsafe {
        match direct_buffer(env, out) {
            Some(out) => {
                let timeout = u64::try_from(timeout_ms).ok().map(std::time::Duration::from_millis);
                crate::netq::global().poll(out, timeout)
            }
            None => crate::netq::POLL_STOPPED,
        }
    })
}

extern "system" fn n_net_push(env: RawEnv, _c: jclass, input: jobject, len: jint) -> jint {
    guard!(-1, unsafe {
        match direct_buffer(env, input).and_then(|b| b.get(..usize::try_from(len).ok()?)) {
            Some(input) => crate::netq::global().push(input),
            None => -1,
        }
    })
}

macro_rules! table {
    ($( $name:literal, $sig:literal, $f:expr );* $(;)?) => {
        unsafe {
            [ $( NativeMethod::from_raw_parts(jni_str!($name), jni_str!($sig), $f as *mut _) ),* ]
        }
    };
}

pub fn register(env: &mut Env, class: &JClass) -> Result<(), jni::errors::Error> {
    let methods = table! {
        "log", "(ILjava/lang/String;)V", n_log as extern "system" fn(RawEnv, jclass, jint, jstring);
        "serverString", "(I)Ljava/lang/String;", n_server_string as extern "system" fn(RawEnv, jclass, jint) -> jstring;
        "serverInt", "(I)I", n_server_int as extern "system" fn(RawEnv, jclass, jint) -> jint;
        "setListening", "(IZ)V", n_set_listening as extern "system" fn(RawEnv, jclass, jint, jboolean);
        "setListeningClass", "(Ljava/lang/String;Z)V", n_set_listening_class as extern "system" fn(RawEnv, jclass, jstring, jboolean);
        "op", "(Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/String;", n_op as extern "system" fn(RawEnv, jclass, jstring, jobjectArray) -> jstring;
        "registerCommand", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V", n_register_command as extern "system" fn(RawEnv, jclass, jstring, jstring, jstring, jstring, jstring, jobjectArray);
        "unregisterCommands", "(Ljava/lang/String;)V", n_unregister_commands as extern "system" fn(RawEnv, jclass, jstring);
        "dispatchVanilla", "(ZJJLjava/lang/String;)Z", n_dispatch_vanilla as extern "system" fn(RawEnv, jclass, jboolean, jlong, jlong, jstring) -> jboolean;
        "broadcast", "(Ljava/lang/String;)V", n_broadcast as extern "system" fn(RawEnv, jclass, jstring);
        "consoleMessage", "(Ljava/lang/String;)V", n_console_message as extern "system" fn(RawEnv, jclass, jstring);
        "playerUuids", "()[J", n_player_uuids as extern "system" fn(RawEnv, jclass) -> jlongArray;
        "playerName", "(JJ)Ljava/lang/String;", n_player_name as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jstring;
        "playerSend", "(JJLjava/lang/String;I)V", n_player_send as extern "system" fn(RawEnv, jclass, jlong, jlong, jstring, jint);
        "playerHostPermission", "(JJLjava/lang/String;)Z", n_player_host_permission as extern "system" fn(RawEnv, jclass, jlong, jlong, jstring) -> jboolean;
        "playerIsOp", "(JJ)Z", n_player_is_op as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jboolean;
        "playerSetOp", "(JJZ)V", n_player_set_op as extern "system" fn(RawEnv, jclass, jlong, jlong, jboolean);
        "playerLocation", "(JJ[D)Ljava/lang/String;", n_player_location as extern "system" fn(RawEnv, jclass, jlong, jlong, jdoubleArray) -> jstring;
        "playerTeleport", "(JJLjava/lang/String;DDDFF)Z", n_player_teleport as extern "system" fn(RawEnv, jclass, jlong, jlong, jstring, jdouble, jdouble, jdouble, jfloat, jfloat) -> jboolean;
        "playerGameMode", "(JJ)I", n_player_game_mode as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jint;
        "playerSetGameMode", "(JJI)V", n_player_set_game_mode as extern "system" fn(RawEnv, jclass, jlong, jlong, jint);
        "playerHealth", "(JJ)D", n_player_health as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jdouble;
        "playerSetHealth", "(JJD)V", n_player_set_health as extern "system" fn(RawEnv, jclass, jlong, jlong, jdouble);
        "playerFood", "(JJ)I", n_player_food as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jint;
        "playerKick", "(JJLjava/lang/String;)V", n_player_kick as extern "system" fn(RawEnv, jclass, jlong, jlong, jstring);
        "playerItemId", "(JJI)Ljava/lang/String;", n_player_item_id as extern "system" fn(RawEnv, jclass, jlong, jlong, jint) -> jstring;
        "playerItemCount", "(JJI)I", n_player_item_count as extern "system" fn(RawEnv, jclass, jlong, jlong, jint) -> jint;
        "playerSetItem", "(JJILjava/lang/String;I)V", n_player_set_item as extern "system" fn(RawEnv, jclass, jlong, jlong, jint, jstring, jint);
        "playerHeldSlot", "(JJ)I", n_player_held_slot as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jint;
        "playerSetHeldSlot", "(JJI)V", n_player_set_held_slot as extern "system" fn(RawEnv, jclass, jlong, jlong, jint);
        "playerAddress", "(JJ)Ljava/lang/String;", n_player_address as extern "system" fn(RawEnv, jclass, jlong, jlong) -> jstring;
        "worldNames", "()[Ljava/lang/String;", n_world_names as extern "system" fn(RawEnv, jclass) -> jobjectArray;
        "blockState", "(Ljava/lang/String;III)I", n_block_state as extern "system" fn(RawEnv, jclass, jstring, jint, jint, jint) -> jint;
        "setBlockState", "(Ljava/lang/String;IIII)Z", n_set_block_state as extern "system" fn(RawEnv, jclass, jstring, jint, jint, jint, jint) -> jboolean;
        "stateName", "(I)Ljava/lang/String;", n_state_name as extern "system" fn(RawEnv, jclass, jint) -> jstring;
        "stateFromName", "(Ljava/lang/String;)I", n_state_from_name as extern "system" fn(RawEnv, jclass, jstring) -> jint;
        "defaultState", "(Ljava/lang/String;)I", n_default_state as extern "system" fn(RawEnv, jclass, jstring) -> jint;
        "worldTime", "(Ljava/lang/String;)J", n_world_time as extern "system" fn(RawEnv, jclass, jstring) -> jlong;
        "setWorldTime", "(Ljava/lang/String;J)V", n_set_world_time as extern "system" fn(RawEnv, jclass, jstring, jlong);
        "worldFullTime", "(Ljava/lang/String;)J", n_world_full_time as extern "system" fn(RawEnv, jclass, jstring) -> jlong;
        "worldInt", "(Ljava/lang/String;I)I", n_world_int as extern "system" fn(RawEnv, jclass, jstring, jint) -> jint;
        "highestY", "(Ljava/lang/String;II)I", n_highest_y as extern "system" fn(RawEnv, jclass, jstring, jint, jint) -> jint;
        "worldSpawn", "(Ljava/lang/String;[D)V", n_world_spawn as extern "system" fn(RawEnv, jclass, jstring, jdoubleArray);
        "worldPlayers", "(Ljava/lang/String;)[J", n_world_players as extern "system" fn(RawEnv, jclass, jstring) -> jlongArray;
        "setWeather", "(Ljava/lang/String;I)V", n_set_weather as extern "system" fn(RawEnv, jclass, jstring, jint);
        "entityInfo", "(JJ[D)Ljava/lang/String;", n_entity_info as extern "system" fn(RawEnv, jclass, jlong, jlong, jdoubleArray) -> jstring;
        "registryKeys", "(Ljava/lang/String;)[Ljava/lang/String;", n_registry_keys as extern "system" fn(RawEnv, jclass, jstring) -> jobjectArray;
        "netPoll", "(Ljava/nio/ByteBuffer;J)I", n_net_poll as extern "system" fn(RawEnv, jclass, jobject, jlong) -> jint;
        "netPush", "(Ljava/nio/ByteBuffer;I)I", n_net_push as extern "system" fn(RawEnv, jclass, jobject, jint) -> jint;
    };
    unsafe { env.register_native_methods(class, &methods) }
}
