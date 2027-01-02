package dev.rzmc.bridge;

import org.bukkit.Material;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.inventory.ItemStack;

public final class LegacyRoutes {
    private LegacyRoutes() {
    }

    private static boolean modernExists(String name) {
        try {
            Material m = Material.valueOf(name);
            return !m.name().startsWith("LEGACY_");
        } catch (IllegalArgumentException e) {
            return false;
        }
    }

    public static Material valueOf(String name) {
        if (name.startsWith("LEGACY_") || modernExists(name)) {
            return Material.valueOf(name);
        }
        return Material.valueOf("LEGACY_" + name);
    }

    public static Material getMaterial(String name) {
        if (name == null) {
            return null;
        }
        String n = name.toUpperCase(java.util.Locale.ROOT);
        if (n.startsWith("LEGACY_") || modernExists(n)) {
            try {
                return Material.valueOf(n);
            } catch (IllegalArgumentException e) {
                return null;
            }
        }
        try {
            return Material.valueOf("LEGACY_" + n);
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    public static Material matchMaterial(String name) {
        if (name == null) {
            return null;
        }
        String n = name.trim().replace(' ', '_').replace("minecraft:", "");
        return getMaterial(n);
    }

    public static Material legacyView(Material modern) {
        Material l = Legacy.toLegacy(modern);
        if (l != modern && l.name().startsWith("LEGACY_")) {
            String base = l.name().substring(7);
            if (!modernExists(base)) {
                return l;
            }
        }
        return modern;
    }

    public static Material getType(Block b) {
        return legacyView(b.getType());
    }

    public static Material getType(BlockState b) {
        return legacyView(b.getType());
    }

    public static Material getType(ItemStack s) {
        return legacyView(s.getType());
    }

    private static org.bukkit.configuration.file.YamlConfiguration spigotConfig(org.bukkit.Server.Spigot spigot, String name) {
        try {
            java.lang.reflect.Method m = spigot.getClass().getMethod(name);
            m.setAccessible(true);
            return (org.bukkit.configuration.file.YamlConfiguration) m.invoke(spigot);
        } catch (ReflectiveOperationException e) {
            return new org.bukkit.configuration.file.YamlConfiguration();
        }
    }

    public static org.bukkit.configuration.file.YamlConfiguration spigotgetConfig(org.bukkit.Server.Spigot spigot) {
        return spigotConfig(spigot, "getConfig");
    }

    public static org.bukkit.configuration.file.YamlConfiguration spigotgetBukkitConfig(org.bukkit.Server.Spigot spigot) {
        return spigotConfig(spigot, "getBukkitConfig");
    }

    public static org.bukkit.configuration.file.YamlConfiguration spigotgetSpigotConfig(org.bukkit.Server.Spigot spigot) {
        return spigotConfig(spigot, "getSpigotConfig");
    }

    public static org.bukkit.configuration.file.YamlConfiguration spigotgetPaperConfig(org.bukkit.Server.Spigot spigot) {
        return spigotConfig(spigot, "getPaperConfig");
    }
}
