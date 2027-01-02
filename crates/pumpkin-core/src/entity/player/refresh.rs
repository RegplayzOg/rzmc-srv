use std::sync::Arc;
use std::sync::atomic::Ordering;

use pumpkin_protocol::java::client::play::{
    CPlayerInfoUpdate, CRemovePlayerInfo, CRespawn, CSetSelectedSlot, InitChat, PlayerAction,
    PlayerInfoFlags, PlayerSpawnData,
};

use pumpkin_inventory::screen_handler::InventoryPlayer;

use super::Player;

impl Player {
    pub async fn refresh_profile(self: &Arc<Self>) {
        let world = self.world();
        let Some(server) = world.server.upgrade() else {
            return;
        };
        let id = self.gameprofile.id;
        let entity_id = self.entity_id();
        let tracked = world.entity_tracker.get_tracked_entity(entity_id);
        let viewers: Vec<Arc<Player>> = world
            .players
            .load()
            .iter()
            .filter(|viewer| {
                viewer.gameprofile.id != id
                    && tracked.as_ref().is_some_and(|t| t.is_seen_by(&viewer.gameprofile.id))
            })
            .cloned()
            .collect();
        if let Some(tracked) = &tracked {
            for viewer in &viewers {
                tracked.remove_player(viewer);
            }
        }
        let ids = [id];
        for other in server.get_all_players() {
            other.try_send_client_packet(&CRemovePlayerInfo::new(&ids));
        }
        world.broadcast_new_player(self, None);
        self.broadcast_chat_session(&server);
        if let Some(tracked) = &tracked {
            for viewer in &viewers {
                tracked.update_player(viewer, &world);
            }
        }
        if self.client.java().is_some() && !self.living_entity.entity.is_removed() {
            self.respawn_in_place().await;
        }
    }

    fn broadcast_chat_session(&self, server: &crate::server::Server) {
        let chat = {
            let session = self
                .chat_session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (!session.public_key.is_empty() && !session.signature.is_empty()).then(|| InitChat {
                session_id: session.session_id,
                expires_at: session.expires_at,
                public_key: session.public_key.clone(),
                signature: session.signature.clone(),
            })
        };
        let Some(chat) = chat else {
            return;
        };
        server.broadcast_player_info(&CPlayerInfoUpdate::new(
            PlayerInfoFlags::INITIALIZE_CHAT.bits(),
            &[pumpkin_protocol::java::client::play::Player {
                uuid: self.gameprofile.id,
                actions: &[PlayerAction::InitializeChat(Some(chat))],
            }],
        ));
    }

    async fn respawn_in_place(self: &Arc<Self>) {
        let world = self.world();
        let entity = &self.living_entity.entity;
        let position = entity.pos.load();
        let (yaw, pitch) = (entity.yaw.load(), entity.pitch.load());
        self.close_handled_screen();
        self.leave_vehicle_and_passengers_for_world_change();
        for tracked in world.entity_tracker.tracked_except(self.entity_id()) {
            tracked.forget_player(self);
        }
        self.unload_watched_chunks(&world).await;
        self.change_world_chunks(&world.level, &world);
        let last_death_location = self
            .last_death_location
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.last_sent_health.store(-1, Ordering::Relaxed);
        self.last_sent_food.store(u8::MAX, Ordering::Relaxed);
        self.last_sent_xp.store(-1, Ordering::Relaxed);
        self.send_client_packet(&CRespawn::new(
            PlayerSpawnData::new(
                world.dimension.clone(),
                pumpkin_world::biome::hash_seed(world.level.seed.0),
                self.gamemode.load() as u8,
                self.previous_gamemode
                    .load()
                    .unwrap_or_else(|| self.gamemode.load()) as i8,
                false,
                world.is_flat(),
                last_death_location,
                pumpkin_protocol::codec::var_int::VarInt(
                    entity.portal_cooldown.load(Ordering::Relaxed) as i32,
                ),
                world.sea_level.into(),
            ),
            CRespawn::KEEP_ALL_DATA,
        ))
        .await;
        self.send_permission_lvl_update();
        self.send_difficulty_update();
        self.request_teleport(position, yaw, pitch);
        self.send_abilities_update();
        self.enqueue_set_held_item_packet(&CSetSelectedSlot::new(
            self.inventory().get_selected_slot() as i8,
        ));
        self.on_screen_handler_opened(&self.player_screen_handler);
        world.resend_world_state(self);
        self.send_health();
        self.send_active_effects();
    }
}
