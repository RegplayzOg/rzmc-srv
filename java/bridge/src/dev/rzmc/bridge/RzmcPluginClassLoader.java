package dev.rzmc.bridge;

import io.papermc.paper.plugin.configuration.PluginMeta;
import io.papermc.paper.plugin.provider.classloader.ConfiguredPluginClassLoader;
import io.papermc.paper.plugin.provider.classloader.PluginClassLoaderGroup;
import java.io.File;
import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.List;
import java.util.logging.Logger;
import org.bukkit.plugin.PluginDescriptionFile;
import org.bukkit.plugin.java.JavaPlugin;

public final class RzmcPluginClassLoader extends URLClassLoader implements ConfiguredPluginClassLoader {
    static {
        ClassLoader.registerAsParallelCapable();
    }

    private final PluginMeta meta;
    private final PluginDescriptionFile description;
    private final File dataFolder;
    private final File jar;
    private final Logger logger;
    private final RzmcPluginLoader loader;
    private volatile JavaPlugin plugin;
    private final boolean legacy;
    private final java.security.CodeSource source;

    RzmcPluginClassLoader(RzmcPluginLoader loader, ClassLoader parent, PluginDescriptionFile description, File dataFolder, File jar, List<URL> urls, Logger logger) {
        super(urls.toArray(new URL[0]), parent);
        this.loader = loader;
        this.meta = description;
        this.description = description;
        this.dataFolder = dataFolder;
        this.jar = jar;
        this.logger = logger;
        this.legacy = Legacy.isLegacyApi(description.getAPIVersion());
        java.security.CodeSource cs = null;
        try {
            cs = new java.security.CodeSource(jar.toURI().toURL(), (java.security.CodeSigner[]) null);
        } catch (java.net.MalformedURLException ignored) {
        }
        this.source = cs;
    }

    @Override
    protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
        return loadClass(name, resolve, true, true);
    }

    @Override
    public Class<?> loadClass(String name, boolean resolve, boolean checkGlobal, boolean checkLibraries) throws ClassNotFoundException {
        try {
            return super.loadClass(name, resolve);
        } catch (ClassNotFoundException e) {
            if (checkGlobal) {
                Class<?> c = loader.classByName(name, this);
                if (c != null) {
                    return c;
                }
            }
            throw e;
        }
    }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        String path = name.replace('.', '/') + ".class";
        try (java.io.InputStream in = getResourceAsStream(path)) {
            if (in == null) {
                throw new ClassNotFoundException(name);
            }
            byte[] bytes = in.readAllBytes();
            if (legacy || Commodore.needsPass(bytes)) {
                bytes = Commodore.rewrite(bytes, legacy);
            }
            int dot = name.lastIndexOf('.');
            if (dot > 0 && getDefinedPackage(name.substring(0, dot)) == null) {
                try {
                    definePackage(name.substring(0, dot), null, null, null, null, null, null, null);
                } catch (IllegalArgumentException ignored) {
                }
            }
            return defineClass(name, bytes, 0, bytes.length, source);
        } catch (IOException e) {
            throw new ClassNotFoundException(name, e);
        }
    }

    Class<?> findOwn(String name) {
        try {
            return super.loadClass(name, false);
        } catch (ClassNotFoundException e) {
            return null;
        }
    }

    @Override
    public PluginMeta getConfiguration() {
        return meta;
    }

    @Override
    public void init(JavaPlugin plugin) {
        if (this.plugin != null) {
            throw new IllegalArgumentException("Plugin already initialized!");
        }
        this.plugin = plugin;
        plugin.init(Rzmc.server(), description, dataFolder, jar, this, meta, logger);
    }

    @Override
    public JavaPlugin getPlugin() {
        return plugin;
    }

    @Override
    public PluginClassLoaderGroup getGroup() {
        return null;
    }

    @Override
    public void close() throws IOException {
        super.close();
    }
}
