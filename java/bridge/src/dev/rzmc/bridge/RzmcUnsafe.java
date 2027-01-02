package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenUnsafeValues;
import io.papermc.paper.registry.RegistryKey;
import org.bukkit.Keyed;
import org.bukkit.NamespacedKey;
import org.bukkit.plugin.PluginDescriptionFile;

public final class RzmcUnsafe extends GenUnsafeValues {
    @Override
    public boolean isSupportedApiVersion(String apiVersion) {
        return true;
    }

    @Override
    public void checkSupported(PluginDescriptionFile description) {
    }

    @Override
    public byte[] processClass(PluginDescriptionFile description, String path, byte[] clazz) {
        return Legacy.isLegacyApi(description.getAPIVersion()) ? Commodore.rewrite(clazz) : clazz;
    }

    @Override
    public org.bukkit.Material toLegacy(org.bukkit.Material m) {
        return Legacy.toLegacy(m);
    }

    @Override
    public org.bukkit.Material fromLegacy(org.bukkit.Material m) {
        return Legacy.fromLegacy(m);
    }

    @Override
    public org.bukkit.Material fromLegacy(org.bukkit.material.MaterialData d) {
        return Legacy.fromLegacy(d);
    }

    @Override
    public org.bukkit.Material fromLegacy(org.bukkit.material.MaterialData d, boolean itemPriority) {
        return Legacy.fromLegacy(d);
    }

    @Override
    public org.bukkit.block.data.BlockData fromLegacy(org.bukkit.Material m, byte data) {
        return BlockDataProxy.create(Legacy.fromLegacy(m, data));
    }

    @Override
    public org.bukkit.Material getMaterial(String name, int version) {
        return Legacy.material(name, version);
    }

    @Override
    public org.bukkit.inventory.ItemStack deserializeStack(java.util.Map<String, Object> args) {
        return Items.deserialize(args);
    }

    @Override
    public org.bukkit.inventory.ItemStack modifyItemStack(org.bukkit.inventory.ItemStack stack, String arguments) {
        return stack;
    }

    @Override
    public String getMainLevelName() {
        return Natives.serverString(6);
    }

    @Override
    public int getDataVersion() {
        return Natives.serverInt(6);
    }

    @Override
    public int getProtocolVersion() {
        return Natives.serverInt(7);
    }

    @Override
    public <B extends Keyed> B get(RegistryKey<B> registry, NamespacedKey key) {
        return Registries.of(registry).get(key);
    }
    private static final java.util.Map<String, Object[][]> POTIONS = new java.util.HashMap<>();

    private static void potion(String name, Object... rows) {
        Object[][] r = new Object[rows.length / 3][];
        for (int i = 0; i < r.length; i++) {
            r[i] = new Object[] {rows[i * 3], rows[i * 3 + 1], rows[i * 3 + 2]};
        }
        POTIONS.put(name, r);
    }

    static {
        for (String n : new String[] {"water", "mundane", "thick", "awkward"}) {
            potion(n);
        }
        potion("night_vision", "night_vision", 3600, 0);
        potion("long_night_vision", "night_vision", 9600, 0);
        potion("invisibility", "invisibility", 3600, 0);
        potion("long_invisibility", "invisibility", 9600, 0);
        potion("leaping", "jump_boost", 3600, 0);
        potion("long_leaping", "jump_boost", 9600, 0);
        potion("strong_leaping", "jump_boost", 1800, 1);
        potion("fire_resistance", "fire_resistance", 3600, 0);
        potion("long_fire_resistance", "fire_resistance", 9600, 0);
        potion("swiftness", "speed", 3600, 0);
        potion("long_swiftness", "speed", 9600, 0);
        potion("strong_swiftness", "speed", 1800, 1);
        potion("slowness", "slowness", 1800, 0);
        potion("long_slowness", "slowness", 4800, 0);
        potion("strong_slowness", "slowness", 400, 3);
        potion("turtle_master", "slowness", 400, 3, "resistance", 400, 2);
        potion("long_turtle_master", "slowness", 800, 3, "resistance", 800, 2);
        potion("strong_turtle_master", "slowness", 400, 5, "resistance", 400, 3);
        potion("water_breathing", "water_breathing", 3600, 0);
        potion("long_water_breathing", "water_breathing", 9600, 0);
        potion("healing", "instant_health", 1, 0);
        potion("strong_healing", "instant_health", 1, 1);
        potion("harming", "instant_damage", 1, 0);
        potion("strong_harming", "instant_damage", 1, 1);
        potion("poison", "poison", 900, 0);
        potion("long_poison", "poison", 1800, 0);
        potion("strong_poison", "poison", 432, 1);
        potion("regeneration", "regeneration", 900, 0);
        potion("long_regeneration", "regeneration", 1800, 0);
        potion("strong_regeneration", "regeneration", 450, 1);
        potion("strength", "strength", 3600, 0);
        potion("long_strength", "strength", 9600, 0);
        potion("strong_strength", "strength", 1800, 1);
        potion("weakness", "weakness", 1800, 0);
        potion("long_weakness", "weakness", 4800, 0);
        potion("luck", "luck", 6000, 0);
        potion("slow_falling", "slow_falling", 1800, 0);
        potion("long_slow_falling", "slow_falling", 4800, 0);
        potion("wind_charged", "wind_charged", 3600, 0);
        potion("weaving", "weaving", 3600, 0);
        potion("oozing", "oozing", 3600, 0);
        potion("infested", "infested", 3600, 0);
    }

    @Override
    @SuppressWarnings("removal")
    public org.bukkit.potion.PotionType.InternalPotionData getInternalPotionData(NamespacedKey key) {
        final String name = key.getKey();
        final Object[][] rows = POTIONS.get(name);
        if (rows == null) {
            throw new IllegalArgumentException("Unknown potion type " + key);
        }
        final java.util.List<org.bukkit.potion.PotionEffect> effects = new java.util.ArrayList<>();
        for (Object[] r : rows) {
            org.bukkit.potion.PotionEffectType t = org.bukkit.Registry.EFFECT.get(NamespacedKey.minecraft((String) r[0]));
            if (t != null) {
                effects.add(new org.bukkit.potion.PotionEffect(t, (Integer) r[1], (Integer) r[2], false, true, true));
            }
        }
        final boolean upgradeable = POTIONS.containsKey("strong_" + name);
        final boolean extendable = POTIONS.containsKey("long_" + name);
        final boolean instant = !effects.isEmpty() && effects.get(0).getType().isInstant();
        return new org.bukkit.potion.PotionType.InternalPotionData() {
            public org.bukkit.potion.PotionEffectType getEffectType() {
                return effects.isEmpty() ? null : effects.get(0).getType();
            }

            public java.util.List<org.bukkit.potion.PotionEffect> getPotionEffects() {
                return new java.util.ArrayList<>(effects);
            }

            public boolean isInstant() {
                return instant;
            }

            public boolean isUpgradeable() {
                return upgradeable;
            }

            public boolean isExtendable() {
                return extendable;
            }

            public int getMaxLevel() {
                return upgradeable ? 2 : 1;
            }
        };
    }
}
