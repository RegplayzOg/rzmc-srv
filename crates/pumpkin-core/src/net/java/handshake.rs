use pumpkin_data::{
    packet::{CURRENT_MC_VERSION, LOWEST_SUPPORTED_MC_VERSION},
    translation,
};
use pumpkin_protocol::{
    ConnectionState,
    java::{SharedTranslator, server::handshake::SHandShake},
};
use pumpkin_util::{text::TextComponent, version::JavaMinecraftVersion};
use tracing::debug;

use crate::{net::java::pending::PendingConnection, server::Server};
use std::sync::{Arc, Mutex};
use washi_multiversion::Phase;
use washi_protocol::PacketTranslator;

impl PendingConnection {
    pub async fn handle_handshake(&mut self, server: &Arc<Server>, handshake: SHandShake) {
        let version = handshake.protocol_version.0 as u32;
        self.server_address = handshake.server_address.to_string();
        self.version
            .store(JavaMinecraftVersion::from_protocol(version));

        debug!("Handshake: next state is {:?}", &handshake.next_state);
        self.connection_state.store(handshake.next_state);
        if handshake.next_state == ConnectionState::Transfer
            && !server.basic_config.accepts_transfers
        {
            self.kick(TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_TRANSFERS_DISABLED,
                translation::java::MULTIPLAYER_DISCONNECT_TRANSFERS_DISABLED,
                [],
            ))
            .await;
            return;
        }
        if self.connection_state.load() != ConnectionState::Status {
            let protocol = version;
            // A plugin translating this version (see `register_java_versions`) admits it.
            if server
                .plugin_manager
                .java_versions
                .admits_protocol(protocol)
            {
                self.install_translator(protocol);
                return;
            }
            if protocol < LOWEST_SUPPORTED_MC_VERSION.protocol_version() as u32 {
                self.kick(TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_OUTDATED_CLIENT,
                    translation::bedrock::DISCONNECTIONSCREEN_OUTDATEDCLIENT,
                    [TextComponent::text(CURRENT_MC_VERSION.to_string())],
                ))
                .await;
            } else if protocol > CURRENT_MC_VERSION.protocol_version() as u32 {
                self.kick(TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_OUTDATED_SERVER,
                    translation::bedrock::DISCONNECTIONSCREEN_OUTDATEDSERVER,
                    [TextComponent::text(CURRENT_MC_VERSION.to_string())],
                ))
                .await;
            }
        }
    }

    fn install_translator(&mut self, protocol: u32) {
        let Ok(protocol) = i32::try_from(protocol) else {
            return;
        };
        if protocol == CURRENT_MC_VERSION.protocol_version() {
            return;
        }
        let Some(pipeline) = washi_multiversion::Pipeline::new(protocol, Phase::Login) else {
            return;
        };
        let translator: SharedTranslator =
            Arc::new(Mutex::new(Box::new(pipeline) as Box<dyn PacketTranslator>));
        self.network_writer.set_translator(translator.clone());
        self.network_reader.set_translator(translator);
    }
}
