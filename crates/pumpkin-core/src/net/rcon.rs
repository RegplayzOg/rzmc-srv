use std::{future::Future, io, net::SocketAddr, pin::Pin, sync::Arc, time::Duration};

use pumpkin_config::networking::rcon::RconConfig;
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
};
use tracing::{debug, error, info, warn};

use crate::{
    command::{CommandOutputBuffer, CommandSender},
    plugin::server::server_command::ServerCommandEvent,
    server::Server,
};

pub const TYPE_RESPONSE: i32 = 0;
pub const TYPE_COMMAND: i32 = 2;
pub const TYPE_AUTH_RESPONSE: i32 = 2;
pub const TYPE_LOGIN: i32 = 3;
pub const RESPONSE_CHUNK_SIZE: usize = 4096;
pub const MAX_PACKET_LENGTH: usize = 1460;
const MIN_PACKET_LENGTH: usize = 10;
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

type CommandFuture = Pin<Box<dyn Future<Output = String> + Send>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub id: i32,
    pub kind: i32,
    pub payload: Vec<u8>,
}

#[must_use]
pub fn encode_packet(id: i32, kind: i32, payload: &[u8]) -> Vec<u8> {
    let length = (MIN_PACKET_LENGTH + payload.len()) as i32;
    let mut out = Vec::with_capacity(4 + MIN_PACKET_LENGTH + payload.len());
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&[0, 0]);
    out
}

#[must_use]
pub fn split_response(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return vec![text];
    }
    let mut chunks = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut end = RESPONSE_CHUNK_SIZE.min(rest.len());
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let (head, tail) = rest.split_at(end);
        chunks.push(head);
        rest = tail;
    }
    chunks
}

pub async fn read_packet<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Packet> {
    read_packet_limited(reader, MAX_PACKET_LENGTH).await
}

async fn read_packet_limited<R: AsyncRead + Unpin>(
    reader: &mut R,
    max_length: usize,
) -> io::Result<Packet> {
    let mut length_bytes = [0u8; 4];
    reader.read_exact(&mut length_bytes).await?;
    let length = i32::from_le_bytes(length_bytes);
    if length < MIN_PACKET_LENGTH as i32 || length as usize > max_length {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid packet length",
        ));
    }
    let mut body = vec![0u8; length as usize];
    reader.read_exact(&mut body).await?;
    let id = i32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    let kind = i32::from_le_bytes([body[4], body[5], body[6], body[7]]);
    let payload_end = body.len() - 2;
    if body[payload_end] != 0 || body[payload_end + 1] != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid packet padding",
        ));
    }
    body.truncate(payload_end);
    body.drain(..8);
    Ok(Packet {
        id,
        kind,
        payload: body,
    })
}

async fn write_response<W: AsyncWrite + Unpin>(
    writer: &mut W,
    id: i32,
    text: &str,
) -> io::Result<()> {
    for chunk in split_response(text) {
        writer
            .write_all(&encode_packet(id, TYPE_RESPONSE, chunk.as_bytes()))
            .await?;
    }
    Ok(())
}

fn password_matches(expected: &str, given: &[u8]) -> bool {
    bool::from(expected.as_bytes().ct_eq(given))
}

async fn handle_connection<S, F>(mut stream: S, password: Arc<str>, execute: F) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: Fn(String) -> CommandFuture,
{
    let mut authenticated = false;
    loop {
        let packet = match tokio::time::timeout(IDLE_TIMEOUT, read_packet(&mut stream)).await {
            Ok(result) => result?,
            Err(_) => return Ok(()),
        };
        match packet.kind {
            TYPE_LOGIN => {
                authenticated = password_matches(&password, &packet.payload);
                let id = if authenticated { packet.id } else { -1 };
                stream
                    .write_all(&encode_packet(id, TYPE_AUTH_RESPONSE, &[]))
                    .await?;
            }
            TYPE_COMMAND => {
                if !authenticated {
                    stream
                        .write_all(&encode_packet(-1, TYPE_AUTH_RESPONSE, &[]))
                        .await?;
                    continue;
                }
                let command = String::from_utf8_lossy(&packet.payload).into_owned();
                let output = execute(command).await;
                write_response(&mut stream, packet.id, &output).await?;
            }
            other => {
                write_response(&mut stream, packet.id, &format!("Unknown request {other:x}"))
                    .await?;
            }
        }
    }
}

async fn run_command(server: Arc<Server>, command: String) -> String {
    let event = ServerCommandEvent::new(command.clone());
    let event = server.plugin_manager.fire(&server, event).await;
    let buffer = CommandOutputBuffer::new();
    if !event.cancelled {
        let source = CommandSender::Rcon(buffer.clone()).into_source(&server);
        server
            .command_dispatcher
            .load()
            .handle_command(&source, command.as_str());
    }
    buffer.take()
}

pub async fn start_rcon_handler(server: Arc<Server>, config: RconConfig) {
    if config.password.is_empty() {
        warn!("RCON is enabled but no password is set. RCON will not start.");
        return;
    }
    let listener = match TcpListener::bind(config.address).await {
        Ok(listener) => listener,
        Err(err) => {
            error!("Unable to bind RCON socket {}: {err}", config.address);
            return;
        }
    };
    info!(
        "RCON running on {}",
        listener.local_addr().unwrap_or(config.address)
    );

    let password: Arc<str> = Arc::from(config.password);
    let permits = Arc::new(Semaphore::new(config.max_connections.max(1)));
    loop {
        let accepted = tokio::select! {
            result = listener.accept() => result,
            () = server.stop_token.cancelled() => break,
        };
        let (stream, peer) = match accepted {
            Ok(pair) => pair,
            Err(err) => {
                debug!("RCON accept failed: {err}");
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            warn!("Rejected RCON connection from {peer}: too many connections");
            continue;
        };
        spawn_connection(&server, stream, peer, password.clone(), permit);
    }
    info!("RCON stopped");
}

fn spawn_connection(
    server: &Arc<Server>,
    stream: TcpStream,
    peer: SocketAddr,
    password: Arc<str>,
    permit: tokio::sync::OwnedSemaphorePermit,
) {
    let server = server.clone();
    let stop = server.stop_token.clone();
    tokio::spawn(async move {
        let _permit = permit;
        debug!("RCON client connected: {peer}");
        let execute = {
            let server = server.clone();
            move |command: String| -> CommandFuture {
                Box::pin(run_command(server.clone(), command))
            }
        };
        let result = tokio::select! {
            result = handle_connection(stream, password, execute) => result,
            () = stop.cancelled() => Ok(()),
        };
        match result {
            Ok(()) => debug!("RCON client disconnected: {peer}"),
            Err(err) => debug!("RCON client {peer} closed: {err}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{DuplexStream, duplex};

    fn echo(command: String) -> CommandFuture {
        Box::pin(async move {
            match command.strip_prefix("long ") {
                Some(n) => "x".repeat(n.parse().unwrap()),
                None => format!("ran: {command}"),
            }
        })
    }

    fn connect() -> DuplexStream {
        let (client, server) = duplex(1 << 16);
        tokio::spawn(handle_connection(server, Arc::from("secret"), echo));
        client
    }

    async fn recv(stream: &mut DuplexStream) -> Packet {
        read_packet_limited(stream, 1 << 20).await.unwrap()
    }

    async fn send(stream: &mut DuplexStream, id: i32, kind: i32, text: &str) {
        stream
            .write_all(&encode_packet(id, kind, text.as_bytes()))
            .await
            .unwrap();
    }

    async fn closed(stream: &mut DuplexStream) -> bool {
        let mut buf = [0u8; 1];
        stream.read(&mut buf).await.unwrap_or(0) == 0
    }

    #[test]
    fn encodes_wire_format() {
        assert_eq!(
            encode_packet(1, 2, b"hi"),
            vec![12, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, b'h', b'i', 0, 0]
        );
        assert_eq!(
            encode_packet(-1, 2, b""),
            vec![10, 0, 0, 0, 255, 255, 255, 255, 2, 0, 0, 0, 0, 0]
        );
    }

    #[tokio::test]
    async fn decodes_what_it_encodes() {
        let mut bytes: &[u8] = &encode_packet(42, TYPE_COMMAND, b"list");
        let packet = read_packet(&mut bytes).await.unwrap();
        assert_eq!(
            packet,
            Packet {
                id: 42,
                kind: TYPE_COMMAND,
                payload: b"list".to_vec()
            }
        );
    }

    #[tokio::test]
    async fn rejects_malformed_packets() {
        let mut too_short: &[u8] = &[9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(read_packet(&mut too_short).await.is_err());
        let mut negative: &[u8] = &(-5i32).to_le_bytes();
        assert!(read_packet(&mut negative).await.is_err());
        let mut oversized: &[u8] = &100_000i32.to_le_bytes();
        assert!(read_packet(&mut oversized).await.is_err());
        let mut truncated: &[u8] = &[20, 0, 0, 0, 1, 2, 3];
        assert!(read_packet(&mut truncated).await.is_err());
        let mut bad_padding = encode_packet(1, TYPE_LOGIN, b"secret");
        let last = bad_padding.len() - 1;
        bad_padding[last] = 7;
        let mut bytes: &[u8] = &bad_padding;
        assert!(read_packet(&mut bytes).await.is_err());
    }

    #[test]
    fn splits_long_responses() {
        let text = "a".repeat(10_000);
        let sizes: Vec<usize> = split_response(&text).iter().map(|c| c.len()).collect();
        assert_eq!(sizes, vec![4096, 4096, 1808]);
        assert_eq!(split_response(&"a".repeat(4096)).len(), 1);
        assert_eq!(split_response(""), vec![""]);
    }

    #[test]
    fn split_never_breaks_utf8() {
        let text = "é".repeat(3000);
        let chunks = split_response(&text);
        assert!(chunks.iter().all(|c| c.len() <= RESPONSE_CHUNK_SIZE));
        assert_eq!(chunks.concat(), text);
    }

    #[test]
    fn compares_passwords() {
        assert!(password_matches("secret", b"secret"));
        assert!(!password_matches("secret", b"secre"));
        assert!(!password_matches("secret", b"secrets"));
        assert!(!password_matches("secret", b""));
    }

    #[tokio::test]
    async fn login_and_command() {
        let mut s = connect();
        send(&mut s, 7, TYPE_LOGIN, "secret").await;
        let p = recv(&mut s).await;
        assert_eq!((p.id, p.kind), (7, TYPE_AUTH_RESPONSE));
        send(&mut s, 8, TYPE_COMMAND, "list").await;
        let p = recv(&mut s).await;
        assert_eq!((p.id, p.kind), (8, TYPE_RESPONSE));
        assert_eq!(p.payload, b"ran: list");
        send(&mut s, 9, 99, "").await;
        let p = recv(&mut s).await;
        assert_eq!(p.payload, b"Unknown request 63");
    }

    #[tokio::test]
    async fn bad_password_and_unauthenticated_command() {
        let mut s = connect();
        send(&mut s, 3, TYPE_COMMAND, "list").await;
        assert_eq!(recv(&mut s).await.id, -1);
        send(&mut s, 5, TYPE_LOGIN, "wrong").await;
        let p = recv(&mut s).await;
        assert_eq!((p.id, p.kind), (-1, TYPE_AUTH_RESPONSE));
        send(&mut s, 6, TYPE_COMMAND, "list").await;
        assert_eq!(recv(&mut s).await.id, -1);
    }

    #[tokio::test]
    async fn long_response_is_split_across_packets() {
        let mut s = connect();
        send(&mut s, 1, TYPE_LOGIN, "secret").await;
        recv(&mut s).await;
        send(&mut s, 2, TYPE_COMMAND, "long 10000").await;
        let mut sizes = Vec::new();
        for _ in 0..3 {
            let p = recv(&mut s).await;
            assert_eq!(p.id, 2);
            sizes.push(p.payload.len());
        }
        assert_eq!(sizes, vec![4096, 4096, 1808]);
        send(&mut s, 3, TYPE_COMMAND, "long 0").await;
        let p = recv(&mut s).await;
        assert_eq!((p.id, p.payload.len()), (3, 0));
    }

    #[tokio::test]
    async fn malformed_input_closes_connection() {
        let mut s = connect();
        s.write_all(&100_000i32.to_le_bytes()).await.unwrap();
        assert!(closed(&mut s).await);
        let mut s = connect();
        let mut bad = encode_packet(1, TYPE_LOGIN, b"secret");
        let last = bad.len() - 1;
        bad[last] = 7;
        s.write_all(&bad).await.unwrap();
        assert!(closed(&mut s).await);
    }

    #[test]
    fn output_buffer_joins_lines_and_clears() {
        let buffer = CommandOutputBuffer::new();
        buffer.push("a".to_string());
        buffer.push("b".to_string());
        assert_eq!(buffer.take(), "a\nb");
        assert_eq!(buffer.take(), "");
    }
}
