package dev.rzmc.bridge;

import com.destroystokyo.paper.profile.ProfileProperty;
import dev.rzmc.bridge.gen.GenPlayerProfile;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import org.bukkit.configuration.serialization.ConfigurationSerializable;
import org.bukkit.configuration.serialization.ConfigurationSerialization;
import org.bukkit.profile.PlayerTextures;

public final class RzmcProfile extends GenPlayerProfile implements ConfigurationSerializable {
    static {
        ConfigurationSerialization.registerClass(RzmcProfile.class, "PlayerProfile");
    }

    private UUID id;
    private String name;
    private final Map<String, ProfileProperty> properties = new LinkedHashMap<>();

    public RzmcProfile(UUID id, String name) {
        this.id = id;
        this.name = name;
    }

    public RzmcProfile(Map<String, Object> map) {
        this(map.get("uniqueId") == null ? null : UUID.fromString(String.valueOf(map.get("uniqueId"))), (String) map.get("name"));
        if (map.get("properties") instanceof java.util.List<?> l) {
            for (Object o : l) {
                if (o instanceof Map<?, ?> m) {
                    properties.put(String.valueOf(m.get("name")), new ProfileProperty(String.valueOf(m.get("name")), String.valueOf(m.get("value")), m.get("signature") == null ? null : String.valueOf(m.get("signature"))));
                }
            }
        }
    }

    public static RzmcProfile deserialize(Map<String, Object> map) {
        return new RzmcProfile(map);
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> out = new LinkedHashMap<>();
        if (id != null) {
            out.put("uniqueId", id.toString());
        }
        if (name != null) {
            out.put("name", name);
        }
        java.util.List<Map<String, Object>> props = new java.util.ArrayList<>();
        for (ProfileProperty p : properties.values()) {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("name", p.getName());
            m.put("value", p.getValue());
            if (p.getSignature() != null) {
                m.put("signature", p.getSignature());
            }
            props.add(m);
        }
        if (!props.isEmpty()) {
            out.put("properties", props);
        }
        return out;
    }

    @Override
    public UUID getId() {
        return id;
    }

    @Override
    public UUID getUniqueId() {
        return id;
    }

    @Override
    public UUID setId(UUID uuid) {
        UUID old = id;
        id = uuid;
        return old;
    }

    @Override
    public String getName() {
        return name;
    }

    @Override
    public String setName(String n) {
        String old = name;
        name = n;
        return old;
    }

    @Override
    public Set<ProfileProperty> getProperties() {
        return new LinkedHashSet<>(properties.values());
    }

    @Override
    public boolean hasProperty(String n) {
        return properties.containsKey(n);
    }

    @Override
    public void setProperty(ProfileProperty p) {
        properties.put(p.getName(), p);
    }

    @Override
    public void setProperties(Collection<ProfileProperty> ps) {
        for (ProfileProperty p : ps) {
            properties.put(p.getName(), p);
        }
    }

    @Override
    public boolean removeProperty(String n) {
        return properties.remove(n) != null;
    }

    @Override
    public void clearProperties() {
        properties.clear();
    }

    @Override
    public boolean isComplete() {
        return id != null && name != null;
    }

    @Override
    public boolean completeFromCache() {
        return completeFromCache(false);
    }

    @Override
    public boolean completeFromCache(boolean onlineMode) {
        return completeFromCache(false, onlineMode);
    }

    @Override
    public boolean completeFromCache(boolean lookupUUID, boolean onlineMode) {
        if (id == null && name != null) {
            id = Lists.cachedUuid(name);
            if (id == null && !onlineMode) {
                id = Lists.offlineUuid(name);
            }
        } else if (name == null && id != null) {
            name = Lists.cachedName(id);
        }
        return isComplete();
    }

    @Override
    public boolean complete(boolean textures) {
        return complete(textures, true);
    }

    @Override
    public boolean complete(boolean textures, boolean onlineMode) {
        boolean ok = completeFromCache(true, onlineMode);
        if (textures) {
            String r = Ops.call("profile.complete", id == null ? "" : id.toString(), name == null ? "" : name);
            if (r != null && !r.isEmpty()) {
                int bar = r.indexOf('|');
                if (bar > 0) {
                    properties.put("textures", new ProfileProperty("textures", r.substring(0, bar), bar + 1 < r.length() ? r.substring(bar + 1) : null));
                }
            }
        }
        return ok;
    }

    @Override
    public CompletableFuture<com.destroystokyo.paper.profile.PlayerProfile> update() {
        complete(true);
        return CompletableFuture.completedFuture(this);
    }

    @Override
    public boolean hasTextures() {
        return properties.containsKey("textures");
    }

    @Override
    public PlayerTextures getTextures() {
        return Textures.of(this);
    }

    @Override
    public void setTextures(PlayerTextures textures) {
        Textures.apply(this, textures);
    }

    @Override
    public RzmcProfile clone() {
        RzmcProfile c = new RzmcProfile(id, name);
        c.properties.putAll(properties);
        return c;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcProfile p && java.util.Objects.equals(id, p.id) && java.util.Objects.equals(name, p.name) && properties.equals(p.properties);
    }

    @Override
    public int hashCode() {
        return java.util.Objects.hash(id, name, properties);
    }

    @Override
    public String toString() {
        return "CraftPlayerProfile{uniqueId=" + id + ", name=" + name + ", properties=" + properties.size() + "}";
    }

    ProfileProperty property(String n) {
        return properties.get(n);
    }

    void put(ProfileProperty p) {
        properties.put(p.getName(), p);
    }
}
