package dev.rzmc.bridge;

import io.papermc.paper.plugin.bootstrap.BootstrapContext;
import io.papermc.paper.plugin.bootstrap.PluginBootstrap;
import io.papermc.paper.plugin.loader.PluginClasspathBuilder;
import io.papermc.paper.plugin.loader.PluginLoader;
import io.papermc.paper.plugin.loader.library.ClassPathLibrary;
import io.papermc.paper.plugin.loader.library.LibraryStore;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.StringReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import java.util.regex.Pattern;
import org.bukkit.event.Event;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.HandlerList;
import org.bukkit.event.Listener;
import org.bukkit.plugin.AuthorNagException;
import org.bukkit.plugin.EventExecutor;
import org.bukkit.plugin.InvalidDescriptionException;
import org.bukkit.plugin.InvalidPluginException;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.PluginDescriptionFile;
import org.bukkit.plugin.RegisteredListener;
import org.bukkit.plugin.UnknownDependencyException;
import org.bukkit.plugin.java.JavaPlugin;
import org.yaml.snakeyaml.Yaml;

public final class RzmcPluginLoader implements org.bukkit.plugin.PluginLoader {
    static final class Candidate {
        File jar;
        PluginDescriptionFile desc;
        boolean paper;
        Set<String> hard = new LinkedHashSet<>();
        Set<String> loadAfter = new LinkedHashSet<>();
        Set<String> loadBefore = new LinkedHashSet<>();
        Set<String> provides = new LinkedHashSet<>();
        String bootstrapper;
        String loader;
    }

    static final class PluginLog extends Logger {
        private final String prefix;

        PluginLog(String name, String prefix) {
            super(name, null);
            this.prefix = "[" + prefix + "] ";
            setUseParentHandlers(false);
            addHandler(new NativeHandler(true));
            setLevel(Level.ALL);
        }

        @Override
        public void log(LogRecord record) {
            record.setMessage(prefix + record.getMessage());
            super.log(record);
        }
    }

    private final Map<String, RzmcPluginClassLoader> loaders = new HashMap<>();
    private final Libraries libraries;
    private final java.util.List<RzmcPluginClassLoader> loaderList = new ArrayList<>();


    RzmcPluginLoader(File root) {
        this.libraries = new Libraries(new File(root, "libraries"));
    }

    @SuppressWarnings("unchecked")
    static Candidate read(File jar) throws InvalidDescriptionException, IOException {
        try (JarFile jf = new JarFile(jar)) {
            JarEntry paperEntry = jf.getJarEntry("paper-plugin.yml");
            JarEntry entry = paperEntry != null ? paperEntry : jf.getJarEntry("plugin.yml");
            if (entry == null) {
                throw new InvalidDescriptionException("Jar does not contain plugin.yml");
            }
            Candidate c = new Candidate();
            c.jar = jar;
            c.paper = paperEntry != null;
            try (InputStream in = jf.getInputStream(entry)) {
                if (!c.paper) {
                    c.desc = new PluginDescriptionFile(new InputStreamReader(in, StandardCharsets.UTF_8));
                    c.hard.addAll(c.desc.getDepend());
                    c.loadAfter.addAll(c.desc.getLoadBefore());
                } else {
                    Object raw = new Yaml().load(new InputStreamReader(in, StandardCharsets.UTF_8));
                    if (!(raw instanceof Map)) {
                        throw new InvalidDescriptionException("paper-plugin.yml is not a map");
                    }
                    Map<String, Object> map = new HashMap<>((Map<String, Object>) raw);
                    List<String> depend = new ArrayList<>();
                    List<String> soft = new ArrayList<>();
                    List<String> lb = new ArrayList<>();
                    Object deps = map.get("dependencies");
                    if (deps instanceof Map<?, ?> dm) {
                        Object server = dm.get("server");
                        if (server instanceof Map<?, ?> sm) {
                            for (Map.Entry<?, ?> e : sm.entrySet()) {
                                String dep = String.valueOf(e.getKey());
                                Map<?, ?> opts = e.getValue() instanceof Map<?, ?> m ? m : Map.of();
                                boolean required = !Boolean.FALSE.equals(opts.get("required")) && opts.get("required") != null && Boolean.parseBoolean(String.valueOf(opts.get("required")));
                                String order = opts.get("load") == null ? "OMIT" : String.valueOf(opts.get("load")).toUpperCase(Locale.ROOT);
                                if (required) {
                                    c.hard.add(dep);
                                }
                                if (order.equals("BEFORE")) {
                                    (required ? depend : soft).add(dep);
                                } else if (order.equals("AFTER")) {
                                    lb.add(dep);
                                }
                            }
                        }
                    }
                    Map<String, Object> converted = new HashMap<>(map);
                    converted.remove("dependencies");
                    converted.put("depend", new ArrayList<>(depend));
                    converted.put("softdepend", soft);
                    converted.put("loadbefore", lb);
                    if (converted.get("name") == null || converted.get("version") == null || converted.get("main") == null) {
                        throw new InvalidDescriptionException("paper-plugin.yml is missing name, version or main");
                    }
                    c.desc = new PluginDescriptionFile(new StringReader(new Yaml().dump(converted)));
                    c.loadAfter.addAll(lb);
                    c.bootstrapper = map.get("bootstrapper") == null ? null : String.valueOf(map.get("bootstrapper"));
                    c.loader = map.get("loader") == null ? null : String.valueOf(map.get("loader"));
                }
            }
            c.provides.addAll(c.desc.getProvides());
            return c;
        }
    }

    static void applyUpdate(File jar, File updateFolder) {
        File update = new File(updateFolder, jar.getName());
        if (update.isFile()) {
            try {
                Files.copy(update.toPath(), jar.toPath(), StandardCopyOption.REPLACE_EXISTING);
                Files.delete(update.toPath());
            } catch (IOException e) {
                Rzmc.logServer(4, "Could not apply update " + update.getName() + ": " + e);
            }
        }
    }

    JavaPlugin create(Candidate c, File pluginsFolder) throws InvalidPluginException {
        PluginDescriptionFile d = c.desc;
        File data = new File(pluginsFolder.equals(new File(Rzmc.root(), "plugins")) ? Rzmc.pluginsFolder() : pluginsFolder, d.getName());
        String prefix = d.getPrefix() != null ? d.getPrefix() : d.getName();
        PluginLog log = new PluginLog(d.getName(), prefix);
        log.info("Loading server plugin " + d.getFullName());
        if (d.getAPIVersion() == null && !c.paper) {
            log.warning("Legacy plugin " + d.getFullName() + " does not specify an api-version.");
        }
        List<URL> urls = new ArrayList<>();
        try {
            urls.add(c.jar.toURI().toURL());
            List<String> libs = d.getLibraries();
            if (!libs.isEmpty()) {
                Rzmc.logServer(2, "[SpigotLibraryLoader] [" + d.getName() + "] Loading " + libs.size() + " libraries... please wait");
                for (Path p : libraries.resolve(libs, m -> Rzmc.logServer(2, "[SpigotLibraryLoader] [" + d.getName() + "] " + m))) {
                    urls.add(p.toUri().toURL());
                }
            }
        } catch (MalformedURLException e) {
            throw new InvalidPluginException(e);
        }
        urls.addAll(PluginShims.extraUrls(d.getName(), c.jar, pluginsFolder));
        ClassLoader parent = RzmcPluginLoader.class.getClassLoader();
        if (c.loader != null) {
            urls.addAll(runPluginLoader(c, parent, data, log));
        }
        RzmcPluginClassLoader cl = new RzmcPluginClassLoader(this, parent, d, data, c.jar, urls, log);
        synchronized (loaders) {
            loaders.put(d.getName().toLowerCase(Locale.ROOT), cl);
            loaderList.add(cl);
        }
        try {
            if (c.bootstrapper != null) {
                runBootstrapper(c, cl, data, log);
            }
            Class<?> main = Class.forName(d.getMain(), true, cl);
            if (!JavaPlugin.class.isAssignableFrom(main)) {
                throw new InvalidPluginException("main class `" + d.getMain() + "' must extend JavaPlugin");
            }
            Constructor<?> ctor = main.getDeclaredConstructor();
            ctor.setAccessible(true);
            return (JavaPlugin) ctor.newInstance();
        } catch (InvocationTargetException e) {
            throw new InvalidPluginException(e.getCause());
        } catch (ClassNotFoundException e) {
            throw new InvalidPluginException("Cannot find main class `" + d.getMain() + "'", e);
        } catch (ReflectiveOperationException | LinkageError e) {
            throw new InvalidPluginException(e);
        }
    }

    private List<URL> runPluginLoader(Candidate c, ClassLoader parent, File data, Logger log) {
        List<URL> out = new ArrayList<>();
        try (java.net.URLClassLoader tmp = new java.net.URLClassLoader(new URL[] {c.jar.toURI().toURL()}, parent)) {
            Object inst = Class.forName(c.loader, true, tmp).getDeclaredConstructor().newInstance();
            if (!(inst instanceof PluginLoader pl)) {
                return out;
            }
            List<Path> collected = new ArrayList<>();
            LibraryStore store = new LibraryStore() {
                @Override
                public void addLibrary(Path path) {
                    collected.add(path);
                }
            };
            PluginClasspathBuilder builder = (PluginClasspathBuilder) Proxy.newProxyInstance(parent, new Class<?>[] {PluginClasspathBuilder.class}, (proxy, method, args) -> {
                if (method.getName().equals("addLibrary")) {
                    ((ClassPathLibrary) args[0]).register(store);
                    return proxy;
                }
                if (method.getName().equals("getContext")) {
                    return context(c, data, log);
                }
                if (method.getName().equals("toString")) {
                    return "RzmcPluginClasspathBuilder";
                }
                if (method.getName().equals("hashCode")) {
                    return System.identityHashCode(proxy);
                }
                if (method.getName().equals("equals")) {
                    return proxy == args[0];
                }
                throw new UnsupportedOperationException("Rzmc does not implement PluginClasspathBuilder#" + method.getName() + " yet");
            });
            pl.classloader(builder);
            for (Path p : collected) {
                out.add(p.toUri().toURL());
            }
        } catch (Throwable t) {
            log.log(Level.SEVERE, "Could not run the plugin loader " + c.loader, t);
        }
        return out;
    }

    private Object context(Candidate c, File data, Logger log) {
        InvocationHandler h = (proxy, method, args) -> switch (method.getName()) {
            case "getConfiguration" -> c.desc;
            case "getDataDirectory" -> data.toPath();
            case "getLogger" -> log;
            case "getPluginSource" -> c.jar.toPath();
            case "toString" -> "RzmcProviderContext";
            case "hashCode" -> System.identityHashCode(proxy);
            case "equals" -> proxy == args[0];
            default -> throw new UnsupportedOperationException("Rzmc does not implement BootstrapContext#" + method.getName() + " yet");
        };
        return Proxy.newProxyInstance(RzmcPluginLoader.class.getClassLoader(), new Class<?>[] {BootstrapContext.class}, h);
    }

    private void runBootstrapper(Candidate c, ClassLoader cl, File data, Logger log) {
        try {
            Object inst = Class.forName(c.bootstrapper, true, cl).getDeclaredConstructor().newInstance();
            ((PluginBootstrap) inst).bootstrap((BootstrapContext) context(c, data, log));
        } catch (Throwable t) {
            log.log(Level.SEVERE, "Bootstrapper " + c.bootstrapper + " failed", t);
        }
    }

    Class<?> classByName(String name, RzmcPluginClassLoader requester) {
        List<RzmcPluginClassLoader> copy;
        synchronized (loaders) {
            copy = new ArrayList<>(loaderList);
        }
        for (RzmcPluginClassLoader l : copy) {
            if (l == requester) {
                continue;
            }
            Class<?> c = l.findOwn(name);
            if (c != null) {
                return c;
            }
        }
        return null;
    }

    void dropLoader(Plugin plugin) {
        RzmcPluginClassLoader cl;
        synchronized (loaders) {
            cl = loaders.remove(plugin.getName().toLowerCase(Locale.ROOT));
            loaderList.remove(cl);
        }
        if (cl != null) {
            try {
                cl.close();
            } catch (IOException ignored) {
            }
        }
    }

    @Override
    public Plugin loadPlugin(File file) throws InvalidPluginException, UnknownDependencyException {
        try {
            return create(read(file), file.getParentFile());
        } catch (InvalidDescriptionException | IOException e) {
            throw new InvalidPluginException(e);
        }
    }

    @Override
    public PluginDescriptionFile getPluginDescription(File file) throws InvalidDescriptionException {
        try {
            return read(file).desc;
        } catch (IOException e) {
            throw new InvalidDescriptionException(e);
        }
    }

    @Override
    public Pattern[] getPluginFileFilters() {
        return new Pattern[] {Pattern.compile("\\.jar$")};
    }

    static HandlerList handlerList(Class<? extends Event> type) {
        Class<?> c = type;
        while (c != null && Event.class.isAssignableFrom(c) && c != Event.class) {
            try {
                Method m = c.getDeclaredMethod("getHandlerList");
                m.setAccessible(true);
                return (HandlerList) m.invoke(null);
            } catch (NoSuchMethodException e) {
                c = c.getSuperclass();
            } catch (ReflectiveOperationException e) {
                throw new org.bukkit.plugin.IllegalPluginAccessException(e.toString());
            }
        }
        throw new org.bukkit.plugin.IllegalPluginAccessException("Unable to find handler list for event " + type.getName() + ". Static getHandlerList method required!");
    }

    @Override
    @SuppressWarnings("unchecked")
    public Map<Class<? extends Event>, Set<RegisteredListener>> createRegisteredListeners(Listener listener, Plugin plugin) {
        Map<Class<? extends Event>, Set<RegisteredListener>> ret = new HashMap<>();
        Set<Method> methods = new LinkedHashSet<>();
        try {
            for (Method m : listener.getClass().getMethods()) {
                methods.add(m);
            }
            for (Method m : listener.getClass().getDeclaredMethods()) {
                methods.add(m);
            }
        } catch (NoClassDefFoundError e) {
            plugin.getLogger().severe("Plugin " + plugin.getDescription().getFullName() + " has failed to register events for " + listener.getClass() + " because " + e.getMessage() + " does not exist.");
            return ret;
        }
        for (Method method : methods) {
            EventHandler eh = method.getAnnotation(EventHandler.class);
            if (eh == null || method.isBridge() || method.isSynthetic()) {
                continue;
            }
            if (method.getParameterCount() != 1 || !Event.class.isAssignableFrom(method.getParameterTypes()[0])) {
                plugin.getLogger().severe(plugin.getDescription().getFullName() + " attempted to register an invalid EventHandler method signature \"" + method.toGenericString() + "\" in " + listener.getClass());
                continue;
            }
            Class<? extends Event> eventClass = (Class<? extends Event>) method.getParameterTypes()[0];
            method.setAccessible(true);
            Set<RegisteredListener> set = ret.computeIfAbsent(eventClass, k -> new LinkedHashSet<>());
            EventExecutor executor = (l, event) -> {
                try {
                    if (!eventClass.isAssignableFrom(event.getClass())) {
                        return;
                    }
                    method.invoke(l, event);
                } catch (InvocationTargetException ex) {
                    throw new org.bukkit.event.EventException(ex.getCause());
                } catch (Throwable t) {
                    throw new org.bukkit.event.EventException(t);
                }
            };
            set.add(new RegisteredListener(listener, executor, eh.priority(), plugin, eh.ignoreCancelled()));
        }
        return ret;
    }

    private static String missingInternals(Throwable error) {
        for (Throwable t = error; t != null; t = t.getCause()) {
            if (!(t instanceof ClassNotFoundException || t instanceof NoClassDefFoundError || t instanceof NoSuchMethodException)) {
                continue;
            }
            String message = String.valueOf(t.getMessage()).replace('/', '.');
            if (message.startsWith("net.minecraft.") || message.startsWith("org.bukkit.craftbukkit.")) {
                return message;
            }
        }
        return null;
    }

    @Override
    public void enablePlugin(Plugin plugin) {
        if (!(plugin instanceof JavaPlugin jp)) {
            throw new IllegalArgumentException("Plugin is not associated with this PluginLoader");
        }
        if (!plugin.isEnabled()) {
            plugin.getLogger().info("Enabling " + plugin.getDescription().getFullName());
            try {
                jp.setEnabled(true);
            } catch (Throwable ex) {
                String internal = missingInternals(ex);
                if (internal != null && !Boolean.getBoolean("rzmc.nms")) {
                    Rzmc.server().getLogger().warning(plugin.getDescription().getFullName() + " needs Minecraft server internals (" + internal + ") and cannot run with nms = \"off\". It has been disabled.");
                } else {
                    Rzmc.server().getLogger().log(Level.SEVERE, "Error occurred while enabling " + plugin.getDescription().getFullName() + " (Is it up to date?)", ex);
                }
                try {
                    jp.setEnabled(false);
                } catch (Throwable ignored) {
                }
            }
        }
    }

    @Override
    public void disablePlugin(Plugin plugin) {
        if (!(plugin instanceof JavaPlugin jp)) {
            throw new IllegalArgumentException("Plugin is not associated with this PluginLoader");
        }
        if (plugin.isEnabled()) {
            plugin.getLogger().info("Disabling " + plugin.getDescription().getFullName());
            try {
                jp.setEnabled(false);
            } catch (Throwable ex) {
                Rzmc.server().getLogger().log(Level.SEVERE, "Error occurred while disabling " + plugin.getDescription().getFullName() + " (Is it up to date?)", ex);
            }
        }
    }

}
