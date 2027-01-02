use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pumpkin_data::dimension::Dimension;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::{
    packet_decoder::TCPNetworkDecoder, packet_encoder::TCPNetworkEncoder,
};
use pumpkin_protocol::ser::NetworkWriteExt;
use tokio::io::{BufReader, BufWriter, DuplexStream};
use tokio::sync::Semaphore;
use tokio::time::timeout;

use super::*;
use crate::entity::ai::test_support::{java_sound_recipient, server, wait_for_java_packets};
use crate::net::PacketRateLimiter;
use crate::net::java::{JavaReadHalf, pending::PendingConnection};

const PASS: i32 = 90;
const DROP: i32 = 91;
const TWICE: i32 = 92;
const DELAY: i32 = 93;
const SLOW: i32 = 94;
const DEADLINE: Duration = Duration::from_secs(5);

struct Mock {
    wanted: AtomicBool,
    events: Mutex<Vec<String>>,
    held: Arc<Mutex<Vec<Bytes>>>,
    gate: Arc<Semaphore>,
}

impl Default for Mock {
    fn default() -> Self {
        Self {
            wanted: AtomicBool::new(true),
            events: Mutex::new(Vec::new()),
            held: Arc::default(),
            gate: Arc::new(Semaphore::new(0)),
        }
    }
}

impl Mock {
    fn log(&self, event: String) {
        self.events.lock().unwrap().push(event);
    }
}

impl JavaPacketInterceptor for Mock {
    fn wants(&self, _conn: u64) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    fn opened(&self, conn: u64, _addr: SocketAddr, protocol: i32) {
        self.log(format!("opened {conn} {protocol}"));
    }

    fn state(&self, _conn: u64, state: ConnectionState) {
        self.log(format!("state {state:?}"));
    }

    fn player(&self, _conn: u64, _uuid: Uuid, _entity_id: i32, name: &str) {
        self.log(format!("player {name}"));
    }

    fn closed(&self, conn: u64) {
        self.log(format!("closed {conn}"));
    }

    fn outbound(&self, _conn: u64, framed: Bytes) -> OutboundFuture {
        let held = self.held.clone();
        let gate = self.gate.clone();
        self.log(format!("out {}", framed[0]));
        Box::pin(async move {
            let mut result = Transformed {
                packet: Some(framed.clone()),
                extras: Vec::new(),
            };
            match i32::from(framed[0]) {
                DROP => result.packet = None,
                TWICE => result.extras.push(framed),
                DELAY => {
                    held.lock().unwrap().push(framed);
                    result.packet = None;
                }
                SLOW => gate.acquire().await.unwrap().forget(),
                _ => tokio::task::yield_now().await,
            }
            result
        })
    }

    fn inbound(&self, _conn: u64, pkt: RawPacket) -> InboundFuture {
        Box::pin(async move {
            match pkt.id {
                DROP => Vec::new(),
                TWICE => vec![
                    RawPacket {
                        id: pkt.id,
                        payload: pkt.payload.clone(),
                    },
                    pkt,
                ],
                _ => vec![pkt],
            }
        })
    }
}

fn framed(id: i32, body: u8) -> Bytes {
    Bytes::from(vec![id as u8, body])
}

async fn read_packets(
    decoder: &mut TCPNetworkDecoder<&mut DuplexStream>,
    count: usize,
) -> Result<Vec<(i32, u8)>, Box<dyn std::error::Error>> {
    let mut packets = Vec::new();
    while packets.len() < count {
        let packet = timeout(DEADLINE, decoder.get_raw_packet()).await??;
        packets.push((packet.id, packet.payload[0]));
    }
    Ok(packets)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outbound_interception_rewrites_in_order_and_drains_when_disabled()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let server = server(&folder).await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let (player, mut peer) = java_sound_recipient(&server, &world, "Intercept")?;
    wait_for_java_packets(&player, &mut peer).await?;
    let client = player.client.java().ok_or("Expected Java client")?;
    let mock = Arc::new(Mock::default());
    server
        .plugin_manager
        .register_java_interceptor("mock", mock.clone());
    let mut decoder = TCPNetworkDecoder::new(&mut peer);

    assert!(client.try_enqueue_packet_data(framed(PASS, 1)));
    assert!(client.try_enqueue_packet_data(framed(DROP, 2)));
    assert!(client.try_enqueue_packet_data(framed(TWICE, 3)));
    assert!(client.try_enqueue_packet_data(framed(PASS, 4)));
    assert_eq!(
        read_packets(&mut decoder, 4).await?,
        [(PASS, 1), (TWICE, 3), (TWICE, 3), (PASS, 4)]
    );

    assert!(client.try_enqueue_packet_data(framed(DELAY, 5)));
    assert!(client.try_enqueue_packet_data(framed(PASS, 6)));
    assert_eq!(read_packets(&mut decoder, 1).await?, [(PASS, 6)]);
    let held = mock.held.lock().unwrap().pop().ok_or("nothing was held")?;
    let seen = mock.events.lock().unwrap().len();
    assert!(client.inject_raw_outbound(held));
    assert_eq!(read_packets(&mut decoder, 1).await?, [(DELAY, 5)]);
    assert_eq!(mock.events.lock().unwrap().len(), seen);

    assert!(client.try_enqueue_packet_data(framed(SLOW, 7)));
    assert!(client.try_enqueue_packet_data(framed(PASS, 8)));
    mock.wanted.store(false, Ordering::Relaxed);
    server.plugin_manager.unregister_java_interceptor("mock");
    assert!(client.try_enqueue_packet_data(framed(PASS, 9)));
    mock.gate.add_permits(1);
    assert_eq!(
        read_packets(&mut decoder, 3).await?,
        [(SLOW, 7), (PASS, 8), (PASS, 9)]
    );
    assert!(!mock.events.lock().unwrap()[seen..].is_empty());
    assert_eq!(client.pending_bytes.load(Ordering::Acquire), 0);

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn inbound_interception_drops_and_duplicates_in_order()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let server = server(&folder).await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let (player, _peer) = java_sound_recipient(&server, &world, "Inbound")?;
    let client = player.client.java().ok_or("Expected Java client")?;
    server
        .plugin_manager
        .register_java_interceptor("mock", Arc::new(Mock::default()));

    let (near, far) = tokio::io::duplex(1024);
    let near: JavaReadHalf = Box::new(near);
    let mut reader = TCPNetworkDecoder::new(BufReader::new(near));
    let mut writer = TCPNetworkEncoder::new(BufWriter::new(far));
    for (id, body) in [(PASS, 1u8), (DROP, 2), (TWICE, 3), (PASS, 4)] {
        let mut data = Vec::new();
        data.write_var_int(&VarInt(id))?;
        data.push(body);
        writer.write_packet(data.into()).await?;
    }
    writer.flush().await?;

    let mut queue = VecDeque::new();
    let mut seen = Vec::new();
    while seen.len() < 4 {
        let packet = timeout(
            DEADLINE,
            client.read_player_packet(&mut reader, &server, &mut queue),
        )
        .await?
        .map_err(|_| "read failed")?
        .ok_or("closed")?;
        seen.push((packet.id, packet.payload[0]));
    }
    assert_eq!(seen, [(PASS, 1), (TWICE, 3), (TWICE, 3), (PASS, 4)]);

    assert!(client.inject_raw_inbound(RawPacket {
        id: PASS,
        payload: Bytes::from_static(&[5]),
    }));
    let injected = player.inbound_packets.pop().ok_or("nothing queued")?;
    assert_eq!((injected.id, injected.payload[0]), (PASS, 5));

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn pending_connections_pass_through_the_interceptor() -> Result<(), Box<dyn std::error::Error>>
{
    let folder = tempfile::tempdir()?;
    let server = server(&folder).await?;
    let (transport, _peer) = tokio::io::duplex(1024);
    let (read, write) = tokio::io::split(transport);
    let pending = PendingConnection::from_transport(
        Box::new(read),
        Box::new(write),
        "127.0.0.1:25565".parse()?,
        7,
        PacketRateLimiter::new(false, 0.0, 0.0),
        Arc::downgrade(&server),
    );
    let raw = |id| RawPacket {
        id,
        payload: Bytes::from_static(&[1]),
    };
    let (first, rest) = pending.intercept_incoming(&raw(DROP)).await;
    assert!(first.is_some() && rest.is_empty());

    let mock = Arc::new(Mock::default());
    server
        .plugin_manager
        .register_java_interceptor("mock", mock.clone());
    let (first, rest) = pending.intercept_incoming(&raw(DROP)).await;
    assert!(first.is_none() && rest.is_empty());
    let (first, rest) = pending.intercept_incoming(&raw(TWICE)).await;
    assert!(first.is_some() && rest.len() == 1);
    let (packet, extras) = pending.translate_outgoing(framed(TWICE, 1)).await;
    assert_eq!(packet, Some(framed(TWICE, 1)));
    assert_eq!(extras, [framed(TWICE, 1)]);

    drop(pending.interception.closed_guard(pending.id));
    assert!(
        mock.events
            .lock()
            .unwrap()
            .contains(&"closed 7".to_string())
    );
    server.shutdown().await;
    Ok(())
}
