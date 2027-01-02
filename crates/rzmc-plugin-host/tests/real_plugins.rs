use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{HostConfig, MockFacade, PluginHost, Sender, Stage};

fn rss_mb() -> f64 {
    let pid = std::process::id();
    if cfg!(target_os = "linux") {
        return std::fs::read_to_string(format!("/proc/{pid}/status"))
            .ok()
            .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
            .map(|kb| kb / 1024.0)
            .unwrap_or(0.0);
    }
    let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &format!("(Get-Process -Id {pid}).WorkingSet64")]).output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().unwrap_or(0.0) / 1048576.0,
        Err(_) => 0.0,
    }
}

#[test]
fn real_plugins_report() {
    let ws = toolchain::workspace_root();
    let dir = ws.join(".cache").join("real-plugins");
    let names = ["Vault", "PlaceholderAPI", "LuckPerms"];
    if names.iter().any(|n| !dir.join(format!("{n}.jar")).is_file()) || toolchain::java_tool("javac").is_err() {
        println!("skipping real_plugins: jars or JDK missing");
        return;
    }
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("real");
    let _ = fs::remove_dir_all(&server);
    let plugins = server.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let only = std::env::var("RZMC_REAL_ONLY").ok();
    for n in names {
        if only.as_deref().is_none_or(|o| o == n) {
            fs::copy(dir.join(format!("{n}.jar")), plugins.join(format!("{n}.jar"))).unwrap();
        }
    }
    let facade = Arc::new(MockFacade::new(server.clone()));
    let base = rss_mb();
    let host = PluginHost::start(HostConfig::new(server.clone(), build.runtime_classpath()), facade.clone()).expect("start");
    let after_boot = rss_mb();
    let loaded = host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    std::thread::sleep(std::time::Duration::from_millis(2500));
    for t in 1..=40u64 {
        host.tick(t);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let loaded_rss = rss_mb();
    println!("REPORT loaded={} plugin_count={}", loaded, host.plugin_count());
    println!("REPORT rss_mb base={:.1} after_bridge_boot={:.1} after_plugins={:.1}", base, after_boot, loaded_rss);
    println!("REPORT plugins: {}", host.describe_plugins().replace('\n', " | "));
    host.execute_command(Sender::Console, "plugins", &[]);
    println!("REPORT logs:\n{}", facade.logs_text());
    {
        let st = facade.state.lock().unwrap();
        println!("REPORT commands: {:?}", st.commands.iter().map(|c| format!("{}({})", c.name, c.plugin)).collect::<Vec<_>>());
    }
    host.shutdown(false);
    println!("REPORT shutdown logs tail:\n{}", facade.logs_text().lines().rev().take(15).collect::<Vec<_>>().join("\n"));
}
