mod chunks;
mod commands;
mod events;
mod events_extra;
mod facade;
mod codec;
mod configure;
mod items;
mod manifest;
mod net;
mod names;
mod ops;
mod perms;
mod runtime;
mod snbt;

use std::any::Any;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pumpkin_core::plugin::loader::{LoaderError, PluginLoadFuture, PluginLoader, PluginUnloadFuture};
use pumpkin_core::plugin::{Context, Plugin, PluginFuture, PluginMetadata};
use pumpkin_core::server::Server;
use tokio::sync::OnceCell;
use rzmc_plugin_host::{HostEvent, ServerFacade};

pub use manifest::Manifest;

const BRIDGE_NAME: &str = "Bukkit-Bridge";

struct Shared {
    runtime: OnceCell<Option<Arc<runtime::Runtime>>>,
    active: AtomicUsize,
    nms: String,
}

pub struct BukkitPluginLoader {
    shared: Arc<Shared>,
}

impl Default for BukkitPluginLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl BukkitPluginLoader {
    #[must_use]
    pub fn new() -> Self {
        Self::with_nms("off")
    }

    #[must_use]
    pub fn with_nms(nms: &str) -> Self {
        Self { shared: Arc::new(Shared { runtime: OnceCell::new(), active: AtomicUsize::new(0), nms: nms.to_string() }) }
    }
}

struct BukkitPlugin {
    shared: Arc<Shared>,
}

async fn start(ctx: &Arc<Context>, nms: String) -> Option<Arc<runtime::Runtime>> {
    let server: Arc<Server> = ctx.server.clone();
    let facade: Arc<dyn ServerFacade> = Arc::new(facade::PumpkinFacade::new(server.clone()));
    let mc = pumpkin_data::packet::CURRENT_MC_VERSION.to_string();
    let version = format!("Pumpkin {} (MC: {mc})", env!("CARGO_PKG_VERSION"));
    let dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let started = std::time::Instant::now();
    let rt = {
        let server = server.clone();
        tokio::task::spawn_blocking(move || runtime::Runtime::start(server, facade, dir, mc, version, nms)).await.ok()?
    };
    let rt = match rt {
        Ok(rt) => rt,
        Err(e) => {
            tracing::error!("Bukkit plugin support could not start: {e}");
            return None;
        }
    };
    runtime::set_current(Some(rt.clone()));
    let bridge_meta = PluginMetadata { name: BRIDGE_NAME.to_string(), version: env!("CARGO_PKG_VERSION").to_string(), authors: Vec::new(), description: "Bukkit event bridge".to_string(), dependencies: Vec::new(), permissions: Vec::new() };
    let bridge_ctx = Context::new(bridge_meta, server.clone(), ctx.plugin_manager.clone(), ctx.logger.clone());
    if runtime::nms_active() {
        bridge_ctx.register_java_interceptor(net::start(server.clone()));
    }
    let loaded = {
        let rt = rt.clone();
        tokio::task::spawn_blocking(move || rt.load_and_enable()).await.ok().flatten().unwrap_or(0)
    };
    events::register_all(&bridge_ctx, &rt);
    events_extra::register_all(&bridge_ctx, &rt);
    let _ = rt.call(|h| h.fire(&HostEvent::ServerLoad { reload: false })).await;
    tracing::info!("Bukkit plugin host ready: {loaded} plugin(s) enabled in {:.2}s", started.elapsed().as_secs_f64());
    Some(rt)
}

impl Plugin for BukkitPlugin {
    fn on_load(&self, ctx: Arc<Context>) -> PluginFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.shared.active.fetch_add(1, Ordering::SeqCst);
            let rt = self.shared.runtime.get_or_init(|| start(&ctx, self.shared.nms.clone())).await;
            if rt.is_some() { Ok(()) } else { Err("the Bukkit plugin host is not available".to_string()) }
        })
    }

    fn on_unload(&self, ctx: Arc<Context>) -> PluginFuture<'_, Result<(), String>> {
        Box::pin(async move {
            if self.shared.active.fetch_sub(1, Ordering::SeqCst) == 1
                && let Some(rt) = runtime::current()
            {
                runtime::set_current(None);
                if runtime::nms_active() {
                    ctx.plugin_manager.unregister_java_interceptor(BRIDGE_NAME);
                    net::stop();
                }
                let _ = tokio::task::spawn_blocking(move || rt.shutdown()).await;
                ops::flush_plugin_data();
                chunks::release_all();
            }
            Ok(())
        })
    }
}

impl PluginLoader for BukkitPluginLoader {
    fn load<'a>(&'a self, path: &'a Path) -> PluginLoadFuture<'a> {
        Box::pin(async move {
            let manifest = manifest::read_jar(path).ok_or(LoaderError::MetadataMissing)?;
            let metadata = PluginMetadata {
                name: manifest.name.clone(),
                version: manifest.version.clone(),
                authors: manifest.authors.clone(),
                description: manifest.description.clone(),
                dependencies: Vec::new(),
                permissions: Vec::new(),
            };
            let plugin: Arc<dyn Plugin> = Arc::new(BukkitPlugin { shared: self.shared.clone() });
            Ok((plugin, metadata, Box::new(manifest) as Box<dyn Any + Send + Sync>))
        })
    }

    fn can_load(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jar")) && manifest::read_jar(path).is_some()
    }

    fn unload(&self, _data: Box<dyn Any + Send + Sync>) -> PluginUnloadFuture<'_> {
        Box::pin(async { Ok(()) })
    }

    fn can_unload(&self) -> bool {
        false
    }

    fn on_tick(&self, server: &Arc<Server>) {
        if server.tick_count.load(Ordering::Relaxed) % 200 == 0 {
            ops::flush_plugin_data();
        }
        chunks::release_expired();
        if let Some(rt) = runtime::current() {
            perms::sync(&rt);
            rt.on_tick();
        }
    }

    fn binding_language(&self, _data: &(dyn Any + Send + Sync)) -> Option<String> {
        Some("bukkit".to_string())
    }
}
