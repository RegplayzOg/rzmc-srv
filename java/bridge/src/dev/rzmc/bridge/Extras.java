package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenHelpMap;
import dev.rzmc.bridge.gen.GenKeyedBossBar;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import org.bukkit.NamespacedKey;
import org.bukkit.boss.BarColor;
import org.bukkit.boss.BarFlag;
import org.bukkit.boss.BarStyle;
import org.bukkit.boss.KeyedBossBar;
import org.bukkit.entity.Player;
import org.bukkit.help.HelpTopic;
import org.bukkit.help.HelpTopicFactory;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.plugin.Plugin;

public final class Extras {
    private static final Map<NamespacedKey, Bar> BARS = new LinkedHashMap<>();
    private static final Map<String, Map<String, List<MetadataValue>>> META = new ConcurrentHashMap<>();
    private static final HelpMapImpl HELP = new HelpMapImpl();

    private Extras() {
    }

    public static HelpMapImpl help() {
        return HELP;
    }

    public static void setMetadata(String owner, String key, MetadataValue value) {
        Map<String, List<MetadataValue>> m = META.computeIfAbsent(owner, k -> new ConcurrentHashMap<>());
        List<MetadataValue> l = m.computeIfAbsent(key, k -> new ArrayList<>());
        synchronized (l) {
            l.removeIf(v -> v.getOwningPlugin() == value.getOwningPlugin());
            l.add(value);
        }
    }

    public static List<MetadataValue> getMetadata(String owner, String key) {
        Map<String, List<MetadataValue>> m = META.get(owner);
        List<MetadataValue> l = m == null ? null : m.get(key);
        if (l == null) {
            return new ArrayList<>();
        }
        synchronized (l) {
            return new ArrayList<>(l);
        }
    }

    public static boolean hasMetadata(String owner, String key) {
        return !getMetadata(owner, key).isEmpty();
    }

    public static void removeMetadata(String owner, String key, Plugin plugin) {
        Map<String, List<MetadataValue>> m = META.get(owner);
        List<MetadataValue> l = m == null ? null : m.get(key);
        if (l != null) {
            synchronized (l) {
                l.removeIf(v -> v.getOwningPlugin() == plugin);
            }
        }
    }

    public static void forgetMetadata(String owner) {
        META.remove(owner);
    }

    public static KeyedBossBar createBar(NamespacedKey key, String title, BarColor color, BarStyle style, BarFlag... flags) {
        Bar b = new Bar(key, title, color, style, flags);
        if (key != null) {
            BARS.put(key, b);
        }
        b.sync();
        return b;
    }

    public static KeyedBossBar bar(NamespacedKey key) {
        return BARS.get(key);
    }

    public static Collection<KeyedBossBar> bars() {
        return new ArrayList<>(BARS.values());
    }

    public static boolean removeBar(NamespacedKey key) {
        Bar b = BARS.remove(key);
        if (b != null) {
            b.removeAll();
            Ops.call("bossbar.remove", key.toString());
            return true;
        }
        return false;
    }

    public static final class Bar extends GenKeyedBossBar {
        private static final java.util.concurrent.atomic.AtomicLong IDS = new java.util.concurrent.atomic.AtomicLong();
        private final NamespacedKey key;
        private final String id;
        private String title;
        private BarColor color;
        private BarStyle style;
        private final Set<BarFlag> flags = EnumSet.noneOf(BarFlag.class);
        private double progress = 1.0;
        private boolean visible = true;
        private final Set<Player> players = new LinkedHashSet<>();

        Bar(NamespacedKey key, String title, BarColor color, BarStyle style, BarFlag... f) {
            this.key = key;
            this.id = key == null ? "rzmc:anon_" + IDS.incrementAndGet() : key.toString();
            this.title = title;
            this.color = color;
            this.style = style;
            for (BarFlag x : f) {
                flags.add(x);
            }
        }

        void sync() {
            StringBuilder fl = new StringBuilder();
            for (BarFlag f : flags) {
                fl.append(fl.length() == 0 ? "" : ",").append(f.name());
            }
            Ops.call("bossbar.update", id, GsonComponentSerializer.gson().serialize(LegacyComponentSerializer.legacySection().deserialize(title == null ? "" : title)), color.name(), style.name(), Double.toString(progress), fl.toString(), Boolean.toString(visible));
        }

        @Override
        public NamespacedKey getKey() {
            return key;
        }

        @Override
        public String getTitle() {
            return title;
        }

        @Override
        public void setTitle(String t) {
            title = t;
            sync();
        }

        @Override
        public BarColor getColor() {
            return color;
        }

        @Override
        public void setColor(BarColor c) {
            color = c;
            sync();
        }

        @Override
        public BarStyle getStyle() {
            return style;
        }

        @Override
        public void setStyle(BarStyle s) {
            style = s;
            sync();
        }

        @Override
        public void removeFlag(BarFlag f) {
            flags.remove(f);
            sync();
        }

        @Override
        public void addFlag(BarFlag f) {
            flags.add(f);
            sync();
        }

        @Override
        public boolean hasFlag(BarFlag f) {
            return flags.contains(f);
        }

        @Override
        public void setProgress(double p) {
            if (p < 0 || p > 1) {
                throw new IllegalArgumentException("Progress must be between 0.0 and 1.0 (" + p + ")");
            }
            progress = p;
            sync();
        }

        @Override
        public double getProgress() {
            return progress;
        }

        @Override
        public void addPlayer(Player p) {
            if (players.add(p)) {
                Ops.call("bossbar.player", id, p.getUniqueId().toString(), "add");
            }
        }

        @Override
        public void removePlayer(Player p) {
            if (players.remove(p)) {
                Ops.call("bossbar.player", id, p.getUniqueId().toString(), "remove");
            }
        }

        @Override
        public void removeAll() {
            for (Player p : new ArrayList<>(players)) {
                removePlayer(p);
            }
        }

        @Override
        public List<Player> getPlayers() {
            return new ArrayList<>(players);
        }

        @Override
        public void setVisible(boolean v) {
            visible = v;
            sync();
        }

        @Override
        public boolean isVisible() {
            return visible;
        }

        @Override
        public void show() {
            setVisible(true);
        }

        @Override
        public void hide() {
            setVisible(false);
        }

        public String id() {
            return id;
        }
    }

    public static final class Topic extends HelpTopic {
        public Topic(String name, String short_, String full, String permission) {
            this.name = name;
            this.shortText = short_;
            this.fullText = full;
            this.amendedPermission = permission;
        }

        @Override
        public boolean canSee(org.bukkit.command.CommandSender sender) {
            return amendedPermission == null || amendedPermission.isEmpty() || sender.hasPermission(amendedPermission);
        }
    }

    public static final class HelpMapImpl extends GenHelpMap {
        private final Map<String, HelpTopic> topics = new LinkedHashMap<>();
        private final Map<Class<?>, HelpTopicFactory<?>> factories = new LinkedHashMap<>();
        private final List<String> ignored = new ArrayList<>();

        @Override
        public HelpTopic getHelpTopic(String name) {
            if (name.equals("")) {
                return new Topic("", "", "", null);
            }
            return topics.get(name);
        }

        @Override
        public Collection<HelpTopic> getHelpTopics() {
            return new ArrayList<>(topics.values());
        }

        @Override
        public void addTopic(HelpTopic topic) {
            topics.putIfAbsent(topic.getName(), topic);
        }

        @Override
        public void clear() {
            topics.clear();
        }

        @Override
        public List<String> getIgnoredPlugins() {
            return ignored;
        }

        @Override
        public void registerHelpTopicFactory(Class<?> clazz, HelpTopicFactory<?> factory) {
            factories.put(clazz, factory);
        }
    }
}
