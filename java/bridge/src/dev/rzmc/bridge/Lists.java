package dev.rzmc.bridge;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.rzmc.bridge.gen.GenOfflinePlayer;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.ParseException;
import java.text.SimpleDateFormat;
import java.time.Duration;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Date;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.BanEntry;
import org.bukkit.BanList;
import org.bukkit.Bukkit;
import org.bukkit.Location;
import org.bukkit.OfflinePlayer;
import org.bukkit.configuration.serialization.ConfigurationSerializable;
import org.bukkit.configuration.serialization.ConfigurationSerialization;
import org.bukkit.entity.Player;

public final class Lists {
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();
    private static final Map<String, Long> STAMPS = new ConcurrentHashMap<>();
    private static final Map<String, JsonArray> CACHE = new ConcurrentHashMap<>();
    static final String DATE = "yyyy-MM-dd HH:mm:ss Z";

    private Lists() {
    }

    static File file(String name) {
        File data = new File(Rzmc.root(), "data");
        data.mkdirs();
        return new File(data, name);
    }

    static synchronized JsonArray read(String name) {
        File f = file(name);
        long stamp = f.isFile() ? f.lastModified() : -1;
        Long prev = STAMPS.get(name);
        if (prev != null && prev == stamp && CACHE.containsKey(name)) {
            return CACHE.get(name);
        }
        JsonArray out = new JsonArray();
        if (f.isFile()) {
            try {
                JsonElement e = JsonParser.parseString(Files.readString(f.toPath(), StandardCharsets.UTF_8));
                if (e.isJsonArray()) {
                    out = e.getAsJsonArray();
                }
            } catch (IOException | RuntimeException ignored) {
            }
        }
        STAMPS.put(name, stamp);
        CACHE.put(name, out);
        return out;
    }

    static synchronized void write(String name, JsonArray arr) {
        File f = file(name);
        try {
            Files.writeString(f.toPath(), GSON.toJson(arr), StandardCharsets.UTF_8);
        } catch (IOException e) {
            Rzmc.logServer(4, "Failed to save " + name + ": " + e);
        }
        STAMPS.put(name, f.lastModified());
        CACHE.put(name, arr);
        Ops.call("list.reload", name);
    }

    static JsonObject find(JsonArray arr, String key, String value) {
        for (JsonElement e : arr) {
            JsonObject o = e.getAsJsonObject();
            if (o.has(key) && o.get(key).getAsString().equalsIgnoreCase(value)) {
                return o;
            }
        }
        return null;
    }

    static void remove(JsonArray arr, String key, String value) {
        for (int i = 0; i < arr.size(); i++) {
            JsonObject o = arr.get(i).getAsJsonObject();
            if (o.has(key) && o.get(key).getAsString().equalsIgnoreCase(value)) {
                arr.remove(i);
                return;
            }
        }
    }

    static UUID offlineUuid(String name) {
        return UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(StandardCharsets.UTF_8));
    }

    static String cachedName(UUID id) {
        JsonObject o = find(read("usercache.json"), "uuid", id.toString());
        return o == null ? null : o.get("name").getAsString();
    }

    public static UUID cachedUuid(String name) {
        JsonObject o = find(read("usercache.json"), "name", name);
        return o == null ? null : UUID.fromString(o.get("uuid").getAsString());
    }

    public static void remember(UUID id, String name) {
        if (id.equals(cachedUuid(name))) {
            return;
        }
        JsonArray arr = read("usercache.json");
        JsonArray next = new JsonArray();
        JsonObject e = new JsonObject();
        e.addProperty("name", name);
        e.addProperty("uuid", id.toString());
        Date exp = new Date(System.currentTimeMillis() + 30L * 24 * 3600 * 1000);
        e.addProperty("expiresOn", new SimpleDateFormat(DATE, Locale.ROOT).format(exp));
        next.add(e);
        for (JsonElement x : arr) {
            if (!x.getAsJsonObject().get("uuid").getAsString().equals(id.toString()) && next.size() < 1000) {
                next.add(x);
            }
        }
        write("usercache.json", next);
    }

    public static long playerFileTime(UUID id, boolean created) {
        File f = new File(new File(new File(new File(Rzmc.root(), Natives.serverString(6)), "players"), "data"), id + ".dat");
        return f.isFile() ? f.lastModified() : 0L;
    }

    public static OfflinePlayer offline(UUID id, String name) {
        Player online = Rzmc.playerIfOnline(id);
        if (online != null) {
            return online;
        }
        return new Offline(id, name != null ? name : cachedName(id));
    }

    public static OfflinePlayer offline(String name) {
        Player p = Bukkit.getPlayerExact(name);
        if (p != null) {
            return p;
        }
        UUID id = cachedUuid(name);
        if (id == null) {
            id = offlineUuid(name);
        }
        return offline(id, name);
    }

    public static OfflinePlayer cachedOffline(String name) {
        Player p = Bukkit.getPlayerExact(name);
        if (p != null) {
            return p;
        }
        UUID id = cachedUuid(name);
        return id == null ? null : offline(id, name);
    }

    public static OfflinePlayer[] knownPlayers() {
        Set<UUID> ids = new LinkedHashSet<>();
        for (String w : Natives.worldNames()) {
            File[] files = new File(new File(Rzmc.root(), w), "playerdata").listFiles((d, n) -> n.endsWith(".dat"));
            if (files != null) {
                for (File f : files) {
                    try {
                        ids.add(UUID.fromString(f.getName().substring(0, f.getName().length() - 4)));
                    } catch (IllegalArgumentException ignored) {
                    }
                }
            }
        }
        for (Player p : Bukkit.getOnlinePlayers()) {
            ids.add(p.getUniqueId());
        }
        List<OfflinePlayer> out = new ArrayList<>();
        for (UUID id : ids) {
            out.add(offline(id, null));
        }
        return out.toArray(new OfflinePlayer[0]);
    }

    public static Set<OfflinePlayer> listPlayers(String file) {
        Set<OfflinePlayer> out = new LinkedHashSet<>();
        for (JsonElement e : read(file)) {
            JsonObject o = e.getAsJsonObject();
            if (o.has("uuid")) {
                out.add(offline(UUID.fromString(o.get("uuid").getAsString()), o.has("name") ? o.get("name").getAsString() : null));
            }
        }
        return out;
    }

    static boolean isOp(UUID id) {
        return find(read("ops.json"), "uuid", id.toString()) != null;
    }

    static void setOp(UUID id, String name, boolean op) {
        JsonArray arr = read("ops.json");
        JsonArray next = new JsonArray();
        for (JsonElement e : arr) {
            next.add(e);
        }
        remove(next, "uuid", id.toString());
        if (op) {
            JsonObject o = new JsonObject();
            o.addProperty("uuid", id.toString());
            o.addProperty("name", name == null ? "" : name);
            o.addProperty("level", 4);
            o.addProperty("bypassesPlayerLimit", false);
            next.add(o);
        }
        write("ops.json", next);
    }

    public static boolean isWhitelisted(UUID id) {
        return whitelisted(id);
    }

    static boolean whitelisted(UUID id) {
        return find(read("whitelist.json"), "uuid", id.toString()) != null;
    }

    public static void setWhitelisted(UUID id, String name, boolean on) {
        JsonArray next = new JsonArray();
        for (JsonElement e : read("whitelist.json")) {
            next.add(e);
        }
        remove(next, "uuid", id.toString());
        if (on) {
            JsonObject o = new JsonObject();
            o.addProperty("uuid", id.toString());
            o.addProperty("name", name == null ? "" : name);
            next.add(o);
        }
        write("whitelist.json", next);
    }

    public static final class Offline extends GenOfflinePlayer implements ConfigurationSerializable {
        static {
            ConfigurationSerialization.registerClass(Offline.class, "Player");
        }

        private final UUID id;
        private final String name;

        Offline(UUID id, String name) {
            this.id = id;
            this.name = name;
        }

        public Offline(Map<String, Object> map) {
            this(UUID.fromString(String.valueOf(map.get("UUID"))), (String) map.get("name"));
        }

        public static Offline deserialize(Map<String, Object> map) {
            return new Offline(map);
        }

        @Override
        public Map<String, Object> serialize() {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("UUID", id.toString());
            return m;
        }

        @Override
        protected String rzmcOwner() {
            return "offline|" + id;
        }

        @Override
        public boolean isOnline() {
            return false;
        }

        @Override
        public boolean isConnected() {
            return false;
        }

        @Override
        public String getName() {
            return name;
        }

        @Override
        public UUID getUniqueId() {
            return id;
        }

        @Override
        public com.destroystokyo.paper.profile.PlayerProfile getPlayerProfile() {
            return Proxies.profile(id, name);
        }

        @Override
        public boolean isBanned() {
            return find(read("banned-players.json"), "uuid", id.toString()) != null;
        }

        @Override
        @SuppressWarnings("unchecked")
        public <E extends BanEntry<? super com.destroystokyo.paper.profile.PlayerProfile>> E ban(String reason, Date expires, String source) {
            return (E) Bans.profile().addBan(getPlayerProfile(), reason, expires, source);
        }

        @Override
        @SuppressWarnings("unchecked")
        public <E extends BanEntry<? super com.destroystokyo.paper.profile.PlayerProfile>> E ban(String reason, Instant expires, String source) {
            return (E) Bans.profile().addBan(getPlayerProfile(), reason, expires == null ? null : Date.from(expires), source);
        }

        @Override
        @SuppressWarnings("unchecked")
        public <E extends BanEntry<? super com.destroystokyo.paper.profile.PlayerProfile>> E ban(String reason, Duration duration, String source) {
            return (E) Bans.profile().addBan(getPlayerProfile(), reason, duration == null ? null : Date.from(Instant.now().plus(duration)), source);
        }

        @Override
        public boolean isWhitelisted() {
            return whitelisted(id);
        }

        @Override
        public void setWhitelisted(boolean value) {
            Lists.setWhitelisted(id, name, value);
        }

        @Override
        public Player getPlayer() {
            return null;
        }

        @Override
        public long getFirstPlayed() {
            return playerFileTime(id, true);
        }

        @Override
        public long getLastPlayed() {
            return playerFileTime(id, false);
        }

        @Override
        public boolean hasPlayedBefore() {
            return playerFileTime(id, false) != 0L;
        }

        @Override
        public long getLastLogin() {
            return getLastPlayed();
        }

        @Override
        public long getLastSeen() {
            return getLastPlayed();
        }

        @Override
        public Location getLocation() {
            String[] data = OfflineData.read(id);
            return data == null ? null : OfflineData.location(data);
        }

        @Override
        public Location getBedSpawnLocation() {
            return getRespawnLocation();
        }

        @Override
        public Location getRespawnLocation() {
            String[] data = OfflineData.read(id);
            return data == null ? null : OfflineData.respawn(data);
        }

        @Override
        public boolean isOp() {
            return Lists.isOp(id);
        }

        @Override
        public void setOp(boolean value) {
            Lists.setOp(id, name, value);
        }

        @Override
        public io.papermc.paper.persistence.PersistentDataContainerView getPersistentDataContainer() {
            return RzmcPdc.holder("offline", id.toString());
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof OfflinePlayer p && p.getUniqueId().equals(id);
        }

        @Override
        public int hashCode() {
            return id.hashCode();
        }

        @Override
        public String toString() {
            return "RzmcOfflinePlayer[UUID=" + id + "]";
        }
    }

    public static final class Bans {
        private Bans() {
        }

        private static final Map<BanList.Type, Object> LISTS = new ConcurrentHashMap<>();

        public static org.bukkit.ban.ProfileBanList profile() {
            return (org.bukkit.ban.ProfileBanList) LISTS.computeIfAbsent(BanList.Type.PROFILE, t -> new ProfileList());
        }

        public static org.bukkit.ban.IpBanList ip() {
            return (org.bukkit.ban.IpBanList) LISTS.computeIfAbsent(BanList.Type.IP, t -> new IpList());
        }

        @SuppressWarnings({"unchecked", "rawtypes"})
        public static BanList<?> of(BanList.Type type) {
            return type == BanList.Type.IP ? ip() : profile();
        }
    }

    static Date parseDate(String s) {
        if (s == null || s.equalsIgnoreCase("forever")) {
            return null;
        }
        try {
            return new SimpleDateFormat(DATE, Locale.ROOT).parse(s);
        } catch (ParseException e) {
            return null;
        }
    }

    static String formatDate(Date d) {
        return d == null ? "forever" : new SimpleDateFormat(DATE, Locale.ROOT).format(d);
    }

    static final class Entry implements BanEntry<Object> {
        private final String file;
        private final String keyField;
        private final String key;
        private final Object target;
        private Date created;
        private String source;
        private Date expires;
        private String reason;

        Entry(String file, String keyField, String key, Object target, Date created, String source, Date expires, String reason) {
            this.file = file;
            this.keyField = keyField;
            this.key = key;
            this.target = target;
            this.created = created;
            this.source = source;
            this.expires = expires;
            this.reason = reason;
        }

        @Override
        public String getTarget() {
            return key;
        }

        @Override
        public Object getBanTarget() {
            return target;
        }

        @Override
        public Date getCreated() {
            return created;
        }

        @Override
        public void setCreated(Date d) {
            created = d;
        }

        @Override
        public String getSource() {
            return source;
        }

        @Override
        public void setSource(String s) {
            source = s;
        }

        @Override
        public Date getExpiration() {
            return expires;
        }

        @Override
        public void setExpiration(Date d) {
            expires = d;
        }

        @Override
        public String getReason() {
            return reason;
        }

        @Override
        public void setReason(String r) {
            reason = r;
        }

        @Override
        public void save() {
            JsonArray next = new JsonArray();
            for (JsonElement e : read(file)) {
                next.add(e);
            }
            Lists.remove(next, keyField, key);
            JsonObject o = new JsonObject();
            o.addProperty(keyField, key);
            if (keyField.equals("uuid") && target instanceof com.destroystokyo.paper.profile.PlayerProfile pp) {
                o.addProperty("name", pp.getName() == null ? "" : pp.getName());
            }
            o.addProperty("created", formatDate(created));
            o.addProperty("source", source == null ? "(Unknown)" : source);
            o.addProperty("expires", formatDate(expires));
            o.addProperty("reason", reason == null ? "Banned by an operator." : reason);
            next.add(o);
            write(file, next);
        }

        @Override
        public void remove() {
            JsonArray next = new JsonArray();
            for (JsonElement e : read(file)) {
                next.add(e);
            }
            Lists.remove(next, keyField, key);
            write(file, next);
        }
    }

    abstract static class BaseList {
        final String file;
        final String keyField;

        BaseList(String file, String keyField) {
            this.file = file;
            this.keyField = keyField;
        }

        Entry load(String key, Object target) {
            JsonObject o = find(read(file), keyField, key);
            if (o == null) {
                return null;
            }
            Date exp = parseDate(o.has("expires") ? o.get("expires").getAsString() : null);
            if (exp != null && exp.before(new Date())) {
                Entry e = new Entry(file, keyField, key, target, null, null, exp, null);
                e.remove();
                return null;
            }
            Date created = parseDate(o.has("created") ? o.get("created").getAsString() : null);
            return new Entry(file, keyField, key, target, created, o.has("source") ? o.get("source").getAsString() : null, exp, o.has("reason") ? o.get("reason").getAsString() : null);
        }

        Entry add(String key, Object target, String reason, Date expires, String source) {
            Entry e = new Entry(file, keyField, key, target, new Date(), source, expires, reason);
            e.save();
            return e;
        }

        Set<Entry> all() {
            Set<Entry> out = new LinkedHashSet<>();
            for (JsonElement e : new ArrayList<>(read(file).asList())) {
                Entry x = load(e.getAsJsonObject().get(keyField).getAsString(), null);
                if (x != null) {
                    out.add(x);
                }
            }
            return out;
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    static final class ProfileList extends BaseList implements org.bukkit.ban.ProfileBanList {
        ProfileList() {
            super("banned-players.json", "uuid");
        }

        private String keyOf(com.destroystokyo.paper.profile.PlayerProfile p) {
            UUID id = p.getId();
            if (id == null && p.getName() != null) {
                id = cachedUuid(p.getName());
                if (id == null) {
                    id = offlineUuid(p.getName());
                }
            }
            return id.toString();
        }

        private com.destroystokyo.paper.profile.PlayerProfile profileOf(String name) {
            UUID id = cachedUuid(name);
            return Proxies.profile(id == null ? offlineUuid(name) : id, name);
        }

        @Override
        public BanEntry getBanEntry(String name) {
            return load(keyOf(profileOf(name)), profileOf(name));
        }

        @Override
        public BanEntry getBanEntry(com.destroystokyo.paper.profile.PlayerProfile p) {
            return load(keyOf(p), p);
        }

        @Override
        public BanEntry getBanEntry(org.bukkit.profile.PlayerProfile p) {
            return load(p.getUniqueId().toString(), p);
        }

        @Override
        public BanEntry addBan(String name, String reason, Date expires, String source) {
            com.destroystokyo.paper.profile.PlayerProfile p = profileOf(name);
            return add(keyOf(p), p, reason, expires, source);
        }

        @Override
        public BanEntry addBan(com.destroystokyo.paper.profile.PlayerProfile p, String reason, Date expires, String source) {
            return add(keyOf(p), p, reason, expires, source);
        }

        @Override
        public BanEntry addBan(com.destroystokyo.paper.profile.PlayerProfile p, String reason, Instant expires, String source) {
            return add(keyOf(p), p, reason, expires == null ? null : Date.from(expires), source);
        }

        @Override
        public BanEntry addBan(com.destroystokyo.paper.profile.PlayerProfile p, String reason, Duration d, String source) {
            return add(keyOf(p), p, reason, d == null ? null : Date.from(Instant.now().plus(d)), source);
        }

        @Override
        public BanEntry addBan(org.bukkit.profile.PlayerProfile p, String reason, Date expires, String source) {
            return add(p.getUniqueId().toString(), p, reason, expires, source);
        }

        @Override
        public BanEntry addBan(org.bukkit.profile.PlayerProfile p, String reason, Instant expires, String source) {
            return add(p.getUniqueId().toString(), p, reason, expires == null ? null : Date.from(expires), source);
        }

        @Override
        public BanEntry addBan(org.bukkit.profile.PlayerProfile p, String reason, Duration d, String source) {
            return add(p.getUniqueId().toString(), p, reason, d == null ? null : Date.from(Instant.now().plus(d)), source);
        }

        @Override
        public Set getBanEntries() {
            return all();
        }

        @Override
        public Set getEntries() {
            return all();
        }

        @Override
        public boolean isBanned(com.destroystokyo.paper.profile.PlayerProfile p) {
            return load(keyOf(p), p) != null;
        }

        @Override
        public boolean isBanned(org.bukkit.profile.PlayerProfile p) {
            return load(p.getUniqueId().toString(), p) != null;
        }

        @Override
        public boolean isBanned(String name) {
            return load(keyOf(profileOf(name)), null) != null;
        }

        @Override
        public void pardon(com.destroystokyo.paper.profile.PlayerProfile p) {
            BanEntry e = load(keyOf(p), p);
            if (e != null) {
                e.remove();
            }
        }

        @Override
        public void pardon(org.bukkit.profile.PlayerProfile p) {
            BanEntry e = load(p.getUniqueId().toString(), p);
            if (e != null) {
                e.remove();
            }
        }

        @Override
        public void pardon(String name) {
            BanEntry e = load(keyOf(profileOf(name)), null);
            if (e != null) {
                e.remove();
            }
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    static final class IpList extends BaseList implements org.bukkit.ban.IpBanList {
        IpList() {
            super("banned-ips.json", "ip");
        }

        @Override
        public BanEntry getBanEntry(String ip) {
            return load(ip, ip);
        }

        @Override
        public BanEntry getBanEntry(java.net.InetAddress a) {
            return load(a.getHostAddress(), a);
        }

        @Override
        public BanEntry addBan(String ip, String reason, Date expires, String source) {
            return add(ip, ip, reason, expires, source);
        }

        @Override
        public BanEntry addBan(java.net.InetAddress a, String reason, Date expires, String source) {
            return add(a.getHostAddress(), a, reason, expires, source);
        }

        @Override
        public BanEntry addBan(java.net.InetAddress a, String reason, Instant expires, String source) {
            return add(a.getHostAddress(), a, reason, expires == null ? null : Date.from(expires), source);
        }

        @Override
        public BanEntry addBan(java.net.InetAddress a, String reason, Duration d, String source) {
            return add(a.getHostAddress(), a, reason, d == null ? null : Date.from(Instant.now().plus(d)), source);
        }

        @Override
        public Set getBanEntries() {
            return all();
        }

        @Override
        public Set getEntries() {
            return all();
        }

        @Override
        public boolean isBanned(java.net.InetAddress a) {
            return load(a.getHostAddress(), a) != null;
        }

        @Override
        public boolean isBanned(String ip) {
            return load(ip, ip) != null;
        }

        @Override
        public void pardon(java.net.InetAddress a) {
            BanEntry e = load(a.getHostAddress(), a);
            if (e != null) {
                e.remove();
            }
        }

        @Override
        public void pardon(String ip) {
            BanEntry e = load(ip, ip);
            if (e != null) {
                e.remove();
            }
        }
    }
}
