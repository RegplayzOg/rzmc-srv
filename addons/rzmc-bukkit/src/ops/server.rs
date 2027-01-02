use std::sync::atomic::Ordering;

use super::{Call, Table};
use crate::codec::*;
use crate::facade::game_mode_index;

pub fn register(t: &mut Table) {
    t.call("server", "getDefaultGameMode", |f, _| {
        let mode = f.server.defaultgamemode.lock().map(|g| g.gamemode).unwrap_or(f.server.basic_config.default_gamemode);
        ret_enum("GameMode", super::common::mode_name(game_mode_index(mode)))
    });
    t.call("server", "getAllowEnd", |f, _| ret_bool(f.server.basic_config.allow_end));
    t.call("server", "getAllowNether", |f, _| ret_bool(f.server.basic_config.allow_nether));
    t.call("server", "getAllowFlight", |_, _| ret_bool(true));
    t.call("server", "getGenerateStructures", |_, _| ret_bool(true));
    t.call("server", "isHardcore", |f, _| ret_bool(f.server.basic_config.hardcore));
    t.call("server", "isPaused", |_, _| ret_bool(false));
    t.call("server", "isTickingWorlds", |_, _| ret_bool(true));
    t.call("server", "isLoggingIPs", |_, _| ret_bool(false));
    t.call("server", "getSpawnRadius", |_, _| ret_int(16));
    t.call("server", "getMaxWorldSize", |_, _| ret_int(29_999_984));
    t.call("server", "getIdleTimeout", |f, _| ret_int(i64::from(f.server.player_idle_timeout.load(Ordering::Relaxed))));
    t.call("server", "getTPS", |f, _| {
        let tps = f.server.get_tps();
        Some(format!("A[\"d{tps}\",\"d{tps}\",\"d{tps}\"]"))
    });
    t.call("server", "getAverageTickTime", |f, _| ret_double(f.server.get_mspt()));
    t.call("server", "hasWhitelist", |f, _| ret_bool(f.server.white_list.load(Ordering::Relaxed)));
    t.call("server", "isWhitelistEnforced", |f, _| ret_bool(f.server.white_list.load(Ordering::Relaxed)));
    t.call("server", "getName", |_, _| ret_str("Pumpkin"));
    t.call("server", "getMaxPlayers", |f, _| ret_int(f.server.advanced_config.networking.java.max_players as i64));
    t.call("server", "getMotd", |f, _| ret_str(&f.server.advanced_config.networking.java.motd));
    t.call("server", "getPort", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.address.port())));
    t.call("server", "getIp", |f, _| ret_str(&f.server.advanced_config.networking.java.address.ip().to_string()));
    t.call("server", "getOnlineMode", |f, _| ret_bool(f.server.advanced_config.networking.java.online_mode));
    t.call("server", "getViewDistance", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.view_distance.get())));
    t.call("server", "getSimulationDistance", |f, _| ret_int(i64::from(f.server.advanced_config.networking.java.simulation_distance.get())));
    t.call("server", "getMinecraftVersion", |_, _| ret_str(&pumpkin_data::packet::CURRENT_MC_VERSION.to_string()));
    t.call("server", "getCurrentTick", |f, _| ret_int(f.server.tick_count.load(Ordering::Relaxed) as i64));
    t.call("server", "shutdown", |f, _| {
        f.console_command("stop");
        ret_unit()
    });
    t.call("server", "reloadWhitelist", |_, _| ret_unit());
    t.call("server", "setWhitelist", |f, c: &Call| {
        f.server.white_list.store(boolean(c.arg(0))?, Ordering::Relaxed);
        ret_unit()
    });
    t.call("server", "getOnlinePlayers", |f, _| {
        let ids: Vec<String> = f.server.get_all_players().iter().map(|p| format!("E{}", p.gameprofile.id)).collect();
        ret_list(&ids)
    });
    t.call("server", "setDefaultGameMode", |f, c| {
        let idx = super::common::mode_index(enum_name(c.arg(0))?)?;
        let mode = match idx {
            1 => pumpkin_util::GameMode::Creative,
            2 => pumpkin_util::GameMode::Adventure,
            3 => pumpkin_util::GameMode::Spectator,
            _ => pumpkin_util::GameMode::Survival,
        };
        if let Ok(mut g) = f.server.defaultgamemode.lock() {
            g.gamemode = mode;
        }
        ret_unit()
    });
}

