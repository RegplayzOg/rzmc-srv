use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{HostConfig, MockFacade, PluginHost, Stage};

const STUB: &str = r#"
package org.bukkit;

public class Material {
    public static final Material WOOL = null;
    public static final Material LOG = null;
    public static final Material STONE = null;
    public static final Material WOOD_SWORD = null;
    public static final Material SIGN_POST = null;

    public static Material valueOf(String name) {
        return null;
    }

    public static Material getMaterial(String name) {
        return null;
    }

    public static Material matchMaterial(String name) {
        return null;
    }
}
"#;

const MAIN: &str = r#"
package lg;

import org.bukkit.Bukkit;
import org.bukkit.Material;
import org.bukkit.inventory.ItemStack;
import org.bukkit.material.MaterialData;
import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin {
    @Override
    public void onEnable() {
        try {
            Material wool = Material.WOOL;
            getLogger().info("LEGACYCHECK field " + wool);
            getLogger().info("LEGACYCHECK stone " + Material.STONE);
            getLogger().info("LEGACYCHECK valueOf " + Material.valueOf("LOG") + " " + Material.valueOf("STONE"));
            getLogger().info("LEGACYCHECK getMaterial " + Material.getMaterial("WOOD_SWORD") + " " + Material.matchMaterial("SIGN_POST") + " " + Material.getMaterial("NOPE_X"));
            MaterialData md = new MaterialData(wool, (byte) 14);
            getLogger().info("LEGACYCHECK from " + Bukkit.getUnsafe().fromLegacy(md));
            getLogger().info("LEGACYCHECK to " + Bukkit.getUnsafe().toLegacy(Material.valueOf("RED_WOOL")));
            ItemStack s = new ItemStack(Material.WOOL, 3, (short) 5);
            getLogger().info("LEGACYCHECK stack " + s.getType() + " " + s.getAmount());
        } catch (Throwable t) {
            getLogger().severe("LEGACYCHECK threw " + t + " " + java.util.Arrays.toString(java.util.Arrays.copyOf(t.getStackTrace(), 6)));
        }
    }
}
"#;

#[test]
fn legacy_plugin_commodore_rewrite() {
    let ws = toolchain::workspace_root();
    if toolchain::java_tool("javac").is_err() {
        println!("skipping legacy: JDK missing");
        return;
    }
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("legacy");
    let _ = fs::remove_dir_all(&server);
    fs::create_dir_all(server.join("plugins")).unwrap();
    let stub_dir = server.join("stub");
    let stub_jar = toolchain::compile_plugin(&build, &[("org/bukkit/Material.java", STUB)], &[], &stub_dir, "stub.jar");
    let _ = stub_jar;
    let stub_classes = stub_dir.join("classes");
    assert!(stub_classes.join("org").join("bukkit").join("Material.class").is_file());
    let work = server.join("build");
    let jar = toolchain::compile_plugin_with(&build, &[stub_classes.clone()], &[("lg/Main.java", MAIN)], &[("plugin.yml", "name: Legacy\nversion: 1\nmain: lg.Main\n")], &work, "Legacy.jar").expect("compile legacy");
    fs::copy(&jar, server.join("plugins").join("Legacy.jar")).unwrap();
    let _ = fs::remove_dir_all(&work);
    let _ = fs::remove_dir_all(&stub_dir);

    let facade = Arc::new(MockFacade::new(server.clone()));
    let mut cfg = HostConfig::new(server.clone(), build.runtime_classpath());
    cfg.heap_mb = 192;
    let host = PluginHost::start(cfg, facade.clone()).expect("start");
    host.load_plugins();
    host.enable_stage(Stage::Startup);
    host.enable_stage(Stage::PostWorld);
    let logs = facade.logs_text();
    host.shutdown(false);
    println!("{logs}");
    assert!(logs.contains("does not specify an api-version"), "{logs}");
    assert!(logs.contains("LEGACYCHECK field LEGACY_WOOL"), "{logs}");
    assert!(logs.contains("LEGACYCHECK stone STONE"), "{logs}");
    assert!(logs.contains("LEGACYCHECK valueOf LEGACY_LOG STONE"), "{logs}");
    assert!(logs.contains("LEGACYCHECK getMaterial LEGACY_WOOD_SWORD LEGACY_SIGN_POST null"), "{logs}");
    assert!(logs.contains("LEGACYCHECK from RED_WOOL"), "{logs}");
    assert!(logs.contains("LEGACYCHECK to LEGACY_WOOL"), "{logs}");
    assert!(!logs.contains("LEGACYCHECK threw"), "{logs}");
    assert!(logs.contains("LEGACYCHECK stack"), "{logs}");
}
