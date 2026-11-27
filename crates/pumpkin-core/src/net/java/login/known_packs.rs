#[allow(clippy::wildcard_imports)]
use super::*;

impl PendingConnection {
    pub async fn handle_known_packs(&mut self, server: &Server) {
        let version = CURRENT_MC_VERSION;
        let synced = server.datapack_manager.get_all_synced_registries();
        let translated = self.version.load() != CURRENT_MC_VERSION;
        for reg in &synced {
            if translated {
                let entries: Vec<_> = reg
                    .registry_entries
                    .iter()
                    .map(|entry| pumpkin_data::registry::RegistryEntryData {
                        entry_id: entry.entry_id.clone(),
                        data: if washi_multiversion::is_vanilla_entry(
                            &reg.registry_id,
                            &entry.entry_id,
                        ) {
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
        let mut tags = Vec::new();
        for &key in pumpkin_data::tag::RegistryKey::NETWORK_KEYS {
            if pumpkin_data::tag::get_registry_key_tags(version, key)
                .is_some_and(|map| !map.is_empty())
            {
                tags.push(key);
            }
        }
        self.send_packet_now(&CUpdateTags::new(&tags)).await;
        self.send_packet_now(&CFinishConfig).await;
    }
}
