package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenPluginManager;
import io.papermc.paper.plugin.PermissionManager;
import io.papermc.paper.plugin.configuration.PluginMeta;
import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.logging.Level;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextColor;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.Bukkit;
import org.bukkit.command.Command;
import org.bukkit.command.PluginCommandYamlParser;
import org.bukkit.event.Event;
import org.bukkit.event.EventPriority;
import org.bukkit.event.HandlerList;
import org.bukkit.event.Listener;
import org.bukkit.event.server.PluginDisableEvent;
import org.bukkit.event.server.PluginEnableEvent;
import org.bukkit.permissions.Permissible;
import org.bukkit.permissions.Permission;
import org.bukkit.permissions.PermissionDefault;
import org.bukkit.plugin.EventExecutor;
import org.bukkit.plugin.IllegalPluginAccessException;
import org.bukkit.plugin.InvalidDescriptionException;
import org.bukkit.plugin.InvalidPluginException;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.PluginLoadOrder;
import org.bukkit.plugin.RegisteredListener;
import org.bukkit.plugin.UnknownDependencyException;
import org.bukkit.plugin.java.JavaPlugin;

public final class RzmcPluginManager extends GenPluginManager {
    private final org.bukkit.craftbukkit.CraftServer server;
    private final RzmcPluginLoader loader;
    private final List<Plugin> plugins = new ArrayList<>();
    private final Map<String, Plugin> lookup = new HashMap<>();
    private final List<Registration> registrations = new ArrayList<>();
    private final List<Plugin> failed = new ArrayList<>();
    private final Set<Plugin> bukkitStyle = new HashSet<>();
    private final Set<Plugin> paperStyle = new HashSet<>();

    private record Registration(Plugin plugin, Class<? extends Event> type) {
    }

    RzmcPluginManager(org.bukkit.craftbukkit.CraftServer server) {
        this.server = server;
        this.loader = new RzmcPluginLoader(Rzmc.root());
    }

    RzmcPluginLoader loader() {
        return loader;
    }

    int loadFromFolder(File dir) {
        dir.mkdirs();
        File update = new File(dir, "update");
        File[] jars = dir.listFiles((d, n) -> n.toLowerCase(Locale.ROOT).endsWith(".jar"));
        if (jars == null) {
            return 0;
        }
        Arrays.sort(jars, Comparator.comparing(f -> f.getName().toLowerCase(Locale.ROOT)));
        Map<String, RzmcPluginLoader.Candidate> byName = new LinkedHashMap<>();
        Map<String, RzmcPluginLoader.Candidate> provided = new HashMap<>();
        for (File jar : jars) {
            RzmcPluginLoader.applyUpdate(jar, update);
            try {
                RzmcPluginLoader.Candidate c = RzmcPluginLoader.read(jar);
                String key = c.desc.getName().toLowerCase(Locale.ROOT);
                if (key.equals("spark")) {
                    Rzmc.logServer(2, "[FileProviderSource] The spark plugin will not be loaded as this server bundles the spark profiler.");
                    continue;
                }
                if (byName.containsKey(key)) {
                    Rzmc.logServer(4, "Ambiguous plugin name `" + c.desc.getName() + "' for files `" + byName.get(key).jar.getName() + "' and `" + jar.getName() + "' in `" + dir.getPath() + "'");
                    continue;
                }
                byName.put(key, c);
                for (String p : c.provides) {
                    provided.putIfAbsent(p.toLowerCase(Locale.ROOT), c);
                }
            } catch (Throwable t) {
                reportLoadFailure(jar, dir, t);
            }
        }
        List<RzmcPluginLoader.Candidate> ordered = order(byName, provided, dir);
        int loaded = 0;
        Set<String> failedNames = new HashSet<>();
        for (RzmcPluginLoader.Candidate c : ordered) {
            String missing = null;
            for (String dep : c.hard) {
                String k = dep.toLowerCase(Locale.ROOT);
                if (failedNames.contains(k)) {
                    missing = dep;
                }
            }
            if (missing != null) {
                failedNames.add(c.desc.getName().toLowerCase(Locale.ROOT));
                reportLoadFailure(c.jar, dir, new UnknownDependencyException("Unknown/missing dependency plugins: [" + missing + "]. Please download and install these plugins to run '" + c.desc.getName() + "'."));
                continue;
            }
            try {
                JavaPlugin p = loader.create(c, dir);
                plugins.add(p);
                lookup.put(p.getName().replace(' ', '_').toLowerCase(Locale.ROOT), p);
                for (String alias : c.provides) {
                    lookup.putIfAbsent(alias.replace(' ', '_').toLowerCase(Locale.ROOT), p);
                }
                (c.paper ? paperStyle : bukkitStyle).add(p);
                try {
                    p.onLoad();
                } catch (Throwable t) {
                    p.getLogger().log(Level.SEVERE, "Error occurred while loading " + p.getDescription().getFullName() + " (Is it up to date?)", t);
                }
                loaded++;
            } catch (Throwable t) {
                failedNames.add(c.desc.getName().toLowerCase(Locale.ROOT));
                reportLoadFailure(c.jar, dir, t);
            }
        }
        return loaded;
    }

    private void reportLoadFailure(File jar, File dir, Throwable t) {
        Rzmc.logServer(4, "Could not load '" + dir.getName() + "/" + jar.getName() + "' in folder '" + dir.getName() + "'");
        Throwable root = t instanceof InvalidPluginException && t.getCause() != null ? t.getCause() : t;
        java.io.StringWriter w = new java.io.StringWriter();
        root.printStackTrace(new java.io.PrintWriter(w));
        Rzmc.logServer(4, w.toString().stripTrailing());
    }

    private List<RzmcPluginLoader.Candidate> order(Map<String, RzmcPluginLoader.Candidate> byName, Map<String, RzmcPluginLoader.Candidate> provided, File dir) {
        Map<RzmcPluginLoader.Candidate, Set<RzmcPluginLoader.Candidate>> before = new LinkedHashMap<>();
        for (RzmcPluginLoader.Candidate c : byName.values()) {
            before.put(c, new LinkedHashSet<>());
        }
        List<RzmcPluginLoader.Candidate> removed = new ArrayList<>();
        for (RzmcPluginLoader.Candidate c : byName.values()) {
            List<String> missing = new ArrayList<>();
            for (String dep : c.hard) {
                if (resolve(dep, byName, provided) == null) {
                    missing.add(dep);
                }
            }
            if (!missing.isEmpty()) {
                reportLoadFailure(c.jar, dir, new UnknownDependencyException("Unknown/missing dependency plugins: " + missing + ". Please download and install these plugins to run '" + c.desc.getName() + "'."));
                removed.add(c);
            }
        }
        boolean changed = true;
        while (changed) {
            changed = false;
            for (RzmcPluginLoader.Candidate c : byName.values()) {
                if (removed.contains(c)) {
                    continue;
                }
                for (String dep : c.hard) {
                    RzmcPluginLoader.Candidate d = resolve(dep, byName, provided);
                    if (d != null && removed.contains(d)) {
                        reportLoadFailure(c.jar, dir, new UnknownDependencyException("Unknown/missing dependency plugins: [" + dep + "]. Please download and install these plugins to run '" + c.desc.getName() + "'."));
                        removed.add(c);
                        changed = true;
                        break;
                    }
                }
            }
        }
        for (RzmcPluginLoader.Candidate c : byName.values()) {
            if (removed.contains(c)) {
                continue;
            }
            for (String dep : concat(c.desc.getDepend(), c.desc.getSoftDepend())) {
                RzmcPluginLoader.Candidate d = resolve(dep, byName, provided);
                if (d != null && d != c && !removed.contains(d)) {
                    before.get(c).add(d);
                }
            }
            for (String lb : c.loadAfter) {
                RzmcPluginLoader.Candidate d = resolve(lb, byName, provided);
                if (d != null && d != c && !removed.contains(d)) {
                    before.get(d).add(c);
                }
            }
        }
        List<RzmcPluginLoader.Candidate> out = new ArrayList<>();
        Set<RzmcPluginLoader.Candidate> remaining = new LinkedHashSet<>(byName.values());
        remaining.removeAll(removed);
        while (!remaining.isEmpty()) {
            RzmcPluginLoader.Candidate next = null;
            for (RzmcPluginLoader.Candidate c : remaining) {
                if (Collections.disjoint(before.get(c), remaining)) {
                    next = c;
                    break;
                }
            }
            if (next == null) {
                reportCycle(remaining, before);
                break;
            }
            remaining.remove(next);
            out.add(next);
        }
        return out;
    }

    private void reportCycle(Set<RzmcPluginLoader.Candidate> remaining, Map<RzmcPluginLoader.Candidate, Set<RzmcPluginLoader.Candidate>> before) {
        RzmcPluginLoader.Candidate start = remaining.iterator().next();
        List<RzmcPluginLoader.Candidate> path = new ArrayList<>();
        RzmcPluginLoader.Candidate cur = start;
        while (!path.contains(cur)) {
            path.add(cur);
            RzmcPluginLoader.Candidate step = null;
            for (RzmcPluginLoader.Candidate b : before.get(cur)) {
                if (remaining.contains(b)) {
                    step = b;
                    break;
                }
            }
            if (step == null) {
                break;
            }
            cur = step;
        }
        List<String> names = new ArrayList<>();
        for (int i = path.indexOf(cur); i >= 0 && i < path.size(); i++) {
            names.add(path.get(i).desc.getName());
        }
        names.add(cur.desc.getName());
        Collections.reverse(names);
        Rzmc.logServer(4, "Circular plugin loading detected:");
        Rzmc.logServer(4, "1) " + String.join(" -> ", names));
        Rzmc.logServer(4, "Please report this to the plugin authors of the first plugin of each loop or join the PaperMC Discord server for further help.");
        Rzmc.logServer(4, "If you would like to still load these plugins, acknowledging that there may be unexpected plugin loading behavior, restart the server with -Dpaper.useLegacyPluginLoading=true");
    }

    private static List<String> concat(List<String> a, List<String> b) {
        List<String> out = new ArrayList<>(a);
        out.addAll(b);
        return out;
    }

    private static RzmcPluginLoader.Candidate resolve(String name, Map<String, RzmcPluginLoader.Candidate> byName, Map<String, RzmcPluginLoader.Candidate> provided) {
        String k = name.toLowerCase(Locale.ROOT);
        RzmcPluginLoader.Candidate c = byName.get(k);
        return c != null ? c : provided.get(k);
    }

    void enableStage(int stage) {
        PluginLoadOrder want = stage == 0 ? PluginLoadOrder.STARTUP : PluginLoadOrder.POSTWORLD;
        for (Plugin p : new ArrayList<>(plugins)) {
            if (!p.isEnabled() && p.getDescription().getLoad() == want) {
                enablePlugin(p);
            }
        }
    }

    Component pluginsComponent() {
        List<Plugin> paper = new ArrayList<>();
        List<Plugin> bukkit = new ArrayList<>();
        for (Plugin p : plugins) {
            (paperStyle.contains(p) ? paper : bukkit).add(p);
        }
        paper.sort(Comparator.comparing(p -> p.getName().toLowerCase(Locale.ROOT)));
        bukkit.sort(Comparator.comparing(p -> p.getName().toLowerCase(Locale.ROOT)));
        Component out = Component.text("Server Plugins (" + plugins.size() + "):", TextColor.color(52, 159, 218));
        if (!paper.isEmpty()) {
            out = out.append(Component.newline()).append(Component.text("Paper Plugins:", TextColor.color(2, 136, 209))).append(Component.newline()).append(entries(paper));
        }
        if (!bukkit.isEmpty()) {
            out = out.append(Component.newline()).append(Component.text("Bukkit Plugins:", TextColor.color(237, 129, 6))).append(Component.newline()).append(entries(bukkit));
        }
        return out;
    }

    private static Component entries(List<Plugin> list) {
        Component out = Component.text(" - ", NamedTextColor.DARK_GRAY);
        for (int i = 0; i < list.size(); i++) {
            Plugin p = list.get(i);
            if (i > 0) {
                out = out.append(Component.text(", ", NamedTextColor.WHITE));
            }
            out = out.append(Component.text(p.getName(), p.isEnabled() ? NamedTextColor.GREEN : NamedTextColor.RED));
        }
        return out;
    }

    String describe() {
        return PlainTextComponentSerializer.plainText().serialize(pluginsComponent());
    }

    boolean hasListeners(Class<? extends Event> type) {
        synchronized (registrations) {
            for (Registration r : registrations) {
                if (r.type.isAssignableFrom(type)) {
                    return true;
                }
            }
        }
        return false;
    }

    void refreshListening() {
        recomputeListening();
    }

    private void recomputeListening() {
        boolean[] on = new boolean[Ev.COUNT];
        on[Ev.ASYNC_CHAT] = Rzmc.conversing() > 0;
        synchronized (registrations) {
            for (Registration r : registrations) {
                for (int k = 0; k < Ev.COUNT; k++) {
                    if (r.type.isAssignableFrom(Ev.CLASSES[k]) || Ev.EXTRA[k] != null && r.type.isAssignableFrom(Ev.EXTRA[k])) {
                        on[k] = true;
                    }
                }
            }
        }
        on[Ev.PLUGIN_MESSAGE] = true;
        for (int k = 0; k < Ev.COUNT; k++) {
            Natives.setListening(k, on[k]);
        }
        java.util.Set<String> now = new java.util.HashSet<>();
        synchronized (registrations) {
            for (Class<? extends Event> c : GenericEvents.all()) {
                for (Registration r : registrations) {
                    if (r.type.isAssignableFrom(c)) {
                        now.add(c.getSimpleName());
                        now.add(c.getName());
                        break;
                    }
                }
            }
        }
        for (String n : now) {
            if (pushedClasses.add(n)) {
                Natives.setListeningClass(n, true);
            }
        }
        for (java.util.Iterator<String> it = pushedClasses.iterator(); it.hasNext();) {
            String n = it.next();
            if (!now.contains(n)) {
                it.remove();
                Natives.setListeningClass(n, false);
            }
        }
    }

    private final java.util.Set<String> pushedClasses = new java.util.HashSet<>();

    @Override
    public void registerInterface(Class<? extends org.bukkit.plugin.PluginLoader> loaderClass) throws IllegalArgumentException {
        throw new IllegalArgumentException("Plugin loader interfaces cannot be registered on Rzmc");
    }

    @Override
    public Plugin getPlugin(String name) {
        return lookup.get(name.replace(' ', '_').toLowerCase(Locale.ROOT));
    }

    @Override
    public Plugin[] getPlugins() {
        return plugins.toArray(new Plugin[0]);
    }

    @Override
    public boolean isPluginEnabled(String name) {
        return isPluginEnabled(getPlugin(name));
    }

    @Override
    public boolean isPluginEnabled(Plugin plugin) {
        return plugin != null && plugins.contains(plugin) && plugin.isEnabled();
    }

    @Override
    public Plugin loadPlugin(File file) throws InvalidPluginException, InvalidDescriptionException, UnknownDependencyException {
        RzmcPluginLoader.Candidate c;
        try {
            c = RzmcPluginLoader.read(file);
        } catch (java.io.IOException e) {
            throw new InvalidPluginException(e);
        }
        for (String dep : c.hard) {
            if (getPlugin(dep) == null) {
                throw new UnknownDependencyException("Unknown/missing dependency plugins: [" + dep + "]. Please download and install these plugins to run '" + c.desc.getName() + "'.");
            }
        }
        JavaPlugin p = loader.create(c, file.getParentFile());
        plugins.add(p);
        lookup.put(p.getName().replace(' ', '_').toLowerCase(Locale.ROOT), p);
        p.onLoad();
        return p;
    }

    @Override
    public Plugin[] loadPlugins(File directory) {
        int before = plugins.size();
        loadFromFolder(directory);
        return plugins.subList(before, plugins.size()).toArray(new Plugin[0]);
    }

    @Override
    public Plugin[] loadPlugins(File[] files) {
        List<Plugin> out = new ArrayList<>();
        for (File f : files) {
            try {
                out.add(loadPlugin(f));
            } catch (Exception e) {
                Rzmc.logServer(4, "Could not load '" + f.getPath() + "': " + e);
            }
        }
        return out.toArray(new Plugin[0]);
    }

    @Override
    public void disablePlugins() {
        List<Plugin> copy = new ArrayList<>(plugins);
        Collections.reverse(copy);
        for (Plugin p : copy) {
            disablePlugin(p);
        }
    }

    @Override
    public void clearPlugins() {
        disablePlugins();
        for (Plugin p : plugins) {
            loader.dropLoader(p);
        }
        plugins.clear();
        lookup.clear();
        synchronized (registrations) {
            registrations.clear();
        }
        HandlerList.unregisterAll();
        recomputeListening();
    }

    @Override
    public void callEvent(Event event) throws IllegalStateException {
        boolean primary = server.isPrimaryThread();
        if (!event.isAsynchronous() && !primary) {
            throw new IllegalStateException(event.getEventName() + " may only be triggered synchronously.");
        }
        HandlerList handlers = event.getHandlers();
        RegisteredListener[] listeners = handlers.getRegisteredListeners();
        for (RegisteredListener registration : listeners) {
            if (!registration.getPlugin().isEnabled()) {
                continue;
            }
            try {
                registration.callEvent(event);
            } catch (org.bukkit.plugin.AuthorNagException ex) {
                Plugin plugin = registration.getPlugin();
                if (plugin.isNaggable()) {
                    plugin.setNaggable(false);
                    server.getLogger().log(Level.SEVERE, String.format("Nag author(s): '%s' of '%s' about the following: %s", plugin.getDescription().getAuthors(), plugin.getDescription().getFullName(), ex.getMessage()));
                }
            } catch (Throwable ex) {
                server.getLogger().log(Level.SEVERE, "Could not pass event " + event.getEventName() + " to " + registration.getPlugin().getDescription().getFullName(), ex);
                if (!(event instanceof com.destroystokyo.paper.event.server.ServerExceptionEvent)) {
                    try {
                        callEvent(new com.destroystokyo.paper.event.server.ServerExceptionEvent(new com.destroystokyo.paper.exception.ServerEventException("Could not pass event " + event.getEventName() + " to " + registration.getPlugin().getDescription().getFullName(), ex, registration.getPlugin(), registration.getListener(), event)));
                    } catch (Throwable ignored) {
                    }
                }
            }
        }
    }

    @Override
    public void registerEvents(Listener listener, Plugin plugin) {
        if (!plugin.isEnabled()) {
            throw new IllegalPluginAccessException("Plugin attempted to register " + listener + " while not enabled");
        }
        for (Map.Entry<Class<? extends Event>, Set<RegisteredListener>> entry : loader.createRegisteredListeners(listener, plugin).entrySet()) {
            HandlerList list = RzmcPluginLoader.handlerList(entry.getKey());
            list.registerAll(entry.getValue());
            synchronized (registrations) {
                registrations.add(new Registration(plugin, entry.getKey()));
            }
        }
        recomputeListening();
    }

    @Override
    public void registerEvent(Class<? extends Event> event, Listener listener, EventPriority priority, EventExecutor executor, Plugin plugin) {
        registerEvent(event, listener, priority, executor, plugin, false);
    }

    @Override
    public void registerEvent(Class<? extends Event> event, Listener listener, EventPriority priority, EventExecutor executor, Plugin plugin, boolean ignoreCancelled) {
        if (!plugin.isEnabled()) {
            throw new IllegalPluginAccessException("Plugin attempted to register " + event + " while not enabled");
        }
        RzmcPluginLoader.handlerList(event).register(new RegisteredListener(listener, executor, priority, plugin, ignoreCancelled));
        synchronized (registrations) {
            registrations.add(new Registration(plugin, event));
        }
        recomputeListening();
    }

    @Override
    public void enablePlugin(Plugin plugin) {
        if (plugin.isEnabled()) {
            return;
        }
        List<Command> pluginCommands = PluginCommandYamlParser.parse(plugin);
        if (!pluginCommands.isEmpty()) {
            server.commandMap().registerAll(plugin.getName(), pluginCommands);
        }
        for (Permission declared : plugin.getDescription().getPermissions()) {
            try {
                addPermission(declared);
            } catch (IllegalArgumentException ignored) {
            }
        }
        try {
            loader.enablePlugin(plugin);
        } catch (Throwable ex) {
            server.getLogger().log(Level.SEVERE, "Error occurred (in the plugin loader) while enabling " + plugin.getDescription().getFullName() + " (Is it up to date?)", ex);
        }
        if (!plugin.isEnabled()) {
            cleanUp(plugin);
        }
        HandlerList.bakeAll();
        if (plugin.isEnabled()) {
            callEvent(new PluginEnableEvent(plugin));
        }
    }

    @Override
    public void disablePlugin(Plugin plugin) {
        if (!plugin.isEnabled()) {
            return;
        }
        callEvent(new PluginDisableEvent(plugin));
        try {
            loader.disablePlugin(plugin);
        } catch (Throwable ex) {
            server.getLogger().log(Level.SEVERE, "Error occurred (in the plugin loader) while disabling " + plugin.getDescription().getFullName() + " (Is it up to date?)", ex);
        }
        cleanUp(plugin);
    }

    private void cleanUp(Plugin plugin) {
        try {
            server.getScheduler().cancelTasks(plugin);
            server.getAsyncScheduler().cancelTasks(plugin);
            server.getServicesManager().unregisterAll(plugin);
            HandlerList.unregisterAll(plugin);
            server.getMessenger().unregisterIncomingPluginChannel(plugin);
            server.getMessenger().unregisterOutgoingPluginChannel(plugin);
            server.commandMap().removeOwnedBy(plugin);
        } catch (Throwable ex) {
            server.getLogger().log(Level.SEVERE, "Error occurred while cleaning up after " + plugin.getDescription().getFullName(), ex);
        }
        synchronized (registrations) {
            registrations.removeIf(r -> r.plugin == plugin);
        }
        recomputeListening();
    }

    private org.bukkit.plugin.SimplePluginManager spm() {
        return (org.bukkit.plugin.SimplePluginManager) server.getPluginManager();
    }

    @Override
    public Permission getPermission(String name) {
        return spm().permissions.get(name.toLowerCase(Locale.ROOT));
    }

    @Override
    public void addPermission(Permission perm) {
        String name = perm.getName().toLowerCase(Locale.ROOT);
        if (spm().permissions.containsKey(name)) {
            throw new IllegalArgumentException("The permission " + name + " is already defined!");
        }
        spm().permissions.put(name, perm);
        calculateDefault(perm);
        dirtyPermissibles(perm.getDefault() == PermissionDefault.TRUE || perm.getDefault() == PermissionDefault.NOT_OP, perm.getDefault() == PermissionDefault.TRUE || perm.getDefault() == PermissionDefault.OP);
    }

    private void calculateDefault(Permission perm) {
        PermissionDefault d = perm.getDefault();
        spm().defaultPerms.get(true).remove(perm);
        spm().defaultPerms.get(false).remove(perm);
        if (d == PermissionDefault.OP || d == PermissionDefault.TRUE) {
            spm().defaultPerms.get(true).add(perm);
        }
        if (d == PermissionDefault.NOT_OP || d == PermissionDefault.TRUE) {
            spm().defaultPerms.get(false).add(perm);
        }
    }

    private void dirtyPermissibles(boolean nonOp, boolean op) {
        if (nonOp) {
            for (Permissible p : new ArrayList<>(getDefaultPermSubscriptions(false))) {
                p.recalculatePermissions();
            }
        }
        if (op) {
            for (Permissible p : new ArrayList<>(getDefaultPermSubscriptions(true))) {
                p.recalculatePermissions();
            }
        }
    }

    @Override
    public void removePermission(Permission perm) {
        removePermission(perm.getName());
    }

    @Override
    public void removePermission(String name) {
        Permission p = spm().permissions.remove(name.toLowerCase(Locale.ROOT));
        if (p != null) {
            spm().defaultPerms.get(true).remove(p);
            spm().defaultPerms.get(false).remove(p);
        }
    }

    @Override
    public Set<Permission> getDefaultPermissions(boolean op) {
        return Collections.unmodifiableSet(spm().defaultPerms.get(op));
    }

    @Override
    public void recalculatePermissionDefaults(Permission perm) {
        if (perm != null && spm().permissions.containsKey(perm.getName().toLowerCase(Locale.ROOT))) {
            calculateDefault(perm);
            dirtyPermissibles(true, true);
        }
    }

    @Override
    public void subscribeToPermission(String permission, Permissible permissible) {
        spm().permSubs.computeIfAbsent(permission.toLowerCase(Locale.ROOT), k -> new java.util.WeakHashMap<>()).put(permissible, true);
    }

    @Override
    public void unsubscribeFromPermission(String permission, Permissible permissible) {
        Map<Permissible, Boolean> m = spm().permSubs.get(permission.toLowerCase(Locale.ROOT));
        if (m != null) {
            m.remove(permissible);
            if (m.isEmpty()) {
                spm().permSubs.remove(permission.toLowerCase(Locale.ROOT));
            }
        }
    }

    @Override
    public Set<Permissible> getPermissionSubscriptions(String permission) {
        Map<Permissible, Boolean> m = spm().permSubs.get(permission.toLowerCase(Locale.ROOT));
        return m == null ? Collections.emptySet() : Collections.unmodifiableSet(new HashSet<>(m.keySet()));
    }

    @Override
    public void subscribeToDefaultPerms(boolean op, Permissible permissible) {
        spm().defSubs.get(op).put(permissible, true);
    }

    @Override
    public void unsubscribeFromDefaultPerms(boolean op, Permissible permissible) {
        spm().defSubs.get(op).remove(permissible);
    }

    @Override
    public Set<Permissible> getDefaultPermSubscriptions(boolean op) {
        return Collections.unmodifiableSet(new HashSet<>(spm().defSubs.get(op).keySet()));
    }

    @Override
    public Set<Permission> getPermissions() {
        return new HashSet<>(spm().permissions.values());
    }

    @Override
    public boolean useTimings() {
        return false;
    }

    @Override
    public boolean isTransitiveDependency(PluginMeta plugin, PluginMeta depend) {
        return false;
    }

    @Override
    public void overridePermissionManager(Plugin plugin, PermissionManager manager) {
        throw new UnsupportedOperationException("Rzmc does not implement PluginManager#overridePermissionManager yet");
    }

}
