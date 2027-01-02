package dev.rzmc.bridge;

import org.bukkit.NamespacedKey;

public final class RegDefaults {
    private RegDefaults() {
    }

    public static Object value(String type, NamespacedKey key, String method) {
        String n = key.getKey();
        if (type.equals("ItemType")) {
            switch (method) {
                case "getMaxStackSize":
                    return maxStack(n);
                case "getMaxDurability":
                    return maxDurability(n);
                case "isBlock":
                    return Natives.defaultState("minecraft:" + n) > 0 || n.equals("air");
                case "isItem":
                    return true;
                case "isFuel":
                case "isEdible":
                case "isRecord":
                    return false;
                case "hasBlockType":
                    return Natives.defaultState("minecraft:" + n) > 0 || n.equals("air");
                default:
                    return null;
            }
        }
        if (type.equals("GameRule")) {
            boolean integer = n.contains("radius") || n.contains("limit") || n.contains("max_") || n.contains("percent") || n.contains("size") || n.equals("random_tick_speed") || n.contains("_ticks") || n.contains("modification") || n.contains("distance");
            switch (method) {
                case "getName":
                    return n;
                case "translationKey":
                    return "gamerule." + n;
                case "getType":
                    return integer ? Integer.class : Boolean.class;
                case "getDefaultValue":
                    return integer ? (Object) Integer.valueOf(n.equals("random_tick_speed") ? 3 : 0) : (Object) Boolean.valueOf(!(n.equals("reduced_debug_info") || n.equals("keep_inventory") || n.equals("disable_raids")));
                default:
                    return null;
            }
        }
        if (type.equals("BlockType")) {
            switch (method) {
                case "isAir":
                    return n.equals("air") || n.equals("cave_air") || n.equals("void_air");
                case "isSolid":
                    return solid(n);
                case "isOccluding":
                    return solid(n) && !n.contains("glass") && !n.endsWith("_leaves") && !n.contains("ice") && !n.equals("slime_block") && !n.equals("honey_block");
                case "isTransparent":
                    return !solid(n);
                case "isFlammable":
                case "isBurnable":
                    return n.endsWith("_planks") || n.endsWith("_log") || n.endsWith("_wood") || n.endsWith("_leaves") || n.endsWith("_wool") || n.endsWith("_carpet") || n.equals("tnt") || n.equals("bookshelf") || n.equals("hay_block");
                case "isInteractable":
                    return n.endsWith("_door") || n.endsWith("_button") || n.endsWith("_trapdoor") || n.endsWith("_fence_gate") || n.equals("chest") || n.equals("lever") || n.equals("crafting_table") || n.equals("furnace") || n.equals("barrel") || n.endsWith("_bed") || n.endsWith("shulker_box") || n.equals("anvil") || n.equals("enchanting_table");
                case "hasGravity":
                    return n.equals("sand") || n.equals("red_sand") || n.equals("gravel") || n.endsWith("_concrete_powder") || n.equals("anvil") || n.equals("dragon_egg");
                case "isEmpty":
                    return false;
                default:
                    return null;
            }
        }
        return null;
    }

    static boolean solid(String n) {
        if (n.equals("air") || n.equals("cave_air") || n.equals("void_air") || n.equals("water") || n.equals("lava") || n.equals("bubble_column") || n.equals("light") || n.equals("structure_void") || n.equals("fire") || n.equals("soul_fire") || n.equals("nether_portal") || n.equals("end_portal") || n.equals("end_gateway")) {
            return false;
        }
        return !(n.endsWith("_sapling") || n.endsWith("_button") || n.endsWith("_pressure_plate") || n.endsWith("_sign") || n.endsWith("_banner") || n.endsWith("_torch") || n.equals("torch") || n.equals("short_grass") || n.equals("tall_grass") || n.equals("fern") || n.equals("large_fern") || n.equals("dead_bush") || n.equals("vine") || n.equals("lever") || n.equals("rail") || n.endsWith("_rail") || n.equals("redstone_wire") || n.equals("tripwire") || n.equals("snow") || n.equals("seagrass") || n.equals("tall_seagrass") || n.equals("kelp") || n.equals("kelp_plant") || n.equals("sugar_cane") || n.equals("wheat") || n.equals("carrots") || n.equals("potatoes") || n.equals("beetroots") || n.equals("poppy") || n.equals("dandelion") || n.endsWith("_tulip") || n.endsWith("_mushroom") || n.equals("sweet_berry_bush") || n.endsWith("_wall_sign") || n.equals("ladder"));
    }

    public static Object coerce(Object v, Class<?> rt) {
        if (v instanceof Number n) {
            if (rt == short.class || rt == Short.class) {
                return n.shortValue();
            }
            if (rt == long.class || rt == Long.class) {
                return n.longValue();
            }
            if (rt == double.class || rt == Double.class) {
                return n.doubleValue();
            }
            if (rt == float.class || rt == Float.class) {
                return n.floatValue();
            }
            if (rt == byte.class || rt == Byte.class) {
                return n.byteValue();
            }
        }
        return v;
    }

    static int maxStack(String n) {
        if (n.endsWith("_sword") || n.endsWith("_pickaxe") || n.endsWith("_axe") || n.endsWith("_shovel") || n.endsWith("_hoe") || n.endsWith("_helmet") || n.endsWith("_chestplate") || n.endsWith("_leggings") || n.endsWith("_boots") || n.endsWith("_boat") || n.endsWith("_raft") || n.endsWith("_minecart") || n.endsWith("_bed") || n.endsWith("shulker_box") || n.startsWith("music_disc") || n.endsWith("_horse_armor") || n.endsWith("_potion") || n.endsWith("_bucket") && !n.equals("bucket") || n.endsWith("_stew") || n.endsWith("_soup")) {
            return 1;
        }
        switch (n) {
            case "bow", "crossbow", "trident", "mace", "shield", "elytra", "fishing_rod", "carrot_on_a_stick", "warped_fungus_on_a_stick", "flint_and_steel", "shears", "saddle", "totem_of_undying", "potion", "writable_book", "written_book", "enchanted_book", "cake", "milk_bucket", "water_bucket", "lava_bucket", "mushroom_stew", "rabbit_stew", "beetroot_soup", "suspicious_stew", "minecart", "knowledge_book", "compass", "recovery_compass", "clock", "spyglass", "brush", "turtle_helmet", "wolf_armor", "goat_horn", "leather_horse_armor", "ominous_bottle":
                return 1;
            case "ender_pearl", "snowball", "egg", "bucket", "honey_bottle", "armor_stand", "oak_sign", "spruce_sign", "birch_sign", "jungle_sign", "acacia_sign", "dark_oak_sign", "mangrove_sign", "cherry_sign", "bamboo_sign", "crimson_sign", "warped_sign", "pale_oak_sign", "white_banner", "painting", "item_frame", "glow_item_frame", "wind_charge", "ender_eye_dummy":
                return 16;
            default:
                return n.endsWith("_banner") || n.endsWith("_sign") ? 16 : 64;
        }
    }

    static int maxDurability(String n) {
        String[] tiers = {"wooden", "stone", "iron", "golden", "diamond", "netherite"};
        int[] dur = {59, 131, 250, 32, 1561, 2031};
        for (int i = 0; i < tiers.length; i++) {
            if (n.startsWith(tiers[i] + "_")) {
                String t = n.substring(tiers[i].length() + 1);
                switch (t) {
                    case "sword", "pickaxe", "axe", "shovel", "hoe":
                        return dur[i];
                    default:
                        break;
                }
            }
        }
        switch (n) {
            case "bow":
                return 384;
            case "crossbow":
                return 465;
            case "fishing_rod":
                return 64;
            case "shears":
                return 238;
            case "flint_and_steel":
                return 64;
            case "shield":
                return 336;
            case "elytra":
                return 432;
            case "trident":
                return 250;
            default:
                return 0;
        }
    }
}
