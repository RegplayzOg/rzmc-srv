use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use pumpkin_core::entity::player::Player;
use uuid::Uuid;

use crate::runtime::Runtime;

static LEVELS: Mutex<Option<HashMap<Uuid, u8>>> = Mutex::new(None);

pub fn sync(rt: &Arc<Runtime>) {
    let players = rt.server.get_all_players();
    let mut changed = Vec::new();
    {
        let mut guard = LEVELS.lock().unwrap_or_else(PoisonError::into_inner);
        let levels = guard.get_or_insert_with(HashMap::new);
        levels.retain(|id, _| players.iter().any(|p| p.gameprofile.id == *id));
        for player in players {
            let level = player.permission_lvl.load() as u8;
            let previous = levels.insert(player.gameprofile.id, level);
            if previous != Some(level) {
                changed.push((player, previous.is_some()));
            }
        }
    }
    for (player, resend) in changed {
        recalculate(rt, player, resend);
    }
}

pub fn joined(rt: &Arc<Runtime>, player: &Arc<Player>) {
    LEVELS.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(player.gameprofile.id, player.permission_lvl.load() as u8);
    recalculate(rt, player.clone(), false);
}

fn recalculate(rt: &Arc<Runtime>, player: Arc<Player>, resend: bool) {
    let args = vec![player.gameprofile.id.to_string()];
    let Some(done) = rt.submit(move |h| {
        h.dispatch_named("RzmcPermissionsChanged", &args);
    }) else {
        return;
    };
    if !resend {
        return;
    }
    let server = rt.server.clone();
    rt.server.runtime.spawn(async move {
        if done.await.is_ok() {
            let dispatcher = server.command_dispatcher.load();
            player.set_permission_lvl(&server, player.permission_lvl.load(), &dispatcher);
        }
    });
}
