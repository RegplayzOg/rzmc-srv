package dev.rzmc.bridge;

import java.util.Locale;
import org.bukkit.Material;

public final class Materials {
    private Materials() {
    }

    public static Material fromKey(String key) {
        String path = key.startsWith("minecraft:") ? key.substring(10) : key.substring(key.indexOf(':') + 1);
        Material m = Material.getMaterial(path.toUpperCase(Locale.ROOT));
        return m == null ? Material.AIR : m;
    }

    public static String toKey(Material m) {
        if (m.name().startsWith("LEGACY_")) {
            m = Legacy.fromLegacy(m);
        }
        return "minecraft:" + m.name().toLowerCase(Locale.ROOT);
    }

    private static final java.util.concurrent.ConcurrentHashMap<Integer, Material> STATES = new java.util.concurrent.ConcurrentHashMap<>();
    private static final java.util.concurrent.ConcurrentHashMap<Integer, Boolean> AIR = new java.util.concurrent.ConcurrentHashMap<>();

    public static Material fromState(int state) {
        Material cached = STATES.get(state);
        if (cached != null) {
            return cached;
        }
        String name = Natives.stateName(state);
        int bracket = name.indexOf('[');
        Material m = fromKey(bracket < 0 ? name : name.substring(0, bracket));
        if (m != null) {
            STATES.put(state, m);
        }
        return m;
    }

    public static boolean isAirState(int state) {
        Boolean cached = AIR.get(state);
        if (cached != null) {
            return cached;
        }
        Material m = fromState(state);
        boolean air = m == null || m.isAir();
        AIR.put(state, air);
        return air;
    }
}
