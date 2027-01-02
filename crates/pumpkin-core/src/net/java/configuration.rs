use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use futures::{StreamExt, stream};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::{
    IdOr,
    java::{
        client::{
            config::{CConfigClearDialog, CConfigKeepAlive, CConfigShowDialog, CFinishConfig},
            dialog::DialogNBT,
        },
        packet_decoder::TCPNetworkDecoder,
    },
};
use pumpkin_util::{text::TextComponent, version::JavaMinecraftVersion};
use tokio::{io::BufReader, sync::mpsc};
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use super::{JavaReadHalf, pending::PendingConnection};
use crate::{
    net::{GameProfile, PacketHandlerResult},
    plugin::api::events::player::player_configure::{
        PlayerConfigureCloseEvent, PlayerConfigureEvent,
    },
    server::Server,
};

const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(10);
const SILENCE_TIMEOUT: Duration = Duration::from_secs(30);

enum ConfigurationCommand {
    ShowDialog(NbtCompound),
    ClearDialog,
    Disconnect(TextComponent),
}

pub struct ConfigurationConnection {
    pub id: u64,
    pub profile: GameProfile,
    pub address: SocketAddr,
    pub server_address: String,
    pub version: JavaMinecraftVersion,
    pub brand: Option<String>,
    commands: mpsc::UnboundedSender<ConfigurationCommand>,
    closed: CancellationToken,
}

impl ConfigurationConnection {
    pub fn show_dialog(&self, dialog: NbtCompound) {
        let _ = self.commands.send(ConfigurationCommand::ShowDialog(dialog));
    }

    pub fn clear_dialog(&self) {
        let _ = self.commands.send(ConfigurationCommand::ClearDialog);
    }

    pub fn disconnect(&self, reason: TextComponent) {
        let _ = self.commands.send(ConfigurationCommand::Disconnect(reason));
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        !self.closed.is_cancelled()
    }
}

impl PendingConnection {
    pub(super) async fn hold_configuration(&mut self, server: &Arc<Server>) -> PacketHandlerResult {
        let Some(profile) = self.gameprofile.clone() else {
            return PacketHandlerResult::Stop;
        };
        let (commands, receiver) = mpsc::unbounded_channel();
        let connection = Arc::new(ConfigurationConnection {
            id: self.id,
            profile,
            address: self.address,
            server_address: self.server_address.clone(),
            version: self.version.load(),
            brand: self.brand.clone(),
            commands,
            closed: CancellationToken::new(),
        });
        self.configuration = Some(connection.clone());

        let placeholder: JavaReadHalf = Box::new(tokio::io::empty());
        let mut network_reader = std::mem::replace(
            &mut self.network_reader,
            TCPNetworkDecoder::new(BufReader::new(placeholder)),
        );
        let result = self
            .drive_configuration(server, &connection, receiver, &mut network_reader)
            .await;
        self.network_reader = network_reader;
        self.configuration = None;

        if matches!(result, PacketHandlerResult::Stop) {
            connection.closed.cancel();
            self.close();
            server
                .plugin_manager
                .fire(server, PlayerConfigureCloseEvent { connection })
                .await;
        }
        result
    }

    async fn drive_configuration(
        &mut self,
        server: &Arc<Server>,
        connection: &Arc<ConfigurationConnection>,
        mut commands: mpsc::UnboundedReceiver<ConfigurationCommand>,
        network_reader: &mut TCPNetworkDecoder<BufReader<JavaReadHalf>>,
    ) -> PacketHandlerResult {
        let packets = stream::unfold(network_reader, |reader| async move {
            let packet = reader.get_raw_packet().await;
            Some((packet, reader))
        });
        let held = server.plugin_manager.fire(
            server,
            PlayerConfigureEvent {
                connection: connection.clone(),
            },
        );
        tokio::pin!(packets, held);
        let mut keep_alive = tokio::time::interval(KEEP_ALIVE_INTERVAL);
        let mut keep_alive_id = 0;
        let mut last_received = Instant::now();
        let mut finished = false;
        let mut late_disconnect = None;
        let close_token = self.close_token.clone();

        loop {
            tokio::select! {
                biased;
                () = close_token.cancelled() => return PacketHandlerResult::Stop,
                Some(command) = commands.recv() => match command {
                    ConfigurationCommand::Disconnect(reason) => {
                        if finished {
                            late_disconnect = Some(reason);
                        } else {
                            self.kick(reason).await;
                            return PacketHandlerResult::Stop;
                        }
                    }
                    ConfigurationCommand::ShowDialog(dialog) => {
                        if !finished {
                            self.send_packet_now(&CConfigShowDialog::new(IdOr::Value(
                                DialogNBT::from_nbt(&dialog),
                            )))
                            .await;
                        }
                    }
                    ConfigurationCommand::ClearDialog => {
                        if !finished {
                            self.send_packet_now(&CConfigClearDialog::new()).await;
                        }
                    }
                },
                _ = &mut held, if !finished => {
                    while let Ok(command) = commands.try_recv() {
                        match command {
                            ConfigurationCommand::Disconnect(reason) => {
                                self.kick(reason).await;
                                return PacketHandlerResult::Stop;
                            }
                            ConfigurationCommand::ClearDialog => {
                                self.send_packet_now(&CConfigClearDialog::new()).await;
                            }
                            ConfigurationCommand::ShowDialog(_) => {}
                        }
                    }
                    finished = true;
                    self.finish_config_sent = true;
                    self.send_packet_now(&CFinishConfig).await;
                }
                _ = keep_alive.tick(), if !finished => {
                    keep_alive_id += 1;
                    self.send_packet_now(&CConfigKeepAlive::new(keep_alive_id)).await;
                }
                () = tokio::time::sleep_until((last_received + SILENCE_TIMEOUT).into()) => {
                    debug!("Client {} stopped responding during configuration", self.id);
                    return PacketHandlerResult::Stop;
                }
                packet = packets.next() => {
                    let Some(Ok(packet)) = packet else {
                        return PacketHandlerResult::Stop;
                    };
                    last_received = Instant::now();
                    if !self.packet_limiter.check_packet() {
                        warn!("Pending client {} exceeded packet rate limit", self.id);
                        self.kick(TextComponent::text(
                            server
                                .advanced_config
                                .networking
                                .java
                                .packet_limiter
                                .kick_message
                                .clone(),
                        ))
                        .await;
                        return PacketHandlerResult::Stop;
                    }
                    match self.handle_packet(server, &packet).await {
                        Ok(Some(result)) => {
                            let Some(reason) = late_disconnect.take() else {
                                return result;
                            };
                            self.kick(reason).await;
                            return PacketHandlerResult::Stop;
                        }
                        Ok(None) => {}
                        Err(error) => {
                            debug!("Failed to read configuration packet {}: {error}", packet.id);
                            let text = format!("Error while reading incoming packet {error}");
                            self.kick(TextComponent::text(text)).await;
                            return PacketHandlerResult::Stop;
                        }
                    }
                }
            }
        }
    }
}
