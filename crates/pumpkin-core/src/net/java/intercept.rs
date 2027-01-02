use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;

use arc_swap::ArcSwapOption;
use bytes::Bytes;
use pumpkin_protocol::{ConnectionState, RawPacket};
use uuid::Uuid;

use super::Transformed;

pub type OutboundFuture = Pin<Box<dyn Future<Output = Transformed> + Send>>;
pub type InboundFuture = Pin<Box<dyn Future<Output = Vec<RawPacket>> + Send>>;

pub trait JavaPacketInterceptor: Send + Sync {
    fn wants(&self, conn: u64) -> bool;
    fn opened(&self, conn: u64, addr: SocketAddr, protocol: i32);
    fn state(&self, conn: u64, s: ConnectionState);
    fn player(&self, conn: u64, uuid: Uuid, entity_id: i32, name: &str);
    fn closed(&self, conn: u64);
    fn outbound(&self, conn: u64, framed: Bytes) -> OutboundFuture;
    fn inbound(&self, conn: u64, pkt: RawPacket) -> InboundFuture;
}

struct Registration {
    name: String,
    interceptor: Arc<dyn JavaPacketInterceptor>,
}

#[derive(Default)]
pub struct JavaInterception {
    slot: ArcSwapOption<Registration>,
}

impl JavaInterception {
    pub(crate) fn register(&self, name: &str, interceptor: Arc<dyn JavaPacketInterceptor>) {
        self.slot.store(Some(Arc::new(Registration {
            name: name.to_string(),
            interceptor,
        })));
    }

    pub(crate) fn unregister(&self, name: &str) -> bool {
        let owned = |slot: &Option<Arc<Registration>>| {
            slot.as_ref()
                .is_some_and(|registration| registration.name == name)
        };
        let previous = self
            .slot
            .rcu(|slot| if owned(slot) { None } else { slot.clone() });
        owned(&previous)
    }

    fn current(&self) -> Option<Arc<dyn JavaPacketInterceptor>> {
        self.slot
            .load()
            .as_ref()
            .map(|registration| registration.interceptor.clone())
    }

    pub(crate) fn active(&self, conn: u64) -> Option<Arc<dyn JavaPacketInterceptor>> {
        self.current().filter(|interceptor| interceptor.wants(conn))
    }

    pub(crate) fn opened(&self, conn: u64, addr: SocketAddr, protocol: i32) {
        if let Some(interceptor) = self.current() {
            interceptor.opened(conn, addr, protocol);
        }
    }

    pub(crate) fn state(&self, conn: u64, state: ConnectionState) {
        if let Some(interceptor) = self.current() {
            interceptor.state(conn, state);
        }
    }

    pub(crate) fn player(&self, conn: u64, uuid: Uuid, entity_id: i32, name: &str) {
        if let Some(interceptor) = self.current() {
            interceptor.player(conn, uuid, entity_id, name);
        }
    }

    pub(crate) fn closed_guard(self: &Arc<Self>, conn: u64) -> ClosedGuard {
        ClosedGuard {
            interception: self.clone(),
            conn,
        }
    }
}

pub(crate) struct ClosedGuard {
    interception: Arc<JavaInterception>,
    conn: u64,
}

impl Drop for ClosedGuard {
    fn drop(&mut self) {
        if let Some(interceptor) = self.interception.current() {
            interceptor.closed(self.conn);
        }
    }
}

#[cfg(test)]
mod tests;
