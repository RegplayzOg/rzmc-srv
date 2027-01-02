use std::sync::Arc;

use pumpkin_core::{net::java::JavaTranslatorProvider, server::Server};
use pumpkin_util::version::JavaMinecraftVersion;
use rzmc_multiversion::{DATA_PRESENT, Phase, Pipeline, is_vanilla_entry};
use rzmc_protocol::PacketTranslator;

const NAME: &str = "rzmc-via";

struct Via;

impl JavaTranslatorProvider for Via {
    fn versions(&self) -> Vec<JavaMinecraftVersion> {
        vec![
            JavaMinecraftVersion::V_1_20_5,
            JavaMinecraftVersion::V_1_21,
            JavaMinecraftVersion::V_1_21_2,
            JavaMinecraftVersion::V_1_21_4,
            JavaMinecraftVersion::V_1_21_5,
            JavaMinecraftVersion::V_1_21_6,
            JavaMinecraftVersion::V_1_21_7,
            JavaMinecraftVersion::V_1_21_9,
            JavaMinecraftVersion::V_1_21_11,
            JavaMinecraftVersion::V_26_1,
            JavaMinecraftVersion::V_26_2,
            JavaMinecraftVersion::V_26_3,
        ]
    }

    fn create(&self, protocol: i32) -> Option<Box<dyn PacketTranslator>> {
        Pipeline::new(protocol, Phase::Login)
            .map(|pipeline| Box::new(pipeline) as Box<dyn PacketTranslator>)
    }

    fn strips_registry_entry(&self, registry_id: &str, entry_id: &str) -> bool {
        is_vanilla_entry(registry_id, entry_id)
    }
}

pub fn install(server: &Server) {
    if DATA_PRESENT && server.advanced_config.addons.via.enabled {
        server
            .plugin_manager
            .register_java_translator(NAME, Arc::new(Via));
    }
}
