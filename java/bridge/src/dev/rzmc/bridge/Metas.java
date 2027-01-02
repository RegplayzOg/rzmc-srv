package dev.rzmc.bridge;

import java.util.Locale;
import java.util.Map;
import org.bukkit.Material;

public final class Metas {
    private Metas() {
    }

    public static String interfaceFor(Material m) {
        String n = m.name();
        if (n.startsWith("LEGACY_")) {
            return null;
        }
        if (n.equals("LEATHER_HELMET") || n.equals("LEATHER_CHESTPLATE") || n.equals("LEATHER_LEGGINGS") || n.equals("LEATHER_BOOTS") || n.equals("LEATHER_HORSE_ARMOR") || n.equals("WOLF_ARMOR")) {
            return "LeatherArmorMeta";
        }
        if (n.endsWith("_HELMET") || n.endsWith("_CHESTPLATE") || n.endsWith("_LEGGINGS") || n.endsWith("_BOOTS")) {
            return "ArmorMeta";
        }
        if (n.endsWith("_BANNER")) {
            return "BannerMeta";
        }
        if (n.equals("WRITTEN_BOOK") || n.equals("WRITABLE_BOOK")) {
            return "BookMeta";
        }
        switch (n) {
            case "ENCHANTED_BOOK":
                return "EnchantmentStorageMeta";
            case "FIREWORK_ROCKET":
                return "FireworkMeta";
            case "FIREWORK_STAR":
                return "FireworkEffectMeta";
            case "POTION":
            case "SPLASH_POTION":
            case "LINGERING_POTION":
            case "TIPPED_ARROW":
                return "PotionMeta";
            case "FILLED_MAP":
                return "MapMeta";
            case "COMPASS":
            case "RECOVERY_COMPASS":
                return "CompassMeta";
            case "CROSSBOW":
                return "CrossbowMeta";
            case "SUSPICIOUS_STEW":
                return "SuspiciousStewMeta";
            case "KNOWLEDGE_BOOK":
                return "KnowledgeBookMeta";
            case "TROPICAL_FISH_BUCKET":
                return "TropicalFishBucketMeta";
            case "AXOLOTL_BUCKET":
                return "AxolotlBucketMeta";
            case "GOAT_HORN":
                return "MusicInstrumentMeta";
            case "OMINOUS_BOTTLE":
                return "OminousBottleMeta";
            case "SHIELD":
                return "ShieldMeta";
            case "ARMOR_STAND":
                return "ArmorStandMeta";
            default:
                break;
        }
        if (n.endsWith("_SKULL") || n.endsWith("_HEAD")) {
            return "SkullMeta";
        }
        if (n.equals("BUNDLE") || n.endsWith("_BUNDLE")) {
            return "BundleMeta";
        }
        if (n.endsWith("_SPAWN_EGG")) {
            return "SpawnEggMeta";
        }
        if (isTileItem(n)) {
            return "BlockStateMeta";
        }
        return null;
    }

    private static boolean isTileItem(String n) {
        return n.endsWith("SHULKER_BOX") || n.endsWith("_SIGN") || n.endsWith("_BED") || n.endsWith("HANGING_SIGN") || n.equals("CHEST") || n.equals("TRAPPED_CHEST") || n.equals("ENDER_CHEST") || n.equals("BARREL") || n.equals("FURNACE") || n.equals("BLAST_FURNACE") || n.equals("SMOKER") || n.equals("HOPPER") || n.equals("DISPENSER") || n.equals("DROPPER") || n.equals("BREWING_STAND") || n.equals("BEACON") || n.equals("SPAWNER") || n.equals("JUKEBOX") || n.equals("LECTERN") || n.equals("COMMAND_BLOCK") || n.equals("CHAIN_COMMAND_BLOCK") || n.equals("REPEATING_COMMAND_BLOCK") || n.equals("ENCHANTING_TABLE") || n.equals("DAYLIGHT_DETECTOR") || n.equals("CAMPFIRE") || n.equals("SOUL_CAMPFIRE") || n.equals("BELL") || n.equals("CONDUIT") || n.equals("COMPARATOR") || n.equals("SCULK_SENSOR") || n.equals("CALIBRATED_SCULK_SENSOR") || n.equals("SCULK_SHRIEKER") || n.equals("SCULK_CATALYST") || n.equals("CHISELED_BOOKSHELF") || n.equals("DECORATED_POT") || n.equals("CRAFTER") || n.equals("TRIAL_SPAWNER") || n.equals("VAULT") || n.equals("SUSPICIOUS_SAND") || n.equals("SUSPICIOUS_GRAVEL") || n.equals("STRUCTURE_BLOCK") || n.equals("JIGSAW") || n.equals("END_GATEWAY") || n.equals("END_PORTAL") || n.equals("CREAKING_HEART");
    }

    public static RzmcItemMeta instantiate(String simple, Map<String, Object> map) {
        if (simple == null) {
            return map == null ? new RzmcItemMeta() : new RzmcItemMeta(map);
        }
        try {
            Class<?> c = Class.forName("dev.rzmc.bridge.meta.Meta" + simple);
            if (map == null) {
                return (RzmcItemMeta) c.getDeclaredConstructor().newInstance();
            }
            return (RzmcItemMeta) c.getDeclaredConstructor(Map.class).newInstance(map);
        } catch (ReflectiveOperationException e) {
            return map == null ? new RzmcItemMeta() : new RzmcItemMeta(map);
        }
    }

    public static RzmcItemMeta forMaterial(Material m) {
        RzmcItemMeta meta = instantiate(interfaceFor(m), null);
        meta.setType(m);
        return meta;
    }

    public static RzmcItemMeta blank(RzmcItemMeta like) {
        try {
            return like.getClass().getDeclaredConstructor().newInstance();
        } catch (ReflectiveOperationException e) {
            return new RzmcItemMeta();
        }
    }

    public static String metaTypeName(RzmcItemMeta m) {
        String n = m.getClass().getSimpleName();
        if (n.equals("RzmcItemMeta")) {
            return "UNSPECIFIC";
        }
        String s = n.substring(4);
        if (s.endsWith("Meta")) {
            s = s.substring(0, s.length() - 4);
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (i > 0 && Character.isUpperCase(c)) {
                sb.append('_');
            }
            sb.append(Character.toUpperCase(c));
        }
        String out = sb.toString();
        return out.equals("ENCHANTMENT_STORAGE") ? "ENCHANTED" : out.toLowerCase(Locale.ROOT).toUpperCase(Locale.ROOT);
    }

    public static RzmcItemMeta fromMap(Map<String, Object> map) {
        String t = String.valueOf(map.getOrDefault("meta-type", "UNSPECIFIC"));
        for (Material m : new Material[] {Material.LEATHER_CHESTPLATE, Material.IRON_CHESTPLATE, Material.BLACK_BANNER, Material.WRITTEN_BOOK, Material.ENCHANTED_BOOK, Material.FIREWORK_ROCKET, Material.FIREWORK_STAR, Material.POTION, Material.PLAYER_HEAD, Material.FILLED_MAP, Material.COMPASS, Material.CROSSBOW, Material.SUSPICIOUS_STEW, Material.KNOWLEDGE_BOOK, Material.BUNDLE, Material.ZOMBIE_SPAWN_EGG, Material.TROPICAL_FISH_BUCKET, Material.AXOLOTL_BUCKET, Material.GOAT_HORN, Material.OMINOUS_BOTTLE, Material.SHIELD, Material.ARMOR_STAND, Material.CHEST}) {
            String i = interfaceFor(m);
            RzmcItemMeta probe = instantiate(i, null);
            if (metaTypeName(probe).equals(t)) {
                return instantiate(i, map);
            }
        }
        return new RzmcItemMeta(map);
    }
}
