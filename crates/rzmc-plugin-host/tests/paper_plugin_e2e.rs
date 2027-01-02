use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use rzmc_plugin_host::toolchain;
use rzmc_plugin_host::{HostConfig, MockFacade, PluginHost, Stage};

const LOADER: &str = r#"
package pp;

import io.papermc.paper.plugin.loader.PluginClasspathBuilder;
import io.papermc.paper.plugin.loader.PluginLoader;
import io.papermc.paper.plugin.loader.library.impl.MavenLibraryResolver;
import org.eclipse.aether.artifact.DefaultArtifact;
import org.eclipse.aether.graph.Dependency;
import org.eclipse.aether.repository.RemoteRepository;

public class Loader implements PluginLoader {
    @Override
    public void classloader(PluginClasspathBuilder classpathBuilder) {
        MavenLibraryResolver resolver = new MavenLibraryResolver();
        resolver.addDependency(new Dependency(new DefaultArtifact("org.apache.commons:commons-collections4:4.4"), null));
        resolver.addRepository(new RemoteRepository.Builder("central", "default", "https://repo.maven.apache.org/maven2/").build());
        classpathBuilder.addLibrary(resolver);
    }
}
"#;

#[test]
fn paper_plugin_with_maven_library_resolver() {
    let ws = toolchain::workspace_root();
    if toolchain::java_tool("javac").is_err() {
        println!("skipping paper plugin: JDK missing");
        return;
    }
    let build = toolchain::build_bridge(&ws).expect("bridge build");
    let server: PathBuf = ws.join(".cache").join("plugin-host").join("paperplugin");
    let _ = fs::remove_dir_all(&server);
    fs::create_dir_all(server.join("plugins")).unwrap();
    let yml = "name: PaperLib\nversion: '1.0'\nmain: pp.Main\nloader: pp.Loader\napi-version: '26.3'\n";
    let jar = toolchain::compile_plugin(&build, &[("pp/Loader.java", LOADER), ("pp/Main.java", MAIN)], &[("paper-plugin.yml", yml)], &server.join("build"), "PaperLib.jar").expect("compile");
    fs::copy(&jar, server.join("plugins").join("PaperLib.jar")).unwrap();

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
    assert!(logs.contains("PAPERCHECK bag 3"), "{logs}");
}

const MAIN: &str = r#"
package pp;

import org.bukkit.plugin.java.JavaPlugin;

public class Main extends JavaPlugin {
    @Override
    public void onEnable() {
        try {
            Class<?> c = Class.forName("org.apache.commons.collections4.bag.HashBag", true, getClass().getClassLoader());
            Object bag = c.getDeclaredConstructor().newInstance();
            c.getMethod("add", Object.class, int.class).invoke(bag, "x", 3);
            getLogger().info("PAPERCHECK bag " + c.getMethod("getCount", Object.class).invoke(bag, "x"));
        } catch (Throwable t) {
            getLogger().severe("PAPERCHECK threw " + t);
        }
    }
}
"#;
