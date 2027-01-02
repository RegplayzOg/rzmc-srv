package dev.rzmc.bridge;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import org.bukkit.Material;
import org.bukkit.material.MaterialData;

public final class Legacy {
    private static final String[] COLORS = {"WHITE", "ORANGE", "MAGENTA", "LIGHT_BLUE", "YELLOW", "LIME", "PINK", "GRAY", "LIGHT_GRAY", "CYAN", "PURPLE", "BLUE", "BROWN", "GREEN", "RED", "BLACK"};
    private static final String[] DYES = {"INK_SAC", "RED_DYE", "GREEN_DYE", "COCOA_BEANS", "LAPIS_LAZULI", "PURPLE_DYE", "CYAN_DYE", "LIGHT_GRAY_DYE", "GRAY_DYE", "PINK_DYE", "LIME_DYE", "YELLOW_DYE", "LIGHT_BLUE_DYE", "MAGENTA_DYE", "ORANGE_DYE", "BONE_MEAL"};
    private static final String[] WOODS = {"OAK", "SPRUCE", "BIRCH", "JUNGLE", "ACACIA", "DARK_OAK"};
    private static final Map<String, String> RENAMES = new HashMap<>();
    private static final Map<String, String[]> FAMILIES = new HashMap<>();
    private static final Map<String, String> REVERSE = new HashMap<>();

    static {
        String[] pairs = {
            "WOOD_SWORD=WOODEN_SWORD", "WOOD_PICKAXE=WOODEN_PICKAXE", "WOOD_AXE=WOODEN_AXE", "WOOD_SPADE=WOODEN_SHOVEL", "WOOD_HOE=WOODEN_HOE",
            "STONE_SPADE=STONE_SHOVEL", "IRON_SPADE=IRON_SHOVEL", "DIAMOND_SPADE=DIAMOND_SHOVEL", "GOLD_SPADE=GOLDEN_SHOVEL", "GOLD_SWORD=GOLDEN_SWORD",
            "GOLD_PICKAXE=GOLDEN_PICKAXE", "GOLD_AXE=GOLDEN_AXE", "GOLD_HOE=GOLDEN_HOE", "GOLD_HELMET=GOLDEN_HELMET", "GOLD_CHESTPLATE=GOLDEN_CHESTPLATE",
            "GOLD_LEGGINGS=GOLDEN_LEGGINGS", "GOLD_BOOTS=GOLDEN_BOOTS", "GOLD_BARDING=GOLDEN_HORSE_ARMOR", "IRON_BARDING=IRON_HORSE_ARMOR", "DIAMOND_BARDING=DIAMOND_HORSE_ARMOR",
            "SIGN_POST=OAK_SIGN", "WALL_SIGN=OAK_WALL_SIGN", "SIGN=OAK_SIGN", "WORKBENCH=CRAFTING_TABLE", "SULPHUR=GUNPOWDER", "SEEDS=WHEAT_SEEDS", "CROPS=WHEAT",
            "SOIL=FARMLAND", "BURNING_FURNACE=FURNACE", "STATIONARY_WATER=WATER", "STATIONARY_LAVA=LAVA", "GRASS=GRASS_BLOCK", "MYCEL=MYCELIUM",
            "SMOOTH_STAIRS=STONE_BRICK_STAIRS", "BRICK=BRICKS", "CLAY_BRICK=BRICK", "NETHER_BRICK=NETHER_BRICKS", "NETHER_BRICK_ITEM=NETHER_BRICK",
            "SNOW_BALL=SNOWBALL", "PORK=PORKCHOP", "GRILLED_PORK=COOKED_PORKCHOP", "RAW_BEEF=BEEF", "RAW_CHICKEN=CHICKEN", "SPECKLED_MELON=GLISTERING_MELON_SLICE",
            "MELON=MELON_SLICE", "MELON_BLOCK=MELON", "BOOK_AND_QUILL=WRITABLE_BOOK", "EXP_BOTTLE=EXPERIENCE_BOTTLE", "FIREBALL=FIRE_CHARGE",
            "REDSTONE_COMPARATOR=COMPARATOR", "REDSTONE_COMPARATOR_OFF=COMPARATOR", "REDSTONE_COMPARATOR_ON=COMPARATOR", "DIODE=REPEATER", "DIODE_BLOCK_OFF=REPEATER", "DIODE_BLOCK_ON=REPEATER",
            "REDSTONE_TORCH_ON=REDSTONE_TORCH", "REDSTONE_TORCH_OFF=REDSTONE_TORCH", "REDSTONE_LAMP_OFF=REDSTONE_LAMP", "REDSTONE_LAMP_ON=REDSTONE_LAMP",
            "PISTON_BASE=PISTON", "PISTON_STICKY_BASE=STICKY_PISTON", "PISTON_EXTENSION=PISTON_HEAD", "PISTON_MOVING_PIECE=MOVING_PISTON", "LEASH=LEAD", "WATCH=CLOCK",
            "STORAGE_MINECART=CHEST_MINECART", "POWERED_MINECART=FURNACE_MINECART", "EXPLOSIVE_MINECART=TNT_MINECART", "COMMAND=COMMAND_BLOCK",
            "COMMAND_REPEATING=REPEATING_COMMAND_BLOCK", "COMMAND_CHAIN=CHAIN_COMMAND_BLOCK", "ENDER_STONE=END_STONE", "ENDER_PORTAL_FRAME=END_PORTAL_FRAME",
            "ENDER_PORTAL=END_PORTAL", "EYE_OF_ENDER=ENDER_EYE", "THIN_GLASS=GLASS_PANE", "IRON_FENCE=IRON_BARS", "FENCE=OAK_FENCE", "FENCE_GATE=OAK_FENCE_GATE",
            "NETHER_FENCE=NETHER_BRICK_FENCE", "TRAP_DOOR=OAK_TRAPDOOR", "WOOD_BUTTON=OAK_BUTTON", "WOOD_PLATE=OAK_PRESSURE_PLATE", "STONE_PLATE=STONE_PRESSURE_PLATE",
            "GOLD_PLATE=LIGHT_WEIGHTED_PRESSURE_PLATE", "IRON_PLATE=HEAVY_WEIGHTED_PRESSURE_PLATE", "WOOD_STAIRS=OAK_STAIRS", "SPRUCE_WOOD_STAIRS=SPRUCE_STAIRS",
            "BIRCH_WOOD_STAIRS=BIRCH_STAIRS", "JUNGLE_WOOD_STAIRS=JUNGLE_STAIRS", "BEETROOT_BLOCK=BEETROOTS", "CARROT=CARROTS", "CARROT_ITEM=CARROT", "POTATO=POTATOES",
            "POTATO_ITEM=POTATO", "NETHER_STALK=NETHER_WART", "NETHER_WARTS=NETHER_WART", "WATER_LILY=LILY_PAD", "WEB=COBWEB", "YELLOW_FLOWER=DANDELION",
            "RAILS=RAIL", "GLOWING_REDSTONE_ORE=REDSTONE_ORE", "HARD_CLAY=TERRACOTTA", "MUTTON=MUTTON", "RAW_FISH=COD", "COOKED_FISH=COOKED_COD", "MUSHROOM_SOUP=MUSHROOM_STEW",
            "CAKE_BLOCK=CAKE", "BED_BLOCK=RED_BED", "BED=RED_BED", "IRON_DOOR_BLOCK=IRON_DOOR", "WOODEN_DOOR=OAK_DOOR", "WOOD_DOOR=OAK_DOOR", "SPRUCE_DOOR_ITEM=SPRUCE_DOOR",
            "BIRCH_DOOR_ITEM=BIRCH_DOOR", "JUNGLE_DOOR_ITEM=JUNGLE_DOOR", "ACACIA_DOOR_ITEM=ACACIA_DOOR", "DARK_OAK_DOOR_ITEM=DARK_OAK_DOOR", "EMPTY_MAP=MAP", "MAP=FILLED_MAP",
            "GOLD_RECORD=MUSIC_DISC_13", "GREEN_RECORD=MUSIC_DISC_CAT", "RECORD_3=MUSIC_DISC_BLOCKS", "RECORD_4=MUSIC_DISC_CHIRP", "RECORD_5=MUSIC_DISC_FAR",
            "RECORD_6=MUSIC_DISC_MALL", "RECORD_7=MUSIC_DISC_MELLOHI", "RECORD_8=MUSIC_DISC_STAL", "RECORD_9=MUSIC_DISC_STRAD", "RECORD_10=MUSIC_DISC_WARD",
            "RECORD_11=MUSIC_DISC_11", "RECORD_12=MUSIC_DISC_WAIT", "FIREWORK=FIREWORK_ROCKET", "FIREWORK_CHARGE=FIREWORK_STAR", "BREWING_STAND_ITEM=BREWING_STAND",
            "CAULDRON_ITEM=CAULDRON", "FLOWER_POT_ITEM=FLOWER_POT", "SUGAR_CANE_BLOCK=SUGAR_CANE", "WOOD_DOUBLE_STEP=OAK_SLAB", "LONG_GRASS=SHORT_GRASS", "DOUBLE_PLANT=SUNFLOWER",
            "RED_ROSE=POPPY", "CLAY_BALL=CLAY_BALL", "SKULL=SKELETON_SKULL", "SKULL_ITEM=SKELETON_SKULL", "STEP=STONE_SLAB", "DOUBLE_STEP=STONE_SLAB", "WOOD_STEP=OAK_SLAB",
            "PURPUR_DOUBLE_SLAB=PURPUR_SLAB", "ENCHANTMENT_TABLE=ENCHANTING_TABLE", "EXP_BOTTLE=EXPERIENCE_BOTTLE", "CARROT_STICK=CARROT_ON_A_STICK", "SPAWNER=SPAWNER",
            "MOB_SPAWNER=SPAWNER", "EMERALD_ORE=EMERALD_ORE", "ENDER_CHEST=ENDER_CHEST", "COBBLE_WALL=COBBLESTONE_WALL", "QUARTZ_BLOCK=QUARTZ_BLOCK", "STAINED_CLAY=WHITE_TERRACOTTA",
            "WOOL=WHITE_WOOL", "CARPET=WHITE_CARPET", "STAINED_GLASS=WHITE_STAINED_GLASS", "STAINED_GLASS_PANE=WHITE_STAINED_GLASS_PANE", "CONCRETE=WHITE_CONCRETE",
            "CONCRETE_POWDER=WHITE_CONCRETE_POWDER", "BANNER=WHITE_BANNER", "STANDING_BANNER=WHITE_BANNER", "WALL_BANNER=WHITE_WALL_BANNER", "SILVER_SHULKER_BOX=LIGHT_GRAY_SHULKER_BOX",
            "WHITE_GLAZED_TERRACOTTA=WHITE_GLAZED_TERRACOTTA", "SILVER_GLAZED_TERRACOTTA=LIGHT_GRAY_GLAZED_TERRACOTTA", "LOG=OAK_LOG", "LOG_2=ACACIA_LOG", "LEAVES=OAK_LEAVES",
            "LEAVES_2=ACACIA_LEAVES", "SAPLING=OAK_SAPLING", "WOOD=OAK_PLANKS", "STONE=STONE", "INK_SACK=INK_SAC", "COAL=COAL", "GOLDEN_APPLE=GOLDEN_APPLE", "MONSTER_EGG=ZOMBIE_SPAWN_EGG",
            "MONSTER_EGGS=INFESTED_STONE", "SMOOTH_BRICK=STONE_BRICKS", "SANDSTONE=SANDSTONE", "RED_SANDSTONE=RED_SANDSTONE", "PRISMARINE=PRISMARINE", "ANVIL=ANVIL", "SPONGE=SPONGE", "DIRT=DIRT",
            "SAND=SAND", "TORCH=TORCH", "IRON_AXE=IRON_AXE", "POWERED_RAIL=POWERED_RAIL", "BOAT=OAK_BOAT", "SAPLING=OAK_SAPLING", "THIN_GLASS=GLASS_PANE", "LAPIS_ORE=LAPIS_ORE", "NOTE_BLOCK=NOTE_BLOCK",
            "CHORUS_FRUIT_POPPED=POPPED_CHORUS_FRUIT", "TOTEM=TOTEM_OF_UNDYING", "WEB=COBWEB", "ENDER_PEARL=ENDER_PEARL", "SLIME_BLOCK=SLIME_BLOCK", "STANDING_BANNER=WHITE_BANNER",
            "DAYLIGHT_DETECTOR_INVERTED=DAYLIGHT_DETECTOR", "BED_BLOCK=RED_BED", "REDSTONE_WIRE=REDSTONE_WIRE", "FLINT_AND_STEEL=FLINT_AND_STEEL", "QUARTZ=QUARTZ", "EXPLOSIVE=TNT", "CLAY_BRICK=BRICK",
            "SPRUCE_FENCE_GATE=SPRUCE_FENCE_GATE", "COMMAND_MINECART=COMMAND_BLOCK_MINECART", "HOPPER_MINECART=HOPPER_MINECART", "IRON_INGOT=IRON_INGOT", "NAME_TAG=NAME_TAG", "BEETROOT_SEEDS=BEETROOT_SEEDS",
            "LEATHER_HELMET=LEATHER_HELMET", "STONE_BUTTON=STONE_BUTTON", "WATER=WATER", "LAVA=LAVA", "BURNING_FURNACE=FURNACE", "GOLD_BLOCK=GOLD_BLOCK", "GOLD_INGOT=GOLD_INGOT", "GOLD_NUGGET=GOLD_NUGGET",
            "GOLD_ORE=GOLD_ORE", "IRON_BLOCK=IRON_BLOCK", "REDSTONE_BLOCK=REDSTONE_BLOCK", "COOKED_RABBIT=COOKED_RABBIT", "RABBIT=RABBIT", "SKULL_ITEM=SKELETON_SKULL"
        };
        for (String p : pairs) {
            int i = p.indexOf('=');
            RENAMES.put(p.substring(0, i), p.substring(i + 1));
        }
        family("WOOL", colored("", "WOOL"));
        family("CARPET", colored("", "CARPET"));
        family("STAINED_GLASS", colored("", "STAINED_GLASS"));
        family("STAINED_GLASS_PANE", colored("", "STAINED_GLASS_PANE"));
        family("STAINED_CLAY", colored("", "TERRACOTTA"));
        family("CONCRETE", colored("", "CONCRETE"));
        family("CONCRETE_POWDER", colored("", "CONCRETE_POWDER"));
        family("BED", colored("", "BED"));
        family("BED_BLOCK", colored("", "BED"));
        family("BANNER", reversed(colored("", "BANNER")));
        family("STANDING_BANNER", reversed(colored("", "BANNER")));
        family("WALL_BANNER", reversed(colored("", "WALL_BANNER")));
        family("INK_SACK", DYES);
        family("WOOD", woods("PLANKS", 6));
        family("WOOD_DOUBLE_STEP", woods("SLAB", 6));
        family("WOOD_STEP", woods("SLAB", 6));
        family("LOG", new String[] {"OAK_LOG", "SPRUCE_LOG", "BIRCH_LOG", "JUNGLE_LOG"});
        family("LOG_2", new String[] {"ACACIA_LOG", "DARK_OAK_LOG"});
        family("LEAVES", new String[] {"OAK_LEAVES", "SPRUCE_LEAVES", "BIRCH_LEAVES", "JUNGLE_LEAVES"});
        family("LEAVES_2", new String[] {"ACACIA_LEAVES", "DARK_OAK_LEAVES"});
        family("SAPLING", woods("SAPLING", 6));
        family("STONE", new String[] {"STONE", "GRANITE", "POLISHED_GRANITE", "DIORITE", "POLISHED_DIORITE", "ANDESITE", "POLISHED_ANDESITE"});
        family("DIRT", new String[] {"DIRT", "COARSE_DIRT", "PODZOL"});
        family("SAND", new String[] {"SAND", "RED_SAND"});
        family("SPONGE", new String[] {"SPONGE", "WET_SPONGE"});
        family("SANDSTONE", new String[] {"SANDSTONE", "CHISELED_SANDSTONE", "CUT_SANDSTONE"});
        family("RED_SANDSTONE", new String[] {"RED_SANDSTONE", "CHISELED_RED_SANDSTONE", "CUT_RED_SANDSTONE"});
        family("SMOOTH_BRICK", new String[] {"STONE_BRICKS", "MOSSY_STONE_BRICKS", "CRACKED_STONE_BRICKS", "CHISELED_STONE_BRICKS"});
        family("QUARTZ_BLOCK", new String[] {"QUARTZ_BLOCK", "CHISELED_QUARTZ_BLOCK", "QUARTZ_PILLAR"});
        family("PRISMARINE", new String[] {"PRISMARINE", "PRISMARINE_BRICKS", "DARK_PRISMARINE"});
        family("STEP", new String[] {"STONE_SLAB", "SANDSTONE_SLAB", "OAK_SLAB", "COBBLESTONE_SLAB", "BRICK_SLAB", "STONE_BRICK_SLAB", "NETHER_BRICK_SLAB", "QUARTZ_SLAB"});
        family("DOUBLE_STEP", new String[] {"STONE_SLAB", "SANDSTONE_SLAB", "OAK_SLAB", "COBBLESTONE_SLAB", "BRICK_SLAB", "STONE_BRICK_SLAB", "NETHER_BRICK_SLAB", "QUARTZ_SLAB"});
        family("COBBLE_WALL", new String[] {"COBBLESTONE_WALL", "MOSSY_COBBLESTONE_WALL"});
        family("RED_ROSE", new String[] {"POPPY", "BLUE_ORCHID", "ALLIUM", "AZURE_BLUET", "RED_TULIP", "ORANGE_TULIP", "WHITE_TULIP", "PINK_TULIP", "OXEYE_DAISY"});
        family("LONG_GRASS", new String[] {"DEAD_BUSH", "SHORT_GRASS", "FERN"});
        family("DOUBLE_PLANT", new String[] {"SUNFLOWER", "LILAC", "TALL_GRASS", "LARGE_FERN", "ROSE_BUSH", "PEONY"});
        family("COAL", new String[] {"COAL", "CHARCOAL"});
        family("GOLDEN_APPLE", new String[] {"GOLDEN_APPLE", "ENCHANTED_GOLDEN_APPLE"});
        family("RAW_FISH", new String[] {"COD", "SALMON", "TROPICAL_FISH", "PUFFERFISH"});
        family("COOKED_FISH", new String[] {"COOKED_COD", "COOKED_SALMON"});
        family("SKULL_ITEM", new String[] {"SKELETON_SKULL", "WITHER_SKELETON_SKULL", "ZOMBIE_HEAD", "PLAYER_HEAD", "CREEPER_HEAD", "DRAGON_HEAD"});
        family("SKULL", new String[] {"SKELETON_SKULL", "WITHER_SKELETON_SKULL", "ZOMBIE_HEAD", "PLAYER_HEAD", "CREEPER_HEAD", "DRAGON_HEAD"});
        family("MONSTER_EGGS", new String[] {"INFESTED_STONE", "INFESTED_COBBLESTONE", "INFESTED_STONE_BRICKS", "INFESTED_MOSSY_STONE_BRICKS", "INFESTED_CRACKED_STONE_BRICKS", "INFESTED_CHISELED_STONE_BRICKS"});
        family("ANVIL", new String[] {"ANVIL", "ANVIL", "ANVIL", "ANVIL", "CHIPPED_ANVIL", "CHIPPED_ANVIL", "CHIPPED_ANVIL", "CHIPPED_ANVIL", "DAMAGED_ANVIL", "DAMAGED_ANVIL", "DAMAGED_ANVIL", "DAMAGED_ANVIL"});
        for (Map.Entry<String, String[]> e : FAMILIES.entrySet()) {
            String[] v = e.getValue();
            for (int i = v.length - 1; i >= 0; i--) {
                REVERSE.put(v[i], "LEGACY_" + e.getKey() + (i == 0 ? "" : ":" + i));
            }
        }
        for (Map.Entry<String, String> e : RENAMES.entrySet()) {
            if (!e.getKey().equals(e.getValue()) && !REVERSE.containsKey(e.getValue())) {
                REVERSE.put(e.getValue(), "LEGACY_" + e.getKey());
            }
        }
    }

    private Legacy() {
    }

    private static void family(String legacy, String[] values) {
        FAMILIES.put(legacy, values);
    }

    private static String[] colored(String prefix, String suffix) {
        String[] out = new String[16];
        for (int i = 0; i < 16; i++) {
            out[i] = COLORS[i] + "_" + suffix;
        }
        return out;
    }

    private static String[] reversed(String[] a) {
        String[] out = new String[a.length];
        for (int i = 0; i < a.length; i++) {
            out[i] = a[a.length - 1 - i];
        }
        return out;
    }

    private static String[] woods(String suffix, int n) {
        String[] out = new String[n];
        for (int i = 0; i < n; i++) {
            out[i] = WOODS[i] + "_" + suffix;
        }
        return out;
    }

    public static Material fromLegacy(Material m, byte data) {
        if (!m.name().startsWith("LEGACY_")) {
            return m;
        }
        String base = m.name().substring(7);
        String[] fam = FAMILIES.get(base);
        String modern = null;
        if (fam != null) {
            int idx = data & 0xFF;
            if (base.equals("LOG") || base.equals("LOG_2") || base.equals("LEAVES") || base.equals("LEAVES_2")) {
                idx &= 3;
            }
            if (base.equals("STEP") || base.equals("DOUBLE_STEP")) {
                idx &= 7;
            }
            if (base.equals("WOOD_STEP") || base.equals("WOOD_DOUBLE_STEP")) {
                idx &= 7;
            }
            if (base.equals("SAPLING")) {
                idx &= 7;
            }
            if (idx < fam.length) {
                modern = fam[idx];
            } else {
                modern = fam[0];
            }
        } else {
            modern = RENAMES.get(base);
        }
        if (modern == null) {
            modern = base;
        }
        Material out = Material.getMaterial(modern);
        if (out == null || out.name().startsWith("LEGACY_")) {
            out = Material.getMaterial(base);
        }
        return out == null || out.name().startsWith("LEGACY_") ? Material.AIR : out;
    }

    public static Material fromLegacy(Material m) {
        return fromLegacy(m, (byte) 0);
    }

    public static Material fromLegacy(MaterialData d) {
        return fromLegacy(d.getItemType(), d.getData());
    }

    public static Material toLegacy(Material m) {
        if (m.name().startsWith("LEGACY_")) {
            return m;
        }
        String r = REVERSE.get(m.name());
        String name = r == null ? "LEGACY_" + m.name() : r;
        int colon = name.indexOf(':');
        if (colon >= 0) {
            name = name.substring(0, colon);
        }
        Material out = Material.getMaterial(name);
        return out == null ? m : out;
    }

    public static byte dataOf(Material modern) {
        String r = REVERSE.get(modern.name());
        if (r != null && r.indexOf(':') >= 0) {
            return Byte.parseByte(r.substring(r.indexOf(':') + 1));
        }
        return 0;
    }

    public static Material material(String name, int version) {
        String n = name.toUpperCase(Locale.ROOT);
        if (n.startsWith("LEGACY_")) {
            return Material.getMaterial(n);
        }
        Material direct = Material.getMaterial(n);
        if (direct != null && !direct.name().startsWith("LEGACY_")) {
            return direct;
        }
        Material legacy = Material.getMaterial("LEGACY_" + n);
        return legacy == null ? null : fromLegacy(legacy, (byte) 0);
    }

    public static boolean isLegacyApi(String apiVersion) {
        if (apiVersion == null) {
            return true;
        }
        String[] p = apiVersion.split("[.]");
        try {
            int major = Integer.parseInt(p[0]);
            int minor = p.length > 1 ? Integer.parseInt(p[1]) : 0;
            return major == 1 && minor < 13;
        } catch (NumberFormatException e) {
            return false;
        }
    }
}
