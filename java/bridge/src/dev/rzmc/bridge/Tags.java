package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;
import org.bukkit.Keyed;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Tag;
import org.bukkit.entity.EntityType;

public final class Tags {
    private static final Map<String, Tag<?>> CACHE = new ConcurrentHashMap<>();
    private static final Map<String, Predicate<String>> MATERIAL_RULES = new LinkedHashMap<>();

    static {
        suffix("logs", "_LOG", "_WOOD", "_STEM", "_HYPHAE");
        suffix("logs_that_burn", "OAK_LOG", "SPRUCE_LOG", "BIRCH_LOG", "JUNGLE_LOG", "ACACIA_LOG", "DARK_OAK_LOG", "MANGROVE_LOG", "CHERRY_LOG", "PALE_OAK_LOG", "OAK_WOOD", "SPRUCE_WOOD", "BIRCH_WOOD", "JUNGLE_WOOD", "ACACIA_WOOD", "DARK_OAK_WOOD", "MANGROVE_WOOD", "CHERRY_WOOD", "PALE_OAK_WOOD");
        suffix("oak_logs", "OAK_LOG", "OAK_WOOD");
        suffix("spruce_logs", "SPRUCE_LOG", "SPRUCE_WOOD");
        suffix("birch_logs", "BIRCH_LOG", "BIRCH_WOOD");
        suffix("jungle_logs", "JUNGLE_LOG", "JUNGLE_WOOD");
        suffix("acacia_logs", "ACACIA_LOG", "ACACIA_WOOD");
        suffix("dark_oak_logs", "DARK_OAK_LOG", "DARK_OAK_WOOD");
        suffix("crimson_stems", "CRIMSON_STEM", "CRIMSON_HYPHAE");
        suffix("warped_stems", "WARPED_STEM", "WARPED_HYPHAE");
        suffix("planks", "_PLANKS");
        suffix("saplings", "_SAPLING");
        suffix("leaves", "_LEAVES");
        suffix("wool", "_WOOL");
        suffix("wool_carpets", "_CARPET");
        suffix("carpets", "_CARPET");
        suffix("beds", "_BED");
        suffix("banners", "_BANNER");
        suffix("signs", "_SIGN");
        suffix("standing_signs", "_SIGN");
        suffix("wall_signs", "_WALL_SIGN");
        suffix("all_signs", "_SIGN");
        suffix("all_hanging_signs", "_HANGING_SIGN");
        suffix("ceiling_hanging_signs", "_HANGING_SIGN");
        suffix("doors", "_DOOR");
        suffix("wooden_doors", "OAK_DOOR", "SPRUCE_DOOR", "BIRCH_DOOR", "JUNGLE_DOOR", "ACACIA_DOOR", "DARK_OAK_DOOR", "MANGROVE_DOOR", "CHERRY_DOOR", "BAMBOO_DOOR", "CRIMSON_DOOR", "WARPED_DOOR", "PALE_OAK_DOOR");
        suffix("trapdoors", "_TRAPDOOR");
        suffix("wooden_trapdoors", "OAK_TRAPDOOR", "SPRUCE_TRAPDOOR", "BIRCH_TRAPDOOR", "JUNGLE_TRAPDOOR", "ACACIA_TRAPDOOR", "DARK_OAK_TRAPDOOR", "MANGROVE_TRAPDOOR", "CHERRY_TRAPDOOR", "BAMBOO_TRAPDOOR", "CRIMSON_TRAPDOOR", "WARPED_TRAPDOOR", "PALE_OAK_TRAPDOOR");
        suffix("buttons", "_BUTTON");
        suffix("wooden_buttons", "OAK_BUTTON", "SPRUCE_BUTTON", "BIRCH_BUTTON", "JUNGLE_BUTTON", "ACACIA_BUTTON", "DARK_OAK_BUTTON", "MANGROVE_BUTTON", "CHERRY_BUTTON", "BAMBOO_BUTTON", "CRIMSON_BUTTON", "WARPED_BUTTON", "PALE_OAK_BUTTON");
        suffix("stone_buttons", "STONE_BUTTON", "POLISHED_BLACKSTONE_BUTTON");
        suffix("pressure_plates", "_PRESSURE_PLATE");
        suffix("fences", "_FENCE");
        suffix("wooden_fences", "OAK_FENCE", "SPRUCE_FENCE", "BIRCH_FENCE", "JUNGLE_FENCE", "ACACIA_FENCE", "DARK_OAK_FENCE", "MANGROVE_FENCE", "CHERRY_FENCE", "BAMBOO_FENCE", "CRIMSON_FENCE", "WARPED_FENCE", "PALE_OAK_FENCE");
        suffix("fence_gates", "_FENCE_GATE");
        suffix("stairs", "_STAIRS");
        suffix("wooden_stairs", "OAK_STAIRS", "SPRUCE_STAIRS", "BIRCH_STAIRS", "JUNGLE_STAIRS", "ACACIA_STAIRS", "DARK_OAK_STAIRS", "MANGROVE_STAIRS", "CHERRY_STAIRS", "BAMBOO_STAIRS", "CRIMSON_STAIRS", "WARPED_STAIRS", "PALE_OAK_STAIRS");
        suffix("slabs", "_SLAB");
        suffix("wooden_slabs", "OAK_SLAB", "SPRUCE_SLAB", "BIRCH_SLAB", "JUNGLE_SLAB", "ACACIA_SLAB", "DARK_OAK_SLAB", "MANGROVE_SLAB", "CHERRY_SLAB", "BAMBOO_SLAB", "CRIMSON_SLAB", "WARPED_SLAB", "PALE_OAK_SLAB");
        suffix("walls", "_WALL");
        suffix("shulker_boxes", "SHULKER_BOX");
        suffix("candles", "_CANDLE", "CANDLE");
        suffix("candle_cakes", "_CANDLE_CAKE");
        suffix("flowers", "DANDELION", "POPPY", "BLUE_ORCHID", "ALLIUM", "AZURE_BLUET", "RED_TULIP", "ORANGE_TULIP", "WHITE_TULIP", "PINK_TULIP", "OXEYE_DAISY", "CORNFLOWER", "LILY_OF_THE_VALLEY", "WITHER_ROSE", "SUNFLOWER", "LILAC", "ROSE_BUSH", "PEONY", "TORCHFLOWER", "PINK_PETALS", "CHERRY_LEAVES", "FLOWERING_AZALEA", "MANGROVE_PROPAGULE", "SPORE_BLOSSOM");
        suffix("small_flowers", "DANDELION", "POPPY", "BLUE_ORCHID", "ALLIUM", "AZURE_BLUET", "RED_TULIP", "ORANGE_TULIP", "WHITE_TULIP", "PINK_TULIP", "OXEYE_DAISY", "CORNFLOWER", "LILY_OF_THE_VALLEY", "WITHER_ROSE", "TORCHFLOWER");
        suffix("tall_flowers", "SUNFLOWER", "LILAC", "ROSE_BUSH", "PEONY");
        suffix("beacon_base_blocks", "NETHERITE_BLOCK", "EMERALD_BLOCK", "DIAMOND_BLOCK", "GOLD_BLOCK", "IRON_BLOCK");
        suffix("base_stone_overworld", "STONE", "GRANITE", "DIORITE", "ANDESITE", "TUFF", "DEEPSLATE");
        suffix("dirt", "DIRT", "GRASS_BLOCK", "PODZOL", "COARSE_DIRT", "MYCELIUM", "ROOTED_DIRT", "MOSS_BLOCK", "MUD", "MUDDY_MANGROVE_ROOTS");
        suffix("sand", "SAND", "RED_SAND", "SUSPICIOUS_SAND");
        suffix("terracotta", "TERRACOTTA", "_TERRACOTTA");
        suffix("concrete_powder", "_CONCRETE_POWDER");
        suffix("ice", "ICE", "PACKED_ICE", "BLUE_ICE", "FROSTED_ICE");
        suffix("rails", "RAIL", "POWERED_RAIL", "DETECTOR_RAIL", "ACTIVATOR_RAIL");
        suffix("anvil", "ANVIL", "CHIPPED_ANVIL", "DAMAGED_ANVIL");
        suffix("coral_blocks", "_CORAL_BLOCK");
        suffix("corals", "_CORAL", "_CORAL_FAN");
        suffix("beehives", "BEE_NEST", "BEEHIVE");
        suffix("crops", "BEETROOTS", "CARROTS", "POTATOES", "WHEAT", "MELON_STEM", "PUMPKIN_STEM", "TORCHFLOWER_CROP", "PITCHER_CROP");
        suffix("campfires", "CAMPFIRE", "SOUL_CAMPFIRE");
        suffix("cauldrons", "CAULDRON", "WATER_CAULDRON", "LAVA_CAULDRON", "POWDER_SNOW_CAULDRON");
        suffix("fire", "FIRE", "SOUL_FIRE");
        suffix("portals", "NETHER_PORTAL", "END_PORTAL", "END_GATEWAY");
        suffix("pickaxe_mineable", "_ORE", "STONE", "COBBLESTONE", "_BRICKS", "DEEPSLATE", "OBSIDIAN", "_BLOCK", "FURNACE", "ANVIL", "NETHERRACK");
        suffix("axe_mineable", "_LOG", "_WOOD", "_PLANKS", "CHEST", "BOOKSHELF", "BARREL", "_SIGN", "CRAFTING_TABLE");
        suffix("shovel_mineable", "DIRT", "SAND", "GRAVEL", "CLAY", "SNOW", "GRASS_BLOCK", "PODZOL", "MYCELIUM", "SOUL_SAND", "SOUL_SOIL", "FARMLAND", "COARSE_DIRT");
        suffix("hoe_mineable", "_LEAVES", "HAY_BLOCK", "SPONGE", "WET_SPONGE", "SCULK", "MOSS_BLOCK", "NETHER_WART_BLOCK", "WARPED_WART_BLOCK", "TARGET");
        suffix("replaceable", "AIR", "CAVE_AIR", "VOID_AIR", "WATER", "LAVA", "SHORT_GRASS", "TALL_GRASS", "FERN", "LARGE_FERN", "DEAD_BUSH", "VINE", "SNOW", "SEAGRASS", "TALL_SEAGRASS", "FIRE", "SOUL_FIRE", "LIGHT", "STRUCTURE_VOID");
        suffix("air", "AIR", "CAVE_AIR", "VOID_AIR");
        suffix("snow", "SNOW", "SNOW_BLOCK", "POWDER_SNOW");
        suffix("climbable", "LADDER", "VINE", "SCAFFOLDING", "WEEPING_VINES", "TWISTING_VINES", "CAVE_VINES");
        suffix("flower_pots", "FLOWER_POT", "_POTTED_");
        suffix("trimmable_armor", "_HELMET", "_CHESTPLATE", "_LEGGINGS", "_BOOTS");
        suffix("swords", "_SWORD");
        suffix("axes", "_AXE");
        suffix("pickaxes", "_PICKAXE");
        suffix("shovels", "_SHOVEL");
        suffix("hoes", "_HOE");
        suffix("arrows", "ARROW", "TIPPED_ARROW", "SPECTRAL_ARROW");
        suffix("boats", "_BOAT", "_RAFT");
        suffix("chest_boats", "_CHEST_BOAT", "_CHEST_RAFT");
        suffix("fishes", "COD", "COOKED_COD", "SALMON", "COOKED_SALMON", "PUFFERFISH", "TROPICAL_FISH");
        suffix("music_discs", "MUSIC_DISC_");
        suffix("coals", "COAL", "CHARCOAL");
        suffix("wooden_tool_materials", "_PLANKS");
        suffix("skulls", "_SKULL", "_HEAD");
        suffix("enchantable_sword", "_SWORD");
        suffix("enchantable_armor", "_HELMET", "_CHESTPLATE", "_LEGGINGS", "_BOOTS");
    }

    private Tags() {
    }

    private static void suffix(String name, String... patterns) {
        MATERIAL_RULES.put(name, n -> {
            for (String p : patterns) {
                if (p.endsWith("_") && p.startsWith("_") || p.startsWith("_") && p.endsWith("_")) {
                    if (n.contains(p)) {
                        return true;
                    }
                } else if (p.startsWith("_")) {
                    if (n.endsWith(p)) {
                        return true;
                    }
                } else if (p.endsWith("_")) {
                    if (n.startsWith(p)) {
                        return true;
                    }
                } else if (n.equals(p)) {
                    return true;
                }
            }
            return false;
        });
    }

    @SuppressWarnings("unchecked")
    public static <T extends Keyed> Tag<T> get(String registry, NamespacedKey key, Class<T> type) {
        return (Tag<T>) CACHE.computeIfAbsent(registry + "|" + key, k -> new Impl<>(registry, key, type));
    }

    @SuppressWarnings("unchecked")
    public static <T extends Keyed> Iterable<Tag<T>> all(String registry, Class<T> type) {
        List<Tag<T>> out = new ArrayList<>();
        Set<String> names = new LinkedHashSet<>();
        String r = Ops.call("tag.list", registry);
        if (r != null && !r.isEmpty()) {
            for (String s : r.split(",")) {
                names.add(s);
            }
        } else if (type == Material.class) {
            for (String n : MATERIAL_RULES.keySet()) {
                names.add("minecraft:" + n);
            }
        }
        for (String n : names) {
            out.add(get(registry, NamespacedKey.fromString(n), type));
        }
        return out;
    }

    public static final class Impl<T extends Keyed> implements Tag<T> {
        private final String registry;
        private final NamespacedKey key;
        private final Class<T> type;
        private volatile Set<T> values;

        Impl(String registry, NamespacedKey key, Class<T> type) {
            this.registry = registry;
            this.key = key;
            this.type = type;
        }

        @Override
        public NamespacedKey getKey() {
            return key;
        }

        @SuppressWarnings("unchecked")
        private Set<T> load() {
            Set<T> out = new LinkedHashSet<>();
            String r = Ops.call("tag.values", registry, key.asString());
            if (r != null && !r.isEmpty()) {
                for (String s : r.split(",")) {
                    if (s.isBlank()) {
                        continue;
                    }
                    NamespacedKey k = NamespacedKey.fromString(s.trim());
                    Object v = null;
                    if (type == Material.class) {
                        v = Materials.fromKey(s.trim());
                        if (v == Material.AIR && !s.contains("air")) {
                            v = null;
                        }
                    } else if (type == EntityType.class) {
                        try {
                            v = EntityType.valueOf(k.getKey().toUpperCase(Locale.ROOT));
                        } catch (IllegalArgumentException ignored) {
                        }
                    } else {
                        v = Registries.byKey(type, k);
                    }
                    if (v != null) {
                        out.add((T) v);
                    }
                }
                return out;
            }
            if (type == Material.class && key.getNamespace().equals("minecraft")) {
                Predicate<String> p = MATERIAL_RULES.get(key.getKey());
                if (p != null) {
                    for (Material m : Material.values()) {
                        if (!m.name().startsWith("LEGACY_") && p.test(m.name())) {
                            out.add((T) m);
                        }
                    }
                }
            }
            return out;
        }

        @Override
        public boolean isTagged(T item) {
            return getValues().contains(item);
        }

        @Override
        public Set<T> getValues() {
            Set<T> v = values;
            if (v == null) {
                v = java.util.Collections.unmodifiableSet(load());
                values = v;
            }
            return v;
        }

        @Override
        public String toString() {
            return "Tag{" + key + "}";
        }
    }
}
