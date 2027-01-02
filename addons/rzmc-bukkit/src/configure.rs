use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use pumpkin_core::net::java::configuration::ConfigurationConnection;
use pumpkin_core::plugin::BoxFuture;
use pumpkin_core::plugin::api::events::player::player_configure::{PlayerConfigureClickEvent, PlayerConfigureCloseEvent, PlayerConfigureEvent};
use pumpkin_nbt::tag::NbtTag;
use tokio::sync::oneshot;

use crate::ops::Table;
use crate::runtime::Runtime;

struct Pending {
    connection: Arc<ConfigurationConnection>,
    done: Option<oneshot::Sender<()>>,
}

static PENDING: LazyLock<Mutex<HashMap<u64, Pending>>> = LazyLock::new(Mutex::default);

fn with<R>(id: &str, f: impl FnOnce(&mut Pending) -> R) -> Option<R> {
    let id: u64 = id.parse().ok()?;
    PENDING.lock().ok()?.get_mut(&id).map(f)
}

fn forget(id: u64) {
    if let Ok(mut pending) = PENDING.lock() {
        pending.remove(&id);
    }
}

pub(crate) fn on_configure<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerConfigureEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if !rt.listening_name("AsyncPlayerConnectionConfigureEvent") {
            return;
        }
        let connection = ev.connection.clone();
        let id = connection.id;
        let (done, wait) = oneshot::channel();
        if let Ok(mut pending) = PENDING.lock() {
            pending.insert(id, Pending { connection: connection.clone(), done: Some(done) });
        }
        let args = [
            id.to_string(),
            connection.profile.id.to_string(),
            connection.profile.name.clone(),
            connection.address.ip().to_string(),
            connection.address.port().to_string(),
            connection.server_address.clone(),
            connection.brand.clone().unwrap_or_default(),
            connection.version.protocol_version().to_string(),
        ];
        if rt.call(move |h| h.dispatch_named("RzmcConfigure", &args)).await.is_some() {
            let _ = wait.await;
        }
        forget(id);
    })
}

pub(crate) fn on_click<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerConfigureClickEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let args = [
            format!("@{}", ev.connection.id),
            ev.id.clone(),
            ev.payload.as_deref().and_then(crate::events_extra::click_snbt).unwrap_or_default(),
        ];
        rt.call_timeout(move |h| h.dispatch_named("PlayerCustomClickEvent", &args)).await;
    })
}

pub(crate) fn on_close<'a>(rt: &'a Arc<Runtime>, ev: &'a mut PlayerConfigureCloseEvent) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let connection = &ev.connection;
        let id = connection.id;
        forget(id);
        if !rt.listening_name("AsyncPlayerConnectionConfigureEvent") && !rt.listening_name("PlayerConnectionCloseEvent") {
            return;
        }
        let args = [
            id.to_string(),
            connection.profile.id.to_string(),
            connection.profile.name.clone(),
            connection.address.ip().to_string(),
        ];
        rt.call_timeout(move |h| h.dispatch_named("RzmcConfigureClose", &args)).await;
    })
}

pub(crate) fn register(t: &mut Table) {
    t.named("config.show_dialog", |_, a| {
        let NbtTag::Compound(compound) = crate::snbt::parse(a.get(1)?)? else { return None };
        with(a.first()?, |p| p.connection.show_dialog(compound))?;
        Some(String::new())
    });
    t.named("config.clear_dialog", |_, a| {
        with(a.first()?, |p| p.connection.clear_dialog())?;
        Some(String::new())
    });
    t.named("config.disconnect", |_, a| {
        let reason = crate::facade::component(a.get(1)?);
        with(a.first()?, |p| p.connection.disconnect(reason))?;
        Some(String::new())
    });
    t.named("config.done", |_, a| {
        with(a.first()?, |p| {
            if let Some(done) = p.done.take() {
                let _ = done.send(());
            }
        });
        Some(String::new())
    });
}
