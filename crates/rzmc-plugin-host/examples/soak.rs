use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{HostConfig, HostEvent, InteractAction, MockFacade, PluginHost, Stage, wire};

const MAIN: &str = r#"
package soak;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerToggleSneakEvent;
import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin implements Listener {
    public static long count;
    private final Map<String, List<String>> data = new HashMap<>();

    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getScheduler().runTaskTimer(this, () -> {
            List<String> l = new ArrayList<>();
            for (int i = 0; i < 20; i++) {
                l.add("entry " + i + " " + count);
            }
            data.put("k" + (count % 64), l);
            count++;
        }, 1, 1);
    }

    @EventHandler
    public void onMove(PlayerMoveEvent e) {
        String s = e.getPlayer().getName() + e.getTo().getBlockX() + "," + e.getTo().getBlockZ();
        data.computeIfAbsent(s, k -> new ArrayList<>());
        if (data.size() > 512) {
            data.clear();
        }
        count++;
    }

    @EventHandler
    public void onBreak(BlockBreakEvent e) {
        count += e.getBlock().getType().ordinal() & 1;
    }

    @EventHandler
    public void onInteract(PlayerInteractEvent e) {
        count += e.getAction().ordinal() & 1;
    }

    @EventHandler
    public void onDamage(EntityDamageEvent e) {
        e.setDamage(e.getDamage() * 0.9);
    }

    @EventHandler
    public void onClick(InventoryClickEvent e) {
        count++;
    }

    @EventHandler
    public void onChat(AsyncPlayerChatEvent e) {
        e.setMessage(e.getMessage() + "!");
    }

    @EventHandler
    public void onSneak(PlayerToggleSneakEvent e) {
        count++;
    }
}
"#;

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(600);
    let ws = toolchain::workspace_root();
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("soak");
    let _ = fs::remove_dir_all(&server);
    let plugins = server.join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    let real = ws.join(".cache").join("real-plugins");
    for n in ["Vault", "PlaceholderAPI", "LuckPerms"] {
        fs::copy(real.join(format!("{n}.jar")), plugins.join(format!("{n}.jar"))).unwrap();
    }
    let jar = toolchain::compile_plugin(&build, &[("soak/Main.java", MAIN)], &[("plugin.yml", "name: Soak\nversion: 1\nmain: soak.Main\napi-version: '26.3'\n")], &server.join("build"), "Soak.jar").expect("compile soak");
    fs::copy(&jar, plugins.join("Soak.jar")).unwrap();
    let _ = fs::remove_dir_all(server.join("build"));
    let gc_log = server.join("gc.log");

    let facade = Arc::new(MockFacade::new(server.clone()));
    let mut cfg = HostConfig::new(server.clone(), build.runtime_classpath());
    cfg.heap_mb = 192;
    cfg.extra_jvm_args = vec![format!("-Xlog:gc*:file={}:time,uptime,level,tags", gc_log.display())];
    let host = PluginHost::start(cfg, facade.clone()).expect("start");
    host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    std::thread::sleep(Duration::from_secs(3));

    let player = MockFacade::alex();
    let other = Uuid::from_u128(0x2222);
    let start = Instant::now();
    let mut tick = 0u64;
    let mut fired = 0u64;
    let mut next_tick = Instant::now();
    let mut max_tick_us = 0u128;
    let mut tick_total_us = 0u128;
    let mut x = 0.0f64;
    while start.elapsed() < Duration::from_secs(seconds) {
        let t0 = Instant::now();
        tick += 1;
        host.tick(tick);
        for i in 0..60 {
            x += 0.1;
            let from = [x, 64.0, 0.0, 0.0, 0.0];
            let to = [x + 0.3, 64.0, 0.1, 5.0, 0.0];
            host.fire(&HostEvent::PlayerMove { player, world: "world", from, to });
            fired += 1;
            if i % 6 == 0 {
                host.fire(&HostEvent::BlockBreak { player, world: "world", pos: [i, 64, i], state: 1 });
                host.fire(&HostEvent::PlayerInteract { player, world: "world", pos: [i, 64, i], action: InteractAction::RightClickBlock, face: 1, item: "minecraft:stone" });
                host.fire(&HostEvent::EntityDamage { entity: other, cause: 1, damage: 3.0, damager: Some(player) });
                fired += 3;
            }
            if i % 20 == 0 {
                host.fire(&HostEvent::AsyncChat { player, message: "hello there", asynchronous: true });
                host.fire(&HostEvent::InventoryClick { player, slot: 3, click: 0 });
                host.fire_named("PlayerToggleSneakEvent", &[wire::entity(player), wire::boolean(i % 2 == 0)]);
                fired += 3;
            }
        }
        let us = t0.elapsed().as_micros();
        tick_total_us += us;
        max_tick_us = max_tick_us.max(us);
        next_tick += Duration::from_millis(50);
        let now = Instant::now();
        if next_tick > now {
            std::thread::sleep(next_tick - now);
        }
    }
    println!("SOAK seconds={seconds} ticks={tick} events={fired} avg_tick_us={} max_tick_us={}", tick_total_us / tick.max(1) as u128, max_tick_us);
    host.shutdown(false);
    let log = fs::read_to_string(&gc_log).unwrap_or_default();
    let mut full = 0;
    let mut full_max_ms = 0.0f64;
    let mut young = 0;
    let mut young_max_ms = 0.0f64;
    let mut young_total_ms = 0.0f64;
    for line in log.lines() {
        if let Some(i) = line.rfind("Pause ") {
            let tail = &line[i..];
            if let Some(ms) = tail.rsplit(' ').next().and_then(|v| v.strip_suffix("ms")).and_then(|v| v.parse::<f64>().ok()) {
                if tail.starts_with("Pause Full") {
                    full += 1;
                    full_max_ms = full_max_ms.max(ms);
                } else if tail.starts_with("Pause Young") {
                    young += 1;
                    young_max_ms = young_max_ms.max(ms);
                    young_total_ms += ms;
                }
            }
        }
    }
    println!("GC full_pauses={full} full_max_ms={full_max_ms:.2} young_pauses={young} young_max_ms={young_max_ms:.2} young_total_ms={young_total_ms:.1}");
    let tail: Vec<&str> = log.lines().filter(|l| l.contains("Pause") || l.contains("Heap")).rev().take(6).collect();
    for l in tail.iter().rev() {
        println!("GCTAIL {l}");
    }
    let errors = facade.logs_text().lines().filter(|l| l.starts_with("Error")).count();
    println!("SOAK server_error_log_lines={errors}");
    std::process::exit(0);
}
