use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pumpkin_core::server::Server;
use tokio::sync::oneshot;
use rzmc_plugin_host::{HostConfig, PluginHost, ServerFacade, Stage, jvm, toolchain};

type Job = Box<dyn FnOnce(&Arc<PluginHost>) + Send>;

pub const EVENT_TIMEOUT: Duration = Duration::from_secs(5);

thread_local! {
    static ON_JVM_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn on_jvm_thread() -> bool {
    ON_JVM_THREAD.with(std::cell::Cell::get)
}

pub struct Runtime {
    pub server: Arc<Server>,
    tx: Mutex<Option<mpsc::Sender<Job>>>,
    host: Mutex<Option<Arc<PluginHost>>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    tick: std::sync::atomic::AtomicU64,
    pending_ticks: std::sync::atomic::AtomicU32,
}

static NMS_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn nms_active() -> bool {
    NMS_ACTIVE.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn bridge_root() -> PathBuf {
    for var in ["PUMPKIN_BUKKIT_ROOT", "RZMC_ROOT", "WASHI_ROOT"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
        {
            return PathBuf::from(v);
        }
    }
    toolchain::workspace_root()
}

impl Runtime {
    pub fn start(server: Arc<Server>, facade: Arc<dyn ServerFacade>, server_dir: PathBuf, minecraft_version: String, server_version: String, nms: String) -> Result<Arc<Self>, String> {
        let root = bridge_root();
        let (tx, rx) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<Arc<PluginHost>, String>>();
        let handle = std::thread::Builder::new()
            .name("bukkit-jvm".to_string())
            .spawn(move || {
                ON_JVM_THREAD.with(|c| c.set(true));
                let prepared = match toolchain::prepare(&root, &server_dir, &nms) {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("could not prepare the plugin bridge: {e}")));
                        return;
                    }
                };
                if let Some(warning) = &prepared.warning {
                    tracing::warn!("{warning}");
                }
                if let Some(reason) = &prepared.reason {
                    tracing::info!("Bukkit plugin host is using NMS mode: {reason}");
                }
                let build = prepared.build;
                let mut cfg = HostConfig::new(server_dir, build.runtime_classpath());
                NMS_ACTIVE.store(build.nms, std::sync::atomic::Ordering::SeqCst);
                if build.nms {
                    cfg.heap_mb = jvm::NMS_HEAP_MB;
                    cfg.extra_jvm_args.extend(jvm::NMS_FLAGS.iter().map(|f| (*f).to_string()));
                }
                cfg.minecraft_version = minecraft_version;
                cfg.server_version = server_version;
                if let Some(mb) = std::env::var("PUMPKIN_BUKKIT_HEAP_MB").ok().and_then(|v| v.parse().ok()) {
                    cfg.heap_mb = mb;
                }
                let host = match PluginHost::start(cfg, facade) {
                    Ok(h) => Arc::new(h),
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("could not start the plugin host: {e}")));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(host.clone()));
                while let Ok(job) = rx.recv() {
                    job(&host);
                }
                if let Ok(h) = Arc::try_unwrap(host) {
                    h.shutdown(false);
                }
            })
            .map_err(|e| e.to_string())?;
        let host = ready_rx.recv().map_err(|e| e.to_string())??;
        Ok(Arc::new(Self {
            server,
            tx: Mutex::new(Some(tx)),
            host: Mutex::new(Some(host)),
            thread: Mutex::new(Some(handle)),
            tick: std::sync::atomic::AtomicU64::new(0),
            pending_ticks: std::sync::atomic::AtomicU32::new(0),
        }))
    }

    fn sender(&self) -> Option<mpsc::Sender<Job>> {
        self.tx.lock().ok()?.clone()
    }

    pub fn host(&self) -> Option<Arc<PluginHost>> {
        self.host.lock().ok()?.clone()
    }

    pub fn listening(&self, kind: rzmc_plugin_host::EventKind) -> bool {
        self.host().is_some_and(|h| h.is_listening(kind))
    }

    pub fn listening_name(&self, name: &str) -> bool {
        self.host().is_some_and(|h| h.is_listening_name(name))
    }

    pub fn submit<R: Send + 'static>(&self, f: impl FnOnce(&Arc<PluginHost>) -> R + Send + 'static) -> Option<oneshot::Receiver<R>> {
        if on_jvm_thread() {
            return None;
        }
        let (otx, orx) = oneshot::channel();
        let tx = self.sender()?;
        tx.send(Box::new(move |h| {
            let _ = otx.send(f(h));
        }))
        .ok()?;
        Some(orx)
    }

    pub async fn call<R: Send + 'static>(&self, f: impl FnOnce(&Arc<PluginHost>) -> R + Send + 'static) -> Option<R> {
        self.submit(f)?.await.ok()
    }

    pub async fn call_timeout<R: Send + 'static>(&self, f: impl FnOnce(&Arc<PluginHost>) -> R + Send + 'static) -> Option<R> {
        let rx = self.submit(f)?;
        match tokio::time::timeout(EVENT_TIMEOUT, rx).await {
            Ok(r) => r.ok(),
            Err(_) => {
                tracing::warn!("Bukkit plugin handler did not finish within {}s; continuing without its result", EVENT_TIMEOUT.as_secs());
                None
            }
        }
    }

    pub fn call_blocking<R: Send + 'static>(&self, f: impl FnOnce(&Arc<PluginHost>) -> R + Send + 'static) -> Option<R> {
        if on_jvm_thread() {
            let host = self.host()?;
            return Some(f(&host));
        }
        let rx = self.submit(f)?;
        let wait = move || rx.blocking_recv().ok();
        if tokio::runtime::Handle::try_current().is_ok() { tokio::task::block_in_place(wait) } else { wait() }
    }

    pub fn load_and_enable(&self) -> Option<i32> {
        self.call_blocking(|h| {
            let n = h.load_plugins();
            h.enable_stage(Stage::Startup);
            h.enable_stage(Stage::PostWorld);
            n
        })
    }

    pub fn on_tick(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        if self.pending_ticks.load(Relaxed) > 2 {
            return;
        }
        let n = self.tick.fetch_add(1, Relaxed) + 1;
        self.pending_ticks.fetch_add(1, Relaxed);
        let Some(tx) = self.sender() else { return };
        let rt = self.me();
        let _ = tx.send(Box::new(move |h| {
            h.tick(n);
            if let Some(rt) = rt {
                rt.pending_ticks.fetch_sub(1, Relaxed);
            }
        }));
    }

    fn me(&self) -> Option<Arc<Self>> {
        REGISTRY.lock().ok()?.clone()
    }

    pub fn shutdown(&self) {
        if let Ok(mut tx) = self.tx.lock() {
            tx.take();
        }
        if let Ok(mut h) = self.host.lock() {
            h.take();
        }
        if let Ok(mut t) = self.thread.lock()
            && let Some(t) = t.take()
        {
            let _ = t.join();
        }
    }
}

pub static REGISTRY: Mutex<Option<Arc<Runtime>>> = Mutex::new(None);

pub fn current() -> Option<Arc<Runtime>> {
    REGISTRY.lock().ok()?.clone()
}

pub fn set_current(rt: Option<Arc<Runtime>>) {
    if let Ok(mut g) = REGISTRY.lock() {
        *g = rt;
    }
}
