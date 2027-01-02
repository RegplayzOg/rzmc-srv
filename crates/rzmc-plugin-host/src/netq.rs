use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

pub const HEADER_LEN: usize = 18;
pub const DEFAULT_CONN: u64 = u64::MAX;
pub const POLL_STOPPED: i32 = -1;

pub mod kind {
    pub const OPEN: u8 = 1;
    pub const STATE: u8 = 2;
    pub const PLAYER: u8 = 3;
    pub const OUT: u8 = 4;
    pub const IN: u8 = 5;
    pub const CLOSE: u8 = 6;
    pub const OUT_RESULT: u8 = 16;
    pub const IN_RESULT: u8 = 17;
    pub const OUT_INJECT: u8 = 18;
    pub const IN_INJECT: u8 = 19;
    pub const CLOSE_REQ: u8 = 20;
    pub const NET_WANTS: u8 = 21;
    pub const DRAINED: u8 = 22;
}

pub mod state {
    pub const HANDSHAKE: u8 = 0;
    pub const STATUS: u8 = 1;
    pub const LOGIN: u8 = 2;
    pub const TRANSFER: u8 = 3;
    pub const CONFIG: u8 = 4;
    pub const PLAY: u8 = 5;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: u8,
    pub conn: u64,
    pub seq: u32,
    pub state: u8,
    pub data: Vec<u8>,
}

impl Record {
    #[must_use]
    pub const fn encoded_len(&self) -> usize {
        HEADER_LEN + self.data.len()
    }

    pub fn encode_into(&self, out: &mut [u8]) -> Option<usize> {
        let len = self.encoded_len();
        let data_len = u32::try_from(self.data.len()).ok()?;
        let out = out.get_mut(..len)?;
        out[0] = self.kind;
        out[1..9].copy_from_slice(&self.conn.to_le_bytes());
        out[9..13].copy_from_slice(&self.seq.to_le_bytes());
        out[13] = self.state;
        out[14..18].copy_from_slice(&data_len.to_le_bytes());
        out[HEADER_LEN..].copy_from_slice(&self.data);
        Some(len)
    }

    #[must_use]
    pub fn decode(input: &[u8]) -> Option<(Self, usize)> {
        let header = input.get(..HEADER_LEN)?;
        let data_len = u32::from_le_bytes(header[14..18].try_into().ok()?) as usize;
        let end = HEADER_LEN.checked_add(data_len)?;
        let data = input.get(HEADER_LEN..end)?.to_vec();
        Some((
            Self {
                kind: header[0],
                conn: u64::from_le_bytes(header[1..9].try_into().ok()?),
                seq: u32::from_le_bytes(header[9..13].try_into().ok()?),
                state: header[13],
                data,
            },
            end,
        ))
    }
}

#[must_use]
pub fn encode_list<T: AsRef<[u8]>>(items: &[T]) -> Vec<u8> {
    let mut out = Vec::new();
    for item in items {
        let item = item.as_ref();
        out.extend_from_slice(&(item.len() as u32).to_le_bytes());
        out.extend_from_slice(item);
    }
    out
}

#[must_use]
pub fn decode_list(mut data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut items = Vec::new();
    while !data.is_empty() {
        let (len, rest) = data.split_at_checked(4)?;
        let len = u32::from_le_bytes(len.try_into().ok()?) as usize;
        let (item, rest) = rest.split_at_checked(len)?;
        items.push(item.to_vec());
        data = rest;
    }
    Some(items)
}

#[derive(Debug, PartialEq, Eq)]
pub enum NetEvent {
    OutInject { conn: u64, data: Vec<u8> },
    InInject { conn: u64, data: Vec<u8> },
    CloseRequest { conn: u64, reason: String },
}

pub type Reply = oneshot::Receiver<Vec<Vec<u8>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wants {
    Off,
    On,
    Draining,
}

struct Conn {
    state: u8,
    wants: Wants,
    next_seq: u32,
    outbound: HashMap<u32, oneshot::Sender<Vec<Vec<u8>>>>,
    inbound: HashMap<u32, oneshot::Sender<Vec<Vec<u8>>>>,
}

struct Inner {
    records: VecDeque<Record>,
    conns: HashMap<u64, Conn>,
    events: Option<mpsc::UnboundedSender<NetEvent>>,
    default_wants: bool,
    stopped: bool,
}

pub struct NetQueue {
    inner: Mutex<Inner>,
    ready: Condvar,
}

impl Default for NetQueue {
    fn default() -> Self {
        Self::new()
    }
}

static GLOBAL: LazyLock<NetQueue> = LazyLock::new(NetQueue::new);

#[must_use]
pub fn global() -> &'static NetQueue {
    &GLOBAL
}

impl NetQueue {
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                records: VecDeque::new(),
                conns: HashMap::new(),
                events: None,
                default_wants: false,
                stopped: true,
            }),
            ready: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn start(&self) -> mpsc::UnboundedReceiver<NetEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut inner = self.lock();
        inner.records.clear();
        inner.conns.clear();
        inner.default_wants = false;
        inner.stopped = false;
        inner.events = Some(tx);
        rx
    }

    pub fn stop(&self) {
        let mut inner = self.lock();
        inner.stopped = true;
        inner.records.clear();
        inner.conns.clear();
        inner.events = None;
        drop(inner);
        self.ready.notify_all();
    }

    fn push_record(&self, inner: &mut Inner, record: Record) {
        inner.records.push_back(record);
        self.ready.notify_one();
    }

    pub fn open(&self, conn: u64, addr: SocketAddr, protocol: i32) {
        let mut inner = self.lock();
        if inner.stopped {
            return;
        }
        let wants = if inner.default_wants {
            Wants::On
        } else {
            Wants::Off
        };
        inner.conns.insert(
            conn,
            Conn {
                state: state::HANDSHAKE,
                wants,
                next_seq: 0,
                outbound: HashMap::new(),
                inbound: HashMap::new(),
            },
        );
        let mut data = protocol.to_le_bytes().to_vec();
        data.extend_from_slice(&addr.port().to_le_bytes());
        data.extend_from_slice(addr.ip().to_string().as_bytes());
        let record = Record {
            kind: kind::OPEN,
            conn,
            seq: 0,
            state: state::HANDSHAKE,
            data,
        };
        self.push_record(&mut inner, record);
    }

    pub fn set_state(&self, conn: u64, state: u8) {
        let mut inner = self.lock();
        let Some(entry) = inner.conns.get_mut(&conn) else {
            return;
        };
        entry.state = state;
        let record = Record {
            kind: kind::STATE,
            conn,
            seq: 0,
            state,
            data: Vec::new(),
        };
        self.push_record(&mut inner, record);
    }

    pub fn player(&self, conn: u64, uuid: Uuid, entity_id: i32, name: &str) {
        let mut inner = self.lock();
        let Some(state) = inner.conns.get(&conn).map(|entry| entry.state) else {
            return;
        };
        let (most, least) = uuid.as_u64_pair();
        let mut data = most.to_le_bytes().to_vec();
        data.extend_from_slice(&least.to_le_bytes());
        data.extend_from_slice(&entity_id.to_le_bytes());
        data.extend_from_slice(name.as_bytes());
        let record = Record {
            kind: kind::PLAYER,
            conn,
            seq: 0,
            state,
            data,
        };
        self.push_record(&mut inner, record);
    }

    pub fn close(&self, conn: u64) {
        let mut inner = self.lock();
        let Some(entry) = inner.conns.remove(&conn) else {
            return;
        };
        let record = Record {
            kind: kind::CLOSE,
            conn,
            seq: 0,
            state: entry.state,
            data: Vec::new(),
        };
        self.push_record(&mut inner, record);
    }

    #[must_use]
    pub fn wants(&self, conn: u64) -> bool {
        self.lock()
            .conns
            .get(&conn)
            .is_some_and(|entry| entry.wants != Wants::Off)
    }

    pub fn outbound(&self, conn: u64, framed: &[u8]) -> Option<(u32, Reply)> {
        self.request(kind::OUT, conn, framed)
    }

    pub fn inbound(&self, conn: u64, framed: Vec<u8>) -> Option<(u32, Reply)> {
        self.request(kind::IN, conn, &framed)
    }

    fn request(&self, kind: u8, conn: u64, framed: &[u8]) -> Option<(u32, Reply)> {
        let data = framed.to_vec();
        let mut inner = self.lock();
        let entry = inner.conns.get_mut(&conn)?;
        entry.next_seq = entry.next_seq.wrapping_add(1);
        let seq = entry.next_seq;
        let state = entry.state;
        let (tx, rx) = oneshot::channel();
        if kind == kind::OUT {
            entry.outbound.insert(seq, tx);
        } else {
            entry.inbound.insert(seq, tx);
        }
        let record = Record {
            kind,
            conn,
            seq,
            state,
            data,
        };
        self.push_record(&mut inner, record);
        Some((seq, rx))
    }

    pub fn forget(&self, conn: u64, seq: u32) {
        if let Some(entry) = self.lock().conns.get_mut(&conn) {
            entry.outbound.remove(&seq);
            entry.inbound.remove(&seq);
        }
    }

    pub fn poll(&self, out: &mut [u8], timeout: Option<Duration>) -> i32 {
        let deadline = timeout.and_then(|timeout| Instant::now().checked_add(timeout));
        let mut inner = self.lock();
        loop {
            if inner.stopped {
                return POLL_STOPPED;
            }
            if !inner.records.is_empty() {
                break;
            }
            inner = match deadline {
                None => self
                    .ready
                    .wait(inner)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return 0;
                    }
                    self.ready
                        .wait_timeout(inner, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
        let limit = out.len().min(i32::MAX as usize);
        let mut written = 0;
        while let Some(record) = inner.records.front() {
            let Some(len) = record.encode_into(&mut out[written..limit]) else {
                break;
            };
            written += len;
            inner.records.pop_front();
        }
        if written == 0 {
            let needed = inner.records.front().map_or(0, Record::encoded_len);
            return i32::try_from(needed).map_or(i32::MIN, |needed| -needed);
        }
        written as i32
    }

    pub fn push(&self, mut input: &[u8]) -> i32 {
        let mut handled = 0;
        while !input.is_empty() {
            let Some((record, used)) = Record::decode(input) else {
                return -1;
            };
            if !self.accept(record) {
                return -1;
            }
            input = &input[used..];
            handled += 1;
        }
        handled
    }

    fn accept(&self, record: Record) -> bool {
        let Record {
            kind,
            conn,
            seq,
            data,
            ..
        } = record;
        let mut inner = self.lock();
        match kind {
            kind::OUT_RESULT | kind::IN_RESULT => {
                let Some(items) = decode_list(&data) else {
                    return false;
                };
                let reply = inner.conns.get_mut(&conn).and_then(|entry| {
                    if kind == kind::OUT_RESULT {
                        entry.outbound.remove(&seq)
                    } else {
                        entry.inbound.remove(&seq)
                    }
                });
                if let Some(reply) = reply {
                    let _ = reply.send(items);
                }
            }
            kind::OUT_INJECT | kind::IN_INJECT | kind::CLOSE_REQ => {
                if !inner.conns.contains_key(&conn) {
                    return true;
                }
                let event = match kind {
                    kind::OUT_INJECT => NetEvent::OutInject { conn, data },
                    kind::IN_INJECT => NetEvent::InInject { conn, data },
                    _ => NetEvent::CloseRequest {
                        conn,
                        reason: String::from_utf8_lossy(&data).into_owned(),
                    },
                };
                if let Some(events) = &inner.events {
                    let _ = events.send(event);
                }
            }
            kind::NET_WANTS => {
                let Some(&flag) = data.first() else {
                    return false;
                };
                let on = flag != 0;
                if conn == DEFAULT_CONN {
                    inner.default_wants = on;
                } else if let Some(entry) = inner.conns.get_mut(&conn) {
                    if on {
                        entry.wants = Wants::On;
                    } else if entry.wants == Wants::On {
                        entry.wants = Wants::Draining;
                    }
                }
            }
            kind::DRAINED => {
                if let Some(entry) = inner.conns.get_mut(&conn)
                    && entry.wants == Wants::Draining
                {
                    entry.wants = Wants::Off;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u8, conn: u64, seq: u32, data: &[u8]) -> Vec<u8> {
        let record = Record {
            kind,
            conn,
            seq,
            state: state::PLAY,
            data: data.to_vec(),
        };
        let mut out = vec![0; record.encoded_len()];
        record.encode_into(&mut out).unwrap();
        out
    }

    fn drain(queue: &NetQueue) -> Vec<Record> {
        let mut buf = vec![0; 4096];
        let len = queue.poll(&mut buf, Some(Duration::ZERO));
        let mut input = &buf[..len.max(0) as usize];
        let mut records = Vec::new();
        while let Some((record, used)) = Record::decode(input) {
            records.push(record);
            input = &input[used..];
        }
        records
    }

    fn address() -> SocketAddr {
        "127.0.0.1:4000".parse().unwrap()
    }

    #[test]
    fn record_layout_is_little_endian_and_round_trips() {
        let record = Record {
            kind: kind::OUT,
            conn: 0x0102_0304_0506_0708,
            seq: 0x0A0B_0C0D,
            state: state::PLAY,
            data: vec![0xAA, 0xBB],
        };
        let mut out = [0; 32];
        let len = record.encode_into(&mut out).unwrap();
        assert_eq!(
            &out[..len],
            &[
                4, 8, 7, 6, 5, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A, 5, 2, 0, 0, 0, 0xAA, 0xBB
            ]
        );
        assert_eq!(Record::decode(&out[..len]), Some((record, len)));
        assert_eq!(Record::decode(&out[..len - 1]), None);
        assert_eq!(Record::decode(&out[..HEADER_LEN - 1]), None);
    }

    #[test]
    fn lists_round_trip_and_reject_truncation() {
        let items = vec![vec![1, 2], Vec::new(), vec![3]];
        let encoded = encode_list(&items);
        assert_eq!(decode_list(&encoded), Some(items));
        assert_eq!(decode_list(&[]), Some(Vec::new()));
        assert_eq!(decode_list(&encoded[..encoded.len() - 1]), None);
        assert_eq!(decode_list(&[1, 0]), None);
    }

    #[test]
    fn requests_complete_with_the_pushed_results() {
        let queue = NetQueue::new();
        let _events = queue.start();
        queue.open(3, address(), 779);
        queue.set_state(3, state::PLAY);
        let (out_seq, mut out) = queue.outbound(3, &[9, 1]).unwrap();
        let (in_seq, mut inbound) = queue.inbound(3, vec![8, 2]).unwrap();

        let records = drain(&queue);
        let kinds: Vec<_> = records.iter().map(|record| record.kind).collect();
        assert_eq!(kinds, [kind::OPEN, kind::STATE, kind::OUT, kind::IN]);
        assert_eq!(&records[0].data[..6], &[11, 3, 0, 0, 0xA0, 0x0F]);
        assert_eq!(&records[0].data[6..], b"127.0.0.1");
        assert_eq!((records[2].seq, records[2].state), (out_seq, state::PLAY));

        let mut pushed = record(kind::IN_RESULT, 3, in_seq, &encode_list::<&[u8]>(&[]));
        pushed.extend(record(
            kind::OUT_RESULT,
            3,
            out_seq,
            &encode_list(&[[9, 7], [9, 8]]),
        ));
        assert_eq!(queue.push(&pushed), 2);
        assert_eq!(out.try_recv().unwrap(), [vec![9, 7], vec![9, 8]]);
        assert!(inbound.try_recv().unwrap().is_empty());
    }

    #[test]
    fn closing_releases_waiters_and_unknown_connections_are_ignored() {
        let queue = NetQueue::new();
        let _events = queue.start();
        assert!(queue.outbound(3, &[1]).is_none());
        queue.open(3, address(), 779);
        let (_, mut reply) = queue.outbound(3, &[1]).unwrap();
        queue.close(3);
        assert!(reply.try_recv().is_err());
        assert_eq!(drain(&queue).last().unwrap().kind, kind::CLOSE);
        assert_eq!(queue.push(&record(kind::OUT_INJECT, 3, 0, &[1])), 1);
        assert_eq!(queue.push(&record(99, 3, 0, &[])), -1);
        assert_eq!(queue.push(&[1, 2, 3]), -1);
    }

    #[test]
    fn wants_follows_the_drain_handshake_and_injects_reach_the_channel() {
        let queue = NetQueue::new();
        let mut events = queue.start();
        queue.open(1, address(), 779);
        assert!(!queue.wants(1));
        queue.push(&record(kind::NET_WANTS, DEFAULT_CONN, 0, &[1]));
        queue.open(2, address(), 779);
        assert!(queue.wants(2) && !queue.wants(1));
        queue.push(&record(kind::NET_WANTS, 2, 0, &[0]));
        assert!(queue.wants(2));
        queue.push(&record(kind::DRAINED, 2, 0, &[]));
        assert!(!queue.wants(2));
        queue.push(&record(kind::NET_WANTS, 2, 0, &[1]));
        queue.push(&record(kind::DRAINED, 2, 0, &[]));
        assert!(queue.wants(2));

        queue.push(&record(kind::OUT_INJECT, 2, 0, &[1]));
        queue.push(&record(kind::IN_INJECT, 2, 0, &[2]));
        queue.push(&record(kind::CLOSE_REQ, 2, 0, b"\"bye\""));
        assert_eq!(
            events.try_recv().unwrap(),
            NetEvent::OutInject {
                conn: 2,
                data: vec![1]
            }
        );
        assert_eq!(
            events.try_recv().unwrap(),
            NetEvent::InInject {
                conn: 2,
                data: vec![2]
            }
        );
        assert_eq!(
            events.try_recv().unwrap(),
            NetEvent::CloseRequest {
                conn: 2,
                reason: "\"bye\"".to_string()
            }
        );
    }

    #[test]
    fn poll_blocks_times_out_reports_small_buffers_and_stops() {
        let queue = NetQueue::new();
        assert_eq!(queue.poll(&mut [0; 64], None), POLL_STOPPED);
        let _events = queue.start();
        assert_eq!(queue.poll(&mut [0; 64], Some(Duration::from_millis(5))), 0);
        std::thread::scope(|scope| {
            let poller = scope.spawn(|| queue.poll(&mut [0; 64], None));
            std::thread::sleep(Duration::from_millis(20));
            queue.open(1, address(), 779);
            assert!(poller.join().unwrap() > 0);
        });
        let (_, _reply) = queue.outbound(1, &[0; 100]).unwrap();
        assert_eq!(queue.poll(&mut [0; 64], None), -118);
        assert_eq!(queue.poll(&mut [0; 128], None), 118);
        std::thread::scope(|scope| {
            let poller = scope.spawn(|| queue.poll(&mut [0; 64], None));
            std::thread::sleep(Duration::from_millis(20));
            queue.stop();
            assert_eq!(poller.join().unwrap(), POLL_STOPPED);
        });
    }
}
