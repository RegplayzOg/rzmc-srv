package dev.rzmc.bridge;

import java.lang.reflect.Method;
import java.util.Map;
import org.bukkit.DyeColor;
import org.bukkit.entity.Entity;

final class TypedProps {
    private static final Object NONE = new Object();

    private TypedProps() {
    }

    private static final String[][] BYTE_DYE = {
        {"Sheep#getColor", "Sheep#setColor", "Color"},
        {"Wolf#getCollarColor", "Wolf#setCollarColor", "CollarColor"},
        {"Cat#getCollarColor", "Cat#setCollarColor", "CollarColor"},
        {"Shulker#getColor", "Shulker#setColor", "Color"},
    };

    private static final String[][] BOOL = {
        {"Sheep#isSheared", "Sheep#setSheared", "Sheared"},
        {"Bee#hasNectar", "Bee#setHasNectar", "HasNectar"},
        {"Bee#hasStung", "Bee#setHasStung", "HasStung"},
        {"Creeper#isPowered", "Creeper#setPowered", "powered"},
    };

    private static final String[][] INT = {
        {"Phantom#getSize", "Phantom#setSize", "size"},
        {"PufferFish#getPuffState", "PufferFish#setPuffState", "PuffState"},
        {"Creeper#getMaxFuseTicks", "Creeper#setMaxFuseTicks", "Fuse"},
        {"Creeper#getExplosionRadius", "Creeper#setExplosionRadius", "ExplosionRadius"},
        {"Llama#getStrength", "Llama#setStrength", "Strength"},
    };

    private static String key(Entity e, Method m) {
        Class<?> c = e.getType().getEntityClass();
        return (c == null ? m.getDeclaringClass().getSimpleName() : c.getSimpleName()) + "#" + m.getName();
    }

    private static Map<String, Object> nbt(Entity e) {
        return Snbt.compound(e.getAsString());
    }

    private static void merge(Entity e, String tag) {
        Natives.dispatchVanilla(true, 0, 0, "data merge entity " + e.getUniqueId() + " {" + tag + "}");
    }

    static Object handle(Entity e, Method m, Object[] args) {
        String k = key(e, m);
        for (String[] r : BYTE_DYE) {
            if (k.equals(r[0])) {
                Object v = nbt(e).get(r[2]);
                int i = v instanceof Number n ? n.intValue() : 0;
                DyeColor[] all = DyeColor.values();
                return all[Math.max(0, Math.min(all.length - 1, i))];
            }
            if (k.equals(r[1])) {
                merge(e, r[2] + ":" + ((DyeColor) args[0]).ordinal() + "b");
                return null;
            }
        }
        for (String[] r : BOOL) {
            if (k.equals(r[0])) {
                Object v = nbt(e).get(r[2]);
                return v instanceof Number n && n.intValue() != 0 || Boolean.TRUE.equals(v);
            }
            if (k.equals(r[1])) {
                merge(e, r[2] + ":" + ((Boolean) args[0] ? "1b" : "0b"));
                return null;
            }
        }
        for (String[] r : INT) {
            if (k.equals(r[0])) {
                Object v = nbt(e).get(r[2]);
                int i = v instanceof Number n ? n.intValue() : 0;
                return i;
            }
            if (k.equals(r[1])) {
                String suffix = r[2].equals("Fuse") ? "s" : r[2].equals("ExplosionRadius") || r[2].equals("PuffState") ? "b" : "";
                merge(e, r[2] + ":" + ((Number) args[0]).intValue() + suffix);
                return null;
            }
        }
        if (k.equals("Slime#getSize")) {
            Object v = nbt(e).get("Size");
            return (v instanceof Number n ? n.intValue() : 0) + 1;
        }
        if (k.equals("Slime#setSize")) {
            merge(e, "Size:" + (((Number) args[0]).intValue() - 1));
            return null;
        }
        return NONE;
    }

    static boolean isNone(Object o) {
        return o == NONE;
    }
}
