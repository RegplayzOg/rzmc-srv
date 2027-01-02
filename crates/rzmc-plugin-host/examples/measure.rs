use std::fs;
use std::sync::Arc;
use std::time::Instant;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{EventKind, HostConfig, HostEvent, MockFacade, PluginHost, Stage};

const NOOP: &str = r#"
package bench;

import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin implements Listener {
    public static int count;

    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getScheduler().runTaskTimer(this, () -> count++, 1, 1);
    }

    @EventHandler
    public void onBreak(BlockBreakEvent e) {
        count++;
    }

    @EventHandler
    public void onMove(PlayerMoveEvent e) {
        if (e.getTo().getY() > 1000) {
            e.setCancelled(true);
        }
    }
}
"#;

const READER: &str = r#"
package reader;

import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin implements Listener {
    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
    }

    @EventHandler
    public void onBreak(BlockBreakEvent e) {
        if (e.getBlock().getType() == org.bukkit.Material.STONE) {
            e.setCancelled(true);
        }
    }
}
"#;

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

fn main() {
    let ws = toolchain::workspace_root();
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let root = ws.join(".cache").join("plugin-host").join("measure");
    let _ = fs::remove_dir_all(&root);
    let server = root.join("server");
    let plugins = server.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let jar = toolchain::compile_plugin(&build, &[("bench/Main.java", NOOP)], &[("plugin.yml", "name: Bench\nversion: 1\nmain: bench.Main\napi-version: '1.21'\n")], &root.join("b1"), "Bench.jar").unwrap();
    fs::copy(jar, plugins.join("Bench.jar")).unwrap();
    let jar = toolchain::compile_plugin(&build, &[("reader/Main.java", READER)], &[("plugin.yml", "name: Reader\nversion: 1\nmain: reader.Main\napi-version: '1.21'\n")], &root.join("b2"), "Reader.jar").unwrap();
    fs::copy(jar, plugins.join("Reader.jar")).unwrap();
    let facade = Arc::new(MockFacade::new(server.clone()));
    let base = rss_mb();
    let host = PluginHost::start(HostConfig::new(server.clone(), build.runtime_classpath()), facade.clone()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let boot = rss_mb();
    host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let plugins_rss = rss_mb();
    println!("rss_mb process_base={base:.1} jvm_with_bridge={boot:.1} with_2_small_plugins={plugins_rss:.1}");
    let alex = MockFacade::alex();
    facade.set_block("world", 4, 64, 3, rzmc_plugin_host::facade::MOCK_DIRT);
    let mv = HostEvent::PlayerMove { player: alex, world: "world", from: [0.0, 64.0, 0.0, 0.0, 0.0], to: [1.0, 64.0, 0.0, 0.0, 0.0] };
    let br = HostEvent::BlockBreak { player: alex, world: "world", pos: [4, 64, 3], state: 10 };
    for _ in 0..20000 {
        host.fire(&mv);
        host.fire(&br);
    }
    let n = 200000u32;
    let t = Instant::now();
    for _ in 0..n {
        host.fire(&mv);
    }
    println!("PlayerMove  (2 listeners no-op, 10 doubles): {:.0} ns/event", t.elapsed().as_nanos() as f64 / n as f64);
    let t = Instant::now();
    for _ in 0..n {
        host.fire(&br);
    }
    println!("BlockBreak  (2 listeners; Reader does getBlock().getType() = 2 natives): {:.0} ns/event", t.elapsed().as_nanos() as f64 / n as f64);
    let t = Instant::now();
    for i in 0..n as u64 {
        host.tick(i);
    }
    println!("tick with 1 repeating sync task: {:.0} ns/tick", t.elapsed().as_nanos() as f64 / n as f64);
    println!("listening ServerListPing={} BlockBreak={}", host.is_listening(EventKind::ServerListPing), host.is_listening(EventKind::BlockBreak));
    let t = Instant::now();
    let ping = HostEvent::ServerListPing { address: "127.0.0.1", motd_json: "\"x\"", online: 0, max: 20, version: "26.3", protocol: 777 };
    for _ in 0..n {
        host.fire(&ping);
    }
    println!("unlistened event fast path: {:.1} ns/event", t.elapsed().as_nanos() as f64 / n as f64);
    host.shutdown(true);
    let _ = fs::remove_dir_all(&root);
}
