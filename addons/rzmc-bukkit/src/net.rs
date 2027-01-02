use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use pumpkin_core::net::java::intercept::{InboundFuture, OutboundFuture};
use pumpkin_core::net::java::{JavaPacketInterceptor, Transformed};
use pumpkin_core::net::{ClientPlatform, DisconnectReason};
use pumpkin_core::server::Server;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::ser::{NetworkReadExt, NetworkWriteExt};
use pumpkin_protocol::{ConnectionState, RawPacket};
use rzmc_plugin_host::netq::{self, NetEvent, Reply};
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

struct NetBridge {
    server: Arc<Server>,
    players: Mutex<HashMap<u64, Uuid>>,
}

pub fn start(server: Arc<Server>) -> Arc<dyn JavaPacketInterceptor> {
    let events = netq::global().start();
    let bridge = Arc::new(NetBridge {
        server,
        players: Mutex::default(),
    });
    tokio::spawn(run_events(bridge.clone(), events));
    bridge
}

pub fn stop() {
    netq::global().stop();
}

async fn run_events(bridge: Arc<NetBridge>, mut events: UnboundedReceiver<NetEvent>) {
    while let Some(event) = events.recv().await {
        bridge.apply(event);
    }
}

impl NetBridge {
    fn apply(&self, event: NetEvent) {
        let conn = match &event {
            NetEvent::OutInject { conn, .. }
            | NetEvent::InInject { conn, .. }
            | NetEvent::CloseRequest { conn, .. } => *conn,
        };
        let uuid = self
            .players
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&conn)
            .copied();
        let Some(player) = uuid.and_then(|uuid| self.server.get_player_by_uuid(uuid)) else {
            tracing::debug!("Dropped a packet plugin request for connection {conn}: not in play");
            return;
        };
        let ClientPlatform::Java(client) = player.client.as_ref() else {
            return;
        };
        if client.id != conn {
            return;
        }
        match event {
            NetEvent::OutInject { data, .. } => {
                client.inject_raw_outbound(data.into());
            }
            NetEvent::InInject { data, .. } => {
                if let Some(packet) = unframe(&data) {
                    client.inject_raw_inbound(packet);
                }
            }
            NetEvent::CloseRequest { reason, .. } => {
                player.kick(DisconnectReason::Kicked, &crate::facade::component(&reason));
            }
        }
    }
}

fn frame(packet: &RawPacket) -> Vec<u8> {
    let mut framed = Vec::with_capacity(5 + packet.payload.len());
    if framed.write_var_int(&VarInt(packet.id)).is_ok() {
        framed.extend_from_slice(&packet.payload);
    }
    framed
}

fn unframe(data: &[u8]) -> Option<RawPacket> {
    let mut reader = data;
    let id = reader.get_var_int().ok()?.0;
    Some(RawPacket {
        id,
        payload: Bytes::copy_from_slice(reader),
    })
}

async fn reply(conn: u64, seq: u32, receiver: Reply) -> Option<Vec<Vec<u8>>> {
    match tokio::time::timeout(REPLY_TIMEOUT, receiver).await {
        Ok(result) => result.ok(),
        Err(_) => {
            netq::global().forget(conn, seq);
            tracing::warn!(
                "Bukkit packet handlers did not answer within {}s; passing the packet through",
                REPLY_TIMEOUT.as_secs()
            );
            None
        }
    }
}

const fn state_id(state: ConnectionState) -> u8 {
    match state {
        ConnectionState::HandShake => netq::state::HANDSHAKE,
        ConnectionState::Status => netq::state::STATUS,
        ConnectionState::Login => netq::state::LOGIN,
        ConnectionState::Transfer => netq::state::TRANSFER,
        ConnectionState::Config => netq::state::CONFIG,
        ConnectionState::Play => netq::state::PLAY,
    }
}

impl JavaPacketInterceptor for NetBridge {
    fn wants(&self, conn: u64) -> bool {
        netq::global().wants(conn)
    }

    fn opened(&self, conn: u64, addr: SocketAddr, protocol: i32) {
        netq::global().open(conn, addr, protocol);
    }

    fn state(&self, conn: u64, s: ConnectionState) {
        netq::global().set_state(conn, state_id(s));
    }

    fn player(&self, conn: u64, uuid: Uuid, entity_id: i32, name: &str) {
        self.players
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(conn, uuid);
        netq::global().player(conn, uuid, entity_id, name);
    }

    fn closed(&self, conn: u64) {
        self.players
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&conn);
        netq::global().close(conn);
    }

    fn outbound(&self, conn: u64, framed: Bytes) -> OutboundFuture {
        let request = netq::global().outbound(conn, &framed);
        Box::pin(async move {
            let items = match request {
                Some((seq, receiver)) => reply(conn, seq, receiver).await,
                None => None,
            };
            let Some(items) = items else {
                return Transformed {
                    packet: Some(framed),
                    extras: Vec::new(),
                };
            };
            let mut items = items.into_iter().map(Bytes::from);
            Transformed {
                packet: items.next(),
                extras: items.collect(),
            }
        })
    }

    fn inbound(&self, conn: u64, pkt: RawPacket) -> InboundFuture {
        let request = netq::global().inbound(conn, frame(&pkt));
        Box::pin(async move {
            let items = match request {
                Some((seq, receiver)) => reply(conn, seq, receiver).await,
                None => None,
            };
            match items {
                Some(items) => items.iter().filter_map(|item| unframe(item)).collect(),
                None => vec![pkt],
            }
        })
    }
}
