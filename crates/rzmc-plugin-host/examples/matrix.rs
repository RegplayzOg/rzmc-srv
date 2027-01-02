use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{HostConfig, MockFacade, PluginHost, Sender, Stage};

fn main() {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let ws = toolchain::workspace_root();
    let dir = ws.join(".cache").join("real-plugins");
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("matrix");
    let _ = fs::remove_dir_all(&server);
    let plugins = server.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    for n in &names {
        fs::copy(dir.join(format!("{n}.jar")), plugins.join(format!("{n}.jar"))).unwrap();
    }
    let facade = Arc::new(MockFacade::new(server.clone()));
    let mut cfg = HostConfig::new(server.clone(), build.runtime_classpath());
    cfg.heap_mb = 384;
    let host = PluginHost::start(cfg, facade.clone()).expect("start");
    let loaded = host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    std::thread::sleep(std::time::Duration::from_millis(4000));
    for t in 1..=60u64 {
        host.tick(t);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    host.execute_command(Sender::Console, "plugins", &[]);
    println!("MATRIX loaded={} plugin_count={}", loaded, host.plugin_count());
    println!("MATRIX plugins: {}", host.describe_plugins().replace('\n', " | "));
    println!("MATRIX logs:\n{}", facade.logs_text());
    host.shutdown(false);
    let missing = fs::read_to_string(server.join("rzmc-missing.txt")).unwrap_or_default();
    println!("MATRIX missing:\n{}", missing);
    std::process::exit(0);
}
