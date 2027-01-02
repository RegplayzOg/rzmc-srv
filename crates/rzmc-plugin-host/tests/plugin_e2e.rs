use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use rzmc_plugin_host::toolchain::{self, BridgeBuild};
use rzmc_plugin_host::{EventKind, HostConfig, HostEvent, InteractAction, MockFacade, PluginHost, Sender, Stage};

const MAIN: &str = r#"
package test;

import net.kyori.adventure.text.Component;
import io.papermc.paper.event.player.AsyncChatEvent;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.block.data.BlockData;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.configuration.file.FileConfiguration;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.Registry;
import org.bukkit.damage.DamageType;
import java.util.concurrent.atomic.AtomicInteger;

public class TestPlugin extends JavaPlugin implements Listener {
    public static volatile int ticks;
    public static final AtomicInteger asyncRuns = new AtomicInteger();

    @Override
    public void onLoad() {
        getLogger().info("onLoad called");
    }

    @Override
    public void onEnable() {
        saveDefaultConfig();
        FileConfiguration cfg = getConfig();
        int start = cfg.getInt("start", -1);
        cfg.set("counter", start + 41);
        saveConfig();
        getLogger().info("config start=" + start + " greeting=" + cfg.getString("greeting"));
        getServer().getPluginManager().registerEvents(this, this);
        getCommand("hello").setExecutor((CommandSender sender, Command command, String label, String[] args) -> {
            sender.sendMessage("hello " + args.length + " " + sender.getName());
            return true;
        });
        getServer().getScheduler().runTaskTimer(this, () -> {
            ticks++;
            if (ticks == 3) {
                getLogger().info("repeating task reached 3");
            }
        }, 1, 1);
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            asyncRuns.incrementAndGet();
            getLogger().info("async task on " + Thread.currentThread().getName());
        });
        getLogger().info("registry sample " + Registry.DAMAGE_TYPE.get(NamespacedKey.minecraft("generic")));
        BlockData data = Material.OAK_STAIRS.createBlockData();
        getLogger().info("blockdata " + data.getAsString());
    }

    @EventHandler(priority = EventPriority.HIGH)
    public void onBreak(BlockBreakEvent e) {
        Block b = e.getBlock();
        if (b.getType() == Material.STONE) {
            e.setCancelled(true);
        }
    }

    @EventHandler
    public void onJoin(PlayerJoinEvent e) {
        e.joinMessage(Component.text("Welcome " + e.getPlayer().getName()));
    }

    @EventHandler
    public void onChat(AsyncChatEvent e) {
        e.message(Component.text("[edited] ").append(e.message()));
    }

    @EventHandler
    public void onMove(PlayerMoveEvent e) {
        if (e.getTo().getX() > 100) {
            e.setCancelled(true);
        }
    }

    @Override
    public void onDisable() {
        getLogger().info("onDisable called ticks=" + ticks);
    }
}
"#;


const PROBE: &str = r#"
package probe;

import io.papermc.paper.event.player.AsyncChatEvent;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.entity.CreatureSpawnEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntitySpawnEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryCloseEvent;
import org.bukkit.event.inventory.InventoryOpenEvent;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerLoginEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.event.server.ServerListPingEvent;
import org.bukkit.event.server.ServerLoadEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin implements Listener {
    @Override
    public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
    }

    private void seen(String name) {
        getLogger().info("probe " + name);
    }

    @EventHandler public void a(PlayerJoinEvent e) { seen("PlayerJoin"); }
    @EventHandler public void b(PlayerQuitEvent e) { seen("PlayerQuit"); }
    @EventHandler public void c(AsyncChatEvent e) { seen("AsyncChat"); }
    @EventHandler public void c2(AsyncPlayerChatEvent e) { seen("AsyncPlayerChat"); }
    @EventHandler public void d(PlayerCommandPreprocessEvent e) { seen("CommandPreprocess"); }
    @EventHandler public void f(BlockBreakEvent e) { seen("BlockBreak"); }
    @EventHandler public void g(BlockPlaceEvent e) { seen("BlockPlace"); }
    @EventHandler public void h(PlayerInteractEvent e) { seen("PlayerInteract"); }
    @EventHandler public void i(PlayerMoveEvent e) { seen("PlayerMove"); }
    @EventHandler public void j(EntityDamageEvent e) { seen(e instanceof EntityDamageByEntityEvent ? "EntityDamageByEntity" : "EntityDamage"); }
    @EventHandler public void k(PlayerDeathEvent e) { seen("PlayerDeath"); }
    @EventHandler public void l(InventoryClickEvent e) { seen("InventoryClick"); }
    @EventHandler public void m(InventoryOpenEvent e) { seen("InventoryOpen"); }
    @EventHandler public void n(InventoryCloseEvent e) { seen("InventoryClose"); }
    @EventHandler public void o(PlayerTeleportEvent e) { seen("PlayerTeleport"); }
    @EventHandler public void p(ServerListPingEvent e) { seen("ServerListPing"); }
    @EventHandler public void q(PlayerLoginEvent e) { seen("PlayerLogin"); }
    @EventHandler public void r(AsyncPlayerPreLoginEvent e) { seen("AsyncPreLogin"); }
    @EventHandler public void s(ServerLoadEvent e) { seen("ServerLoad"); }
    @EventHandler public void t(WorldLoadEvent e) { seen("WorldLoad"); }
    @EventHandler public void u(EntitySpawnEvent e) { seen("EntitySpawn"); }
    @EventHandler public void v(CreatureSpawnEvent e) { seen("CreatureSpawn"); }
}
"#;

const PLUGIN_YML: &str = "name: TestPlugin\nversion: 1.0\nmain: test.TestPlugin\napi-version: '1.21'\ndescription: Rzmc test plugin\ncommands:\n  hello:\n    description: Says hello\n    usage: /hello\n    aliases: [hi]\npermissions:\n  test.use:\n    default: op\n";

fn trivial(build: &BridgeBuild, root: &Path, plugins: &Path, name: &str, yml_extra: &str) {
    let pkg = name.to_lowercase();
    let src = format!("package {pkg};\nimport org.bukkit.plugin.java.JavaPlugin;\npublic class Main extends JavaPlugin {{ @Override public void onEnable() {{ getLogger().info(\"{name} up\"); }} }}\n");
    let yml = format!("name: {name}\nversion: 1.0\nmain: {pkg}.Main\napi-version: '1.21'\n{yml_extra}");
    let dir = root.join("build").join(name);
    let jar = toolchain::compile_plugin(build, &[(&format!("{pkg}/Main.java"), &src)], &[("plugin.yml", &yml)], &dir, &format!("{name}.jar")).unwrap();
    fs::copy(jar, plugins.join(format!("{name}.jar"))).unwrap();
}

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
fn plugin_host_end_to_end() {
    let ws = toolchain::workspace_root();
    if toolchain::java_tool("javac").is_err() {
        println!("skipping plugin_e2e: no JDK");
        return;
    }
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let root: PathBuf = ws.join(".cache").join("plugin-host").join("e2e");
    let _ = fs::remove_dir_all(&root);
    let server = root.join("server");
    let plugins = server.join("plugins");
    fs::create_dir_all(&plugins).unwrap();

    let jar = toolchain::compile_plugin(&build, &[("test/TestPlugin.java", MAIN)], &[("plugin.yml", PLUGIN_YML), ("config.yml", "start: 1\ngreeting: hi there\n")], &root.join("build").join("TestPlugin"), "TestPlugin.jar").expect("plugin compile");
    fs::copy(jar, plugins.join("TestPlugin.jar")).unwrap();
    let probe_jar = toolchain::compile_plugin(&build, &[("probe/Main.java", PROBE)], &[("plugin.yml", "name: Probe\nversion: 1.0\nmain: probe.Main\napi-version: '1.21'\n")], &root.join("build").join("Probe"), "Probe.jar").expect("probe compile");
    fs::copy(probe_jar, plugins.join("Probe.jar")).unwrap();
    trivial(&build, &root, &plugins, "Alpha", "depend: [Bravo]\n");
    trivial(&build, &root, &plugins, "Bravo", "softdepend: [Charlie]\n");
    trivial(&build, &root, &plugins, "Charlie", "");
    trivial(&build, &root, &plugins, "Delta", "loadbefore: [Alpha]\n");
    trivial(&build, &root, &plugins, "Echo", "depend: [Missing]\n");
    trivial(&build, &root, &plugins, "Foxtrot", "depend: [Golf]\n");
    trivial(&build, &root, &plugins, "Golf", "depend: [Foxtrot]\n");
    fs::write(plugins.join("broken.jar"), b"not a jar").unwrap();

    assert!(rzmc_plugin_host::has_plugin_jars(&server));
    let facade = Arc::new(MockFacade::new(server.clone()));
    let cfg = HostConfig::new(server.clone(), build.runtime_classpath());
    let rss_before = rss_mb();
    let t0 = Instant::now();
    let host = PluginHost::start(cfg, facade.clone()).expect("start host");
    println!("jvm start + bridge boot: {:?}", t0.elapsed());
    host.attach_current_thread();
    assert_eq!(host.event_names(), EventKind::NAMES.join(","));

    let t1 = Instant::now();
    let loaded = host.load_plugins();
    println!("load_plugins: {} plugins in {:?}", loaded, t1.elapsed());
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    let logs = facade.logs_text();
    println!("{logs}");

    assert_eq!(loaded, 6, "Probe TestPlugin Alpha Bravo Charlie Delta load; Echo, Foxtrot, Golf, broken fail");
    for needle in ["[TestPlugin] Loading server plugin TestPlugin v1.0", "[TestPlugin] onLoad called", "[TestPlugin] Enabling TestPlugin v1.0", "[TestPlugin] config start=1 greeting=hi there", "Unknown/missing dependency plugins: [Missing]. Please download and install these plugins to run 'Echo'.", "Circular plugin loading detected:", "Could not load 'plugins/broken.jar' in folder 'plugins'"] {
        assert!(logs.contains(needle), "log missing: {needle}");
    }
    let pos = |name: &str| logs.find(&format!("[{name}] Loading server plugin")).unwrap_or_else(|| panic!("no load line for {name}"));
    assert!(pos("Charlie") < pos("Bravo"), "softdepend order");
    assert!(pos("Bravo") < pos("Alpha"), "depend order");
    assert!(pos("Delta") < pos("Alpha"), "loadbefore order");
    assert!(logs.contains("[Alpha] Enabling Alpha v1.0"));
    assert!(logs.contains("blockdata minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]"), "blockdata proxy");
    assert!(logs.contains("registry sample DamageType{minecraft:generic}"), "registry proxy");
    assert_eq!(host.plugin_count(), 6);

    let cfg_text = fs::read_to_string(plugins.join("TestPlugin").join("config.yml")).expect("config.yml saved");
    assert!(cfg_text.contains("counter: 42"), "config content: {cfg_text}");

    {
        let st = facade.state.lock().unwrap();
        let names: Vec<&str> = st.commands.iter().map(|c| c.name.as_str()).collect();
        assert!(names.contains(&"hello"), "commands: {names:?}");
        let c = st.commands.iter().find(|c| c.name == "hello").unwrap();
        assert_eq!(c.plugin, "TestPlugin");
        assert_eq!(c.aliases, vec!["hi".to_string()]);
    }

    assert!(host.is_listening(EventKind::BlockBreak));
    assert!(host.is_listening(EventKind::PlayerJoin));
    assert!(host.is_listening(EventKind::PlayerMove));

    let alex = MockFacade::alex();
    facade.set_block("world", 3, 64, 3, rzmc_plugin_host::facade::MOCK_STONE);
    facade.set_block("world", 4, 64, 3, rzmc_plugin_host::facade::MOCK_DIRT);
    let stone = host.fire(&HostEvent::BlockBreak { player: alex, world: "world", pos: [3, 64, 3], state: 1 });
    assert!(stone.cancelled, "breaking stone must be cancelled: {}", { let l = facade.logs_text(); l[l.len().saturating_sub(2500)..].to_string() });
    let dirt = host.fire(&HostEvent::BlockBreak { player: alex, world: "world", pos: [4, 64, 3], state: 10 });
    assert!(!dirt.cancelled, "breaking dirt must pass");

    let join = host.fire(&HostEvent::PlayerJoin { player: alex, message_json: "\"Alex joined the game\"" });
    assert!(join.text.as_deref().unwrap_or("").contains("Welcome Alex"), "join message: {:?}", join.text);

    let chat = host.fire(&HostEvent::AsyncChat { player: alex, message: "hello world", asynchronous: false });
    let chat_text = chat.text.unwrap_or_default();
    assert!(chat_text.contains("[edited] ") && chat_text.contains("hello world"), "chat: {chat_text}");

    let mv = host.fire(&HostEvent::PlayerMove { player: alex, world: "world", from: [0.0, 64.0, 0.0, 0.0, 0.0], to: [150.0, 64.0, 0.0, 0.0, 0.0] });
    assert!(mv.cancelled, "far move cancelled");
    let mv_ok = host.fire(&HostEvent::PlayerMove { player: alex, world: "world", from: [0.0, 64.0, 0.0, 0.0, 0.0], to: [1.0, 64.0, 0.0, 0.0, 0.0] });
    assert!(!mv_ok.cancelled);

    let interact = host.fire(&HostEvent::PlayerInteract { player: alex, world: "world", pos: [3, 64, 3], action: InteractAction::RightClickBlock, face: 1, item: "minecraft:diamond" });
    assert!(!interact.cancelled);


    let bob = uuid::Uuid::from_u128(0x2222);
    let pose = [1.0, 64.0, 1.0, 0.0, 0.0];
    let pose2 = [2.0, 64.0, 2.0, 90.0, 5.0];
    let fired: Vec<HostEvent> = vec![
        HostEvent::PlayerJoin { player: alex, message_json: "\"x\"" },
        HostEvent::PlayerQuit { player: alex, message_json: "\"x\"" },
        HostEvent::AsyncChat { player: alex, message: "hi", asynchronous: true },
        HostEvent::CommandPreprocess { player: alex, line: "/spawn" },
        HostEvent::BlockBreak { player: alex, world: "world", pos: [4, 64, 3], state: 10 },
        HostEvent::BlockPlace { player: alex, world: "world", pos: [4, 65, 3], state: 1, against: [4, 64, 3], item: "minecraft:stone" },
        HostEvent::PlayerInteract { player: alex, world: "world", pos: [4, 64, 3], action: InteractAction::LeftClickBlock, face: 1, item: "minecraft:diamond" },
        HostEvent::PlayerMove { player: alex, world: "world", from: pose, to: pose2 },
        HostEvent::EntityDamage { entity: bob, cause: 1, damage: 3.0, damager: Some(alex) },
        HostEvent::EntityDamage { entity: bob, cause: 1, damage: 3.0, damager: None },
        HostEvent::PlayerDeath { player: alex, message_json: "\"Alex died\"", exp: 7 },
        HostEvent::InventoryClick { player: alex, slot: 3, click: 0 },
        HostEvent::InventoryOpen { player: alex },
        HostEvent::InventoryClose { player: alex },
        HostEvent::PlayerTeleport { player: alex, from_world: "world", to_world: "world", from: pose, to: pose2, cause: 0 },
        HostEvent::ServerListPing { address: "127.0.0.1", motd_json: "\"motd\"", online: 1, max: 20, version: "26.3", protocol: 777 },
        HostEvent::PlayerLogin { player: alex, name: "Alex", address: "127.0.0.1" },
        HostEvent::AsyncPreLogin { player: alex, name: "Alex", address: "127.0.0.1" },
        HostEvent::ServerLoad { reload: false },
        HostEvent::WorldLoad { world: "world" },
        HostEvent::EntitySpawn { entity: bob },
        HostEvent::CreatureSpawn { entity: bob, reason: 0 },
    ];
    for ev in &fired {
        let _ = host.fire(ev);
    }
    let logs = facade.logs_text();
    let mut missing: Vec<&str> = Vec::new();
    for name in ["PlayerJoin", "PlayerQuit", "AsyncChat", "AsyncPlayerChat", "CommandPreprocess", "BlockBreak", "BlockPlace", "PlayerInteract", "PlayerMove", "EntityDamageByEntity", "EntityDamage", "PlayerDeath", "InventoryClick", "InventoryOpen", "InventoryClose", "PlayerTeleport", "ServerListPing", "PlayerLogin", "AsyncPreLogin", "ServerLoad", "WorldLoad", "EntitySpawn", "CreatureSpawn"] {
        if !logs.contains(&format!("[Probe] probe {name}")) {
            missing.push(name);
        }
    }
    let errors: Vec<&str> = logs.lines().filter(|l| l.contains("Could not pass event")).collect();
    assert!(missing.is_empty() && errors.is_empty(), "events missing {missing:?}; failures {errors:?}");

    for t in 1..=4u64 {
        host.tick(t);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    let logs = facade.logs_text();
    assert!(logs.contains("[TestPlugin] repeating task reached 3"), "repeating sync task");
    assert!(logs.contains("[TestPlugin] async task on Rzmc Async Task Handler"), "async task runs off the tick thread");

    assert!(host.execute_command(Sender::Player(alex), "hello", &["a", "b"]));
    assert!(host.execute_command(Sender::Player(alex), "hi", &[]));
    assert!(!host.execute_command(Sender::Player(alex), "nonexistent", &[]));
    {
        let st = facade.state.lock().unwrap();
        let msgs: Vec<&str> = st.player_messages.iter().map(|m| m.1.as_str()).collect();
        assert!(msgs.iter().any(|m| m.contains("hello 2 Alex")), "command output: {msgs:?}");
    }
    assert!(host.execute_command(Sender::Console, "plugins", &[]));
    {
        let st = facade.state.lock().unwrap();
        let all = st.console.join("\n");
        assert!(all.contains("Server Plugins (6):") && all.contains("TestPlugin") && all.contains("Bukkit Plugins:"), "plugins output: {all}");
    }
    assert!(host.execute_command(Sender::Console, "version", &["TestPlugin"]));
    assert!(host.player_has_permission(alex, "test.use") == false);
    assert!(host.tab_complete(Sender::Player(alex), "version", &["Te"]).contains(&"TestPlugin".to_string()));

    let iterations = 20000u32;
    let t = Instant::now();
    for _ in 0..iterations {
        let o = host.fire(&HostEvent::BlockBreak { player: alex, world: "world", pos: [4, 64, 3], state: 10 });
        assert!(!o.cancelled);
    }
    let per = t.elapsed().as_nanos() as f64 / iterations as f64;
    println!("BlockBreak round trip (Rust->Java listener->Rust block read x2): {:.0} ns/event", per);

    std::thread::sleep(std::time::Duration::from_millis(1500));
    let rss_after = rss_mb();
    println!("process working set before JVM {:.1} MB, with bridge + 5 plugins {:.1} MB", rss_before, rss_after);

    host.shutdown(false);
    let logs = facade.logs_text();
    assert!(logs.contains("[TestPlugin] Disabling TestPlugin v1.0"));
    assert!(logs.contains("[TestPlugin] onDisable called"));
    let _ = fs::remove_dir_all(&root);
}
