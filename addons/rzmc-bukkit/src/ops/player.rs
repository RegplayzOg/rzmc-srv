use std::sync::atomic::Ordering;

use pumpkin_core::entity::EntityBase;
use pumpkin_core::entity::player::{PlayerWeather, TitleMode};
use pumpkin_data::particle::Particle;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::IdOr;
use pumpkin_protocol::java::client::dialog::DialogNBT;
use pumpkin_protocol::java::client::play::{CPlayClearDialog, CPlayShowDialog};
use pumpkin_data::sound::SoundCategory;
use pumpkin_util::GameMode;
use pumpkin_util::math::experience;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use uuid::Uuid;

use rzmc_plugin_host::ServerFacade;

use super::Table;
use super::common::*;
use crate::codec::*;
use crate::facade::game_mode_index;

fn game_mode(i: i32) -> GameMode {
    match i {
        1 => GameMode::Creative,
        2 => GameMode::Adventure,
        3 => GameMode::Spectator,
        _ => GameMode::Survival,
    }
}

fn valid_speed(v: f32) -> bool {
    v.is_finite() && (-1.0..=1.0).contains(&v)
}

fn total_experience(level: i32, points: i32) -> i32 {
    experience::points_to_level(level) + points
}

pub fn register(t: &mut Table) {
    t.call("entity", "getPlayer", |f, c| {
        let p = player(f, c)?;
        ret_entity(p.gameprofile.id)
    });
    t.call("entity", "isOnline", |f, c| ret_bool(player(f, c).is_some()));
    t.call("entity", "isConnected", |f, c| ret_bool(player(f, c).is_some()));
    t.call("entity", "getAllowFlight", |f, c| ret_bool(player(f, c)?.abilities.lock().ok()?.allow_flying));
    t.call("entity", "setAllowFlight", |f, c| {
        let p = player(f, c)?;
        let v = boolean(c.arg(0))?;
        if !v {
            p.set_flying(false);
        }
        p.set_allow_flight(v);
        ret_unit()
    });
    t.call("entity", "isFlying", |f, c| ret_bool(player(f, c)?.is_flying()));
    t.call("entity", "setFlying", |f, c| {
        let p = player(f, c)?;
        let v = boolean(c.arg(0))?;
        if v && !p.abilities.lock().ok()?.allow_flying {
            return ret_unit();
        }
        p.set_flying(v);
        ret_unit()
    });
    t.call("entity", "getFlySpeed", |f, c| ret_float(player(f, c)?.abilities.lock().ok()?.fly_speed * 2.0));
    t.call("entity", "setFlySpeed", |f, c| {
        let p = player(f, c)?;
        let v = float(c.arg(0))?;
        if valid_speed(v) {
            p.set_fly_speed(v / 2.0);
        }
        ret_unit()
    });
    t.call("entity", "getWalkSpeed", |f, c| ret_float(player(f, c)?.abilities.lock().ok()?.walk_speed * 2.0));
    t.call("entity", "setWalkSpeed", |f, c| {
        let p = player(f, c)?;
        let v = float(c.arg(0))?;
        if valid_speed(v) {
            p.set_walk_speed(v / 2.0);
        }
        ret_unit()
    });
    t.call("entity", "getGameMode", |f, c| ret_enum("GameMode", mode_name(game_mode_index(player(f, c)?.gamemode.load()))));
    t.call("entity", "setGameMode", |f, c| {
        let p = player(f, c)?;
        p.set_gamemode(game_mode(mode_index(enum_name(c.arg(0))?)?));
        ret_unit()
    });
    t.call("entity", "getPreviousGameMode", |f, c| match player(f, c)?.previous_gamemode.load() {
        Some(m) => ret_enum("GameMode", mode_name(game_mode_index(m))),
        None => ret_null(),
    });
    t.call("entity", "getFoodLevel", |f, c| ret_int(i64::from(player(f, c)?.hunger_manager.level.load())));
    t.call("entity", "setFoodLevel", |f, c| {
        let p = player(f, c)?;
        p.set_food_level(int(c.arg(0))?.clamp(0, 20) as u8);
        ret_unit()
    });
    t.call("entity", "getSaturation", |f, c| ret_float(player(f, c)?.get_saturation()));
    t.call("entity", "setSaturation", |f, c| {
        player(f, c)?.set_saturation(float(c.arg(0))?.clamp(0.0, 20.0));
        ret_unit()
    });
    t.call("entity", "getExhaustion", |f, c| ret_float(player(f, c)?.get_exhaustion()));
    t.call("entity", "setExhaustion", |f, c| {
        player(f, c)?.set_exhaustion(float(c.arg(0))?.clamp(0.0, 40.0));
        ret_unit()
    });
    t.call("entity", "sendHealthUpdate", |f, c| {
        player(f, c)?.send_health();
        ret_unit()
    });
    t.call("entity", "getExp", |f, c| ret_float(player(f, c)?.get_experience_progress()));
    t.call("entity", "setExp", |f, c| {
        let p = player(f, c)?;
        let v = float(c.arg(0))?;
        if (0.0..=1.0).contains(&v) {
            p.set_experience_progress(v);
        }
        ret_unit()
    });
    t.call("entity", "getLevel", |f, c| ret_int(i64::from(player(f, c)?.get_experience_level())));
    t.call("entity", "setLevel", |f, c| {
        player(f, c)?.set_experience_level(int(c.arg(0))?.max(0), true);
        ret_unit()
    });
    t.call("entity", "getTotalExperience", |f, c| {
        let p = player(f, c)?;
        ret_int(i64::from(total_experience(p.get_experience_level(), p.get_total_experience())))
    });
    t.call("entity", "setTotalExperience", |f, c| {
        let p = player(f, c)?;
        let (level, points) = experience::total_to_level_and_points(int(c.arg(0))?.max(0));
        p.set_experience(level, experience::progress_in_level(points, level), points);
        ret_unit()
    });
    t.call("entity", "setExperienceLevelAndProgress", |f, c| {
        let p = player(f, c)?;
        let (level, points) = experience::total_to_level_and_points(int(c.arg(0))?.max(0));
        p.set_experience(level, experience::progress_in_level(points, level), points);
        ret_unit()
    });
    t.call("entity", "giveExp", |f, c| {
        player(f, c)?.add_experience(int(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "giveExpLevels", |f, c| {
        player(f, c)?.add_levels(int(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "getExpToLevel", |f, c| ret_int(i64::from(experience::points_in_level(player(f, c)?.get_experience_level()))));
    t.call("entity", "getExperiencePointsNeededForNextLevel", |f, c| ret_int(i64::from(experience::points_in_level(player(f, c)?.get_experience_level()))));
    t.call("entity", "calculateTotalExperiencePoints", |f, c| {
        let p = player(f, c)?;
        let level = p.get_experience_level();
        let extra = (p.get_experience_progress() * experience::points_in_level(level) as f32).round() as i32;
        ret_int(i64::from(experience::points_to_level(level) + extra))
    });
    t.call("entity", "isSprinting", |f, c| ret_bool(player(f, c)?.get_entity().is_sprinting()));
    t.call("entity", "setSprinting", |f, c| {
        player(f, c)?.set_sprinting(boolean(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "getPing", |f, c| ret_int(i64::from(player(f, c)?.tab_list_latency.load(Ordering::Relaxed))));
    t.call("entity", "getPlayerTime", |f, c| {
        let p = player(f, c)?;
        let world = p.world();
        let base = world.level_time.lock().map_or(0, |t| t.time_of_day);
        ret_long(p.client_time_of_day(base))
    });
    t.call("entity", "getPlayerTimeOffset", |f, c| {
        let p = player(f, c)?;
        let world = p.world();
        let base = world.level_time.lock().map_or(0, |t| t.time_of_day);
        match p.get_player_time() {
            Some(time) if !p.is_player_time_relative() => ret_long(time as i64 - base.rem_euclid(24000)),
            Some(time) => ret_long(time as i64),
            None => ret_long(0),
        }
    });
    t.call("entity", "isPlayerTimeRelative", |f, c| ret_bool(player(f, c)?.is_player_time_relative()));
    t.call("entity", "setPlayerTime", |f, c| {
        let p = player(f, c)?;
        let time = long(c.arg(0))?.max(0) as u64;
        p.set_player_time(time, boolean(c.arg(1)).unwrap_or(true));
        ret_unit()
    });
    t.call("entity", "resetPlayerTime", |f, c| {
        player(f, c)?.reset_player_time();
        ret_unit()
    });
    t.call("entity", "setPlayerWeather", |f, c| {
        let p = player(f, c)?;
        let name = enum_name(c.arg(0))?;
        p.set_player_weather(if name == "DOWNFALL" { PlayerWeather::Downfall } else { PlayerWeather::Clear });
        ret_unit()
    });
    t.call("entity", "getPlayerWeather", |f, c| match player(f, c)?.get_player_weather() {
        Some(PlayerWeather::Downfall) => ret_enum("WeatherType", "DOWNFALL"),
        Some(PlayerWeather::Clear) => ret_enum("WeatherType", "CLEAR"),
        None => ret_null(),
    });
    t.call("entity", "resetPlayerWeather", |f, c| {
        player(f, c)?.reset_player_weather();
        ret_unit()
    });
    t.call("entity", "sendHurtAnimation", |f, c| {
        player(f, c)?.send_hurt_animation(float(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "isSleepingIgnored", |f, c| {
        player(f, c)?;
        ret_bool(false)
    });
    t.call("entity", "isDeeplySleeping", |f, c| ret_bool(player(f, c)?.get_sleep_timer() >= 100));
    t.call("entity", "getSleepTicks", |f, c| ret_int(i64::from(player(f, c)?.get_sleep_timer())));
    t.call("entity", "wakeup", |f, c| {
        let p = player(f, c)?;
        if p.is_sleeping() {
            p.stop_sleep_in_bed(true, true);
        }
        ret_unit()
    });
    t.call("entity", "chat", |f, c| {
        let p = player(f, c)?;
        let msg = string(c.arg(0))?;
        if let Some(cmd) = msg.strip_prefix('/') {
            f.server.command_dispatcher.load().handle_command(&p.get_command_source(&f.server), cmd);
        } else {
            f.console_command(&format!("say {msg}"));
        }
        ret_unit()
    });
    t.call("entity", "performCommand", |f, c| {
        let p = player(f, c)?;
        let line = string(c.arg(0))?.trim_start_matches('/').to_string();
        f.server.command_dispatcher.load().handle_command(&p.get_command_source(&f.server), &line);
        ret_bool(true)
    });
    t.call("entity", "sendRawMessage", |f, c| {
        let p = player(f, c)?;
        let idx = c.args.len().checked_sub(1)?;
        p.send_system_message(&TextComponent::from_legacy_string(string(c.arg(idx))?));
        ret_unit()
    });
    t.call("entity", "sendActionBar", |f, c| {
        let p = player(f, c)?;
        let text = if c.args.len() >= 2 {
            let alt = string(c.arg(0))?.chars().next()?;
            TextComponent::from_legacy_string_with_code(string(c.arg(1))?, alt)
        } else {
            text_arg(c.arg(0))?
        };
        p.send_system_message_raw(&text, true);
        ret_unit()
    });
    t.call("entity", "sendTitle", |f, c| {
        let p = player(f, c)?;
        let title = text_arg(c.arg(0))?;
        let sub = if is_null(c.arg(1)) { TextComponent::text("") } else { text_arg(c.arg(1))? };
        let (i, s, o) = if c.args.len() >= 5 { (int(c.arg(2))?, int(c.arg(3))?, int(c.arg(4))?) } else { (10, 70, 20) };
        p.send_title_animation(i, s, o);
        p.show_title(&sub, &TitleMode::SubTitle);
        p.show_title(&title, &TitleMode::Title);
        ret_unit()
    });
    t.call("entity", "hideTitle", |f, c| {
        let p = player(f, c)?;
        p.show_title(&TextComponent::text(""), &TitleMode::Title);
        ret_unit()
    });
    t.call("entity", "resetTitle", |f, c| {
        let p = player(f, c)?;
        p.show_title(&TextComponent::text(""), &TitleMode::Title);
        p.show_title(&TextComponent::text(""), &TitleMode::SubTitle);
        p.send_title_animation(10, 70, 20);
        ret_unit()
    });
    t.call("entity", "setTitleTimes", |f, c| {
        player(f, c)?.send_title_animation(int(c.arg(0))?, int(c.arg(1))?, int(c.arg(2))?);
        ret_unit()
    });
    t.call("entity", "setPlayerListHeader", |f, c| {
        let p = player(f, c)?;
        p.set_tab_list_header_footer(&text_arg(c.arg(0))?, &TextComponent::text(""));
        ret_unit()
    });
    t.call("entity", "setPlayerListFooter", |f, c| {
        let p = player(f, c)?;
        p.set_tab_list_header_footer(&TextComponent::text(""), &text_arg(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "setPlayerListHeaderFooter", |f, c| {
        let p = player(f, c)?;
        p.set_tab_list_header_footer(&text_arg(c.arg(0))?, &text_arg(c.arg(1))?);
        ret_unit()
    });
    t.call("entity", "getPlayerListName", |f, c| {
        let p = player(f, c)?;
        let name = p.get_tab_list_name();
        ret_str(&name.map_or_else(|| p.gameprofile.name.clone(), |n| n.get_text()))
    });
    t.call("entity", "displayName", |f, c| {
        let p = player(f, c)?;
        let name = p.display_name.lock().ok()?.clone().unwrap_or_else(|| TextComponent::text(p.gameprofile.name.clone()));
        ret_component(&name)
    });
    t.call("entity", "getDisplayName", |f, c| {
        let p = player(f, c)?;
        let name = p.display_name.lock().ok()?.clone();
        match name {
            Some(n) => ret_str(&n.to_legacy_string(pumpkin_util::translation::Locale::EnUs)),
            None => ret_str(&p.gameprofile.name),
        }
    });
    t.call("entity", "setDisplayName", |f, c| {
        let p = player(f, c)?;
        p.set_display_name(if is_null(c.arg(0)) { None } else { Some(text_arg(c.arg(0))?) });
        ret_unit()
    });
    t.call("entity", "setPlayerListName", |f, c| {
        let p = player(f, c)?;
        p.set_tab_list_name(if is_null(c.arg(0)) { None } else { Some(text_arg(c.arg(0))?) });
        ret_unit()
    });
    t.call("entity", "playerListName", |f, c| {
        let p = player(f, c)?;
        ret_opt_component(p.get_tab_list_name().as_ref())
    });
    t.call("entity", "setPlayerListOrder", |f, c| {
        player(f, c)?.set_tab_list_order(int(c.arg(0))?);
        ret_unit()
    });
    t.call("entity", "listPlayer", |f, c| {
        player(f, c)?.set_tab_list_listed(true);
        ret_unit()
    });
    t.call("entity", "unlistPlayer", |f, c| {
        player(f, c)?.set_tab_list_listed(false);
        ret_unit()
    });
    t.call("entity", "hidePlayer", |f, c| {
        let p = player(f, c)?;
        let target = uuid(c.arg(c.args.len().saturating_sub(1)))?;
        if target != p.gameprofile.id {
            p.hide_player(target);
        }
        ret_unit()
    });
    t.call("entity", "hideEntity", |f, c| {
        let p = player(f, c)?;
        let target = uuid(c.arg(c.args.len().saturating_sub(1)))?;
        if target != p.gameprofile.id {
            p.hide_player(target);
        }
        ret_unit()
    });
    t.call("entity", "showPlayer", |f, c| {
        let p = player(f, c)?;
        p.show_player(uuid(c.arg(c.args.len().saturating_sub(1)))?);
        ret_unit()
    });
    t.call("entity", "showEntity", |f, c| {
        let p = player(f, c)?;
        p.show_player(uuid(c.arg(c.args.len().saturating_sub(1)))?);
        ret_unit()
    });
    t.call("entity", "canSee", |f, c| {
        let p = player(f, c)?;
        ret_bool(p.can_see(&uuid(c.arg(0))?))
    });
    t.call("entity", "transfer", |f, c| {
        let p = player(f, c)?;
        p.transfer(string(c.arg(0))?, u16::try_from(int(c.arg(1))?).ok()?);
        ret_bool(true)
    });
    t.call("entity", "setSpectatorTarget", |f, c| {
        let p = player(f, c)?;
        if is_null(c.arg(0)) {
            p.reset_camera();
        } else if let Some(e) = find_entity(f, uuid(c.arg(0))?) {
            p.set_camera_entity_id(e.get_entity().entity_id);
        }
        ret_unit()
    });
    t.call("entity", "setCompassTarget", |f, c| {
        let p = player(f, c)?;
        let loc = location(c.arg(0))?;
        p.set_compass_target(BlockPos(Vector3::new(loc.x.floor() as i32, loc.y.floor() as i32, loc.z.floor() as i32)));
        ret_unit()
    });
    t.call("entity", "getCompassTarget", |f, c| {
        let p = player(f, c)?;
        let pos = p.get_compass_target().unwrap_or_else(|| BlockPos(Vector3::new(0, 64, 0)));
        ret_loc(&Loc { world: crate::names::world_name(&p.world()), x: f64::from(pos.0.x), y: f64::from(pos.0.y), z: f64::from(pos.0.z), yaw: 0.0, pitch: 0.0 })
    });
    t.call("entity", "resetIdleDuration", |f, c| {
        player(f, c)?.update_last_action_time();
        ret_unit()
    });
    t.call("entity", "setRespawnLocation", |f, c| {
        let p = player(f, c)?;
        let loc = location(c.arg(0))?;
        p.set_respawn_location(BlockPos(Vector3::new(loc.x.floor() as i32, loc.y.floor() as i32, loc.z.floor() as i32)));
        ret_unit()
    });
    t.call("entity", "hasPlayedBefore", |f, c| {
        player(f, c)?;
        ret_bool(true)
    });
    t.call("entity", "isBlocking", |f, c| ret_bool(player(f, c)?.living_entity.is_blocking()));
    t.call("entity", "isHandRaised", |f, c| ret_bool(player(f, c)?.living_entity.is_blocking()));
    t.call("entity", "getCooldown", |f, c| {
        let p = player(f, c)?;
        let key = strip_ns(material(c.arg(0))?).to_ascii_lowercase();
        ret_int(i64::from(p.get_item_cooldown(&key).unwrap_or(0)))
    });
    t.call("entity", "hasCooldown", |f, c| {
        let p = player(f, c)?;
        ret_bool(p.has_item_cooldown(&strip_ns(material(c.arg(0))?).to_ascii_lowercase()))
    });
    t.call("entity", "setCooldown", |f, c| {
        let p = player(f, c)?;
        p.set_item_cooldown(&strip_ns(material(c.arg(0))?).to_ascii_lowercase(), int(c.arg(1))?);
        ret_unit()
    });
    t.call("entity", "spawnParticle", |f, c| {
        let p = player(f, c)?;
        let name = strip_ns(enum_name(c.arg(0)).or_else(|| key(c.arg(0)))?).to_ascii_lowercase();
        let particle = Particle::from_name(&name)?;
        let (loc, rest) = match location(c.arg(1)) {
            Some(l) => (pos_of(&l), 2),
            None => (Vector3::new(double(c.arg(1))?, double(c.arg(2))?, double(c.arg(3))?), 4),
        };
        let count = int(c.arg(rest)).unwrap_or(1).max(0) as u32;
        let off = Vector3::new(float(c.arg(rest + 1)).unwrap_or(0.0), float(c.arg(rest + 2)).unwrap_or(0.0), float(c.arg(rest + 3)).unwrap_or(0.0));
        let extra = float(c.arg(rest + 4)).unwrap_or(0.0);
        p.spawn_particles(particle, loc, count, off, extra);
        ret_unit()
    });
    t.call("entity", "sendBlockChange", |f, c| {
        let p = player(f, c)?;
        let loc = location(c.arg(0))?;
        let state = f.state_from_name(&strip_ns_state(key(c.arg(1)).or_else(|| material(c.arg(1)))?))?;
        p.send_block_change(BlockPos(Vector3::new(loc.x.floor() as i32, loc.y.floor() as i32, loc.z.floor() as i32)), state as u16);
        ret_unit()
    });
    t.named("player.show_dialog", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let dialog = a.get(1)?;
        if let Some(name) = dialog.strip_prefix('#') {
            let id = f.server.datapack_manager.get_dynamic_registry_raw_id("minecraft:dialog", name)?;
            p.try_send_client_packet(&CPlayShowDialog::new(IdOr::Id(u16::try_from(id).ok()?)));
        } else {
            let NbtTag::Compound(compound) = crate::snbt::parse(dialog)? else { return None };
            p.try_send_client_packet(&CPlayShowDialog::new(IdOr::Value(DialogNBT::from_nbt(&compound))));
        }
        ret_unit()
    });
    t.named("player.close_dialog", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        p.try_send_client_packet(&CPlayClearDialog::new());
        ret_unit()
    });
    t.named("player.title", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let title = crate::facade::component(a.get(1)?);
        let sub = crate::facade::component(a.get(2)?);
        p.send_title_animation(a.get(3)?.parse().ok()?, a.get(4)?.parse().ok()?, a.get(5)?.parse().ok()?);
        p.show_title(&sub, &TitleMode::SubTitle);
        p.show_title(&title, &TitleMode::Title);
        ret_unit()
    });
    t.named("player.title_part", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let value = a.get(2)?;
        match a.get(1)?.as_str() {
            "title" => p.show_title(&crate::facade::component(value), &TitleMode::Title),
            "subtitle" => p.show_title(&crate::facade::component(value), &TitleMode::SubTitle),
            "times" => {
                let mut it = value.split(',').map(|v| v.trim().parse::<i32>());
                p.send_title_animation(it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
            }
            _ => return None,
        }
        ret_unit()
    });
    t.named("player.title_clear", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        p.show_title(&TextComponent::text(""), &TitleMode::Title);
        p.show_title(&TextComponent::text(""), &TitleMode::SubTitle);
        if a.get(1).is_some_and(|s| s == "true") {
            p.send_title_animation(10, 70, 20);
        }
        ret_unit()
    });
    t.named("player.tab_list", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let h = a.get(1).filter(|s| !s.is_empty()).map_or_else(|| TextComponent::text(""), |s| crate::facade::component(s));
        let ft = a.get(2).filter(|s| !s.is_empty()).map_or_else(|| TextComponent::text(""), |s| crate::facade::component(s));
        p.set_tab_list_header_footer(&h, &ft);
        ret_unit()
    });
    t.named("player.sound", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let name = a.get(1)?;
        let cat = SoundCategory::from_name(&a.get(2)?.to_ascii_lowercase()).unwrap_or(SoundCategory::Master);
        let vol: f32 = a.get(3)?.parse().ok()?;
        let pitch: f32 = a.get(4)?.parse().ok()?;
        let pos = Vector3::new(a.get(5)?.parse().ok()?, a.get(6)?.parse().ok()?, a.get(7)?.parse().ok()?);
        p.play_custom_sound(name, cat, &pos, vol, pitch);
        ret_unit()
    });
    t.named("player.stop_sound", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let id = a.get(1).filter(|s| !s.is_empty()).map(|s| s.as_str().into());
        let cat = a.get(2).filter(|s| !s.is_empty()).and_then(|s| SoundCategory::from_name(&s.to_ascii_lowercase()));
        p.stop_sound(id, cat);
        ret_unit()
    });
}

fn strip_ns_state(s: &str) -> String {
    if s.contains(':') { s.to_string() } else { format!("minecraft:{}", s.to_ascii_lowercase()) }
}
