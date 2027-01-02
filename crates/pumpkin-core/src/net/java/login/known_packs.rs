#[allow(clippy::wildcard_imports)]
use super::*;
use crate::plugin::api::events::player::player_configure::PlayerConfigureEvent;

impl PendingConnection {
    pub async fn handle_known_packs(&mut self, server: &Server) {
        let (synced, tags) = server.synced_registries_and_tags();
        let translated = self.version.load() != CURRENT_MC_VERSION;
        for reg in &synced {
            if translated {
                let entries: Vec<_> = reg
                    .registry_entries
                    .iter()
                    .map(|entry| pumpkin_data::registry::RegistryEntryData {
                        entry_id: entry.entry_id.clone(),
                        data: if server
                            .plugin_manager
                            .java_translators
                            .strips_registry_entry(&reg.registry_id, &entry.entry_id)
                        {
                            None
                        } else {
                            entry.data.clone()
                        },
                    })
                    .collect();
                self.send_packet_now(&CRegistryData::new(&reg.registry_id, &entries))
                    .await;
            } else {
                self.send_packet_now(&CRegistryData::new(&reg.registry_id, &reg.registry_entries))
                    .await;
            }
        }
        self.send_packet_now(&CUpdateTags::new(&tags)).await;
        if server.plugin_manager.has_handlers::<PlayerConfigureEvent>() {
            self.configure_pending = true;
            return;
        }
        self.finish_config_sent = true;
        self.send_packet_now(&CFinishConfig).await;
    }
}
