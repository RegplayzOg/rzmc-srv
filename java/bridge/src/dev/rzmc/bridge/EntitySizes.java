package dev.rzmc.bridge;

import java.util.HashMap;
import java.util.Map;
import org.bukkit.Location;
import org.bukkit.entity.EntityType;
import org.bukkit.util.BoundingBox;

final class EntitySizes {
    private static final String TABLE = "acacia_boat:1.375:0.5625:0.5625;acacia_chest_boat:1.375:0.5625:0.5625;allay:0.35:0.6:0.36;area_effect_cloud:6:0.5:0.425;armadillo:0.7:0.65:0.26;armor_stand:0.5:1.975:1.7775;arrow:0.5:0.5:0.13;axolotl:0.75:0.42:0.2751;bamboo_chest_raft:1.375:0.5625:0.5625;bamboo_raft:1.375:0.5625:0.5625;bat:0.5:0.9:0.45;bee:0.55:0.5:0.3;birch_boat:1.375:0.5625:0.5625;birch_chest_boat:1.375:0.5625:0.5625;blaze:0.6:1.8:1.53;block_display:0:0:0;bogged:0.6:1.99:1.74;breeze:0.6:1.77:1.3452;breeze_wind_charge:0.3125:0.3125:0;camel:1.7:2.375:2.275;camel_husk:1.7:2.375:2.275;cat:0.6:0.7:0.35;cave_spider:0.7:0.5:0.45;cherry_boat:1.375:0.5625:0.5625;cherry_chest_boat:1.375:0.5625:0.5625;chest_minecart:0.98:0.7:0.595;chicken:0.4:0.7:0.644;cod:0.5:0.3:0.195;command_block_minecart:0.98:0.7:0.595;copper_golem:0.49:0.98:0.8125;cow:0.9:1.4:1.3;creaking:0.9:2.7:2.3;creeper:0.6:1.7:1.445;cushion:1:0.25:0.2125;dark_oak_boat:1.375:0.5625:0.5625;dark_oak_chest_boat:1.375:0.5625:0.5625;dolphin:0.9:0.6:0.3;donkey:1.3965:1.5:1.425;dragon_fireball:1:1:0.85;drowned:0.6:1.95:1.74;egg:0.25:0.25:0.2125;elder_guardian:1.9975:1.9975:0.9988;end_crystal:2:2:1.7;ender_dragon:16:8:6.8;ender_pearl:0.25:0.25:0.2125;enderman:0.6:2.9:2.55;endermite:0.4:0.3:0.13;evoker:0.6:1.95:1.6575;evoker_fangs:0.5:0.8:0.68;experience_bottle:0.25:0.25:0.2125;experience_orb:0.5:0.5:0.425;eye_of_ender:0.25:0.25:0.2125;falling_block:0.98:0.98:0.833;fireball:1:1:0.85;firework_rocket:0.25:0.25:0.2125;fishing_bobber:0.25:0.25:0.2125;fox:0.6:0.7:0.4;frog:0.5:0.5:0.425;frostbite:0.6:1.95:1.74;furnace_minecart:0.98:0.7:0.595;ghast:4:4:2.6;giant:3.6:12:10.44;glow_item_frame:0.5:0.5:0;glow_squid:0.8:0.8:0.4;goat:0.9:1.3:1.105;guardian:0.85:0.85:0.425;happy_ghast:4:4:2.6;hoglin:1.3965:1.4:1.19;hopper_minecart:0.98:0.7:0.595;horse:1.3965:1.6:1.52;husk:0.6:1.95:1.74;ice_ball:0.25:0.25:0.2125;illusioner:0.6:1.95:1.6575;interaction:0:0:0;iron_golem:1.4:2.7:2.295;item:0.25:0.25:0.2125;item_display:0:0:0;item_frame:0.5:0.5:0;jungle_boat:1.375:0.5625:0.5625;jungle_chest_boat:1.375:0.5625:0.5625;leash_knot:0.375:0.5:0.0625;lightning_bolt:0:0:0;lingering_potion:0.25:0.25:0.2125;llama:0.9:1.87:1.7765;llama_spit:0.25:0.25:0.2125;magma_cube:0.52:0.52:0.325;mangrove_boat:1.375:0.5625:0.5625;mangrove_chest_boat:1.375:0.5625:0.5625;mannequin:0.6:1.8:1.62;marker:0:0:0;minecart:0.98:0.7:0.595;mooshroom:0.9:1.4:1.3;mule:1.3965:1.6:1.52;nautilus:0.875:0.95:0.2751;oak_boat:1.375:0.5625:0.5625;oak_chest_boat:1.375:0.5625:0.5625;ocelot:0.6:0.7:0.595;ominous_item_spawner:0.25:0.25:0.2125;painting:0.5:0.5:0.425;pale_oak_boat:1.375:0.5625:0.5625;pale_oak_chest_boat:1.375:0.5625:0.5625;panda:1.3:1.25:1.0625;parched:0.6:1.99:1.74;parrot:0.5:0.9:0.54;phantom:0.9:0.5:0.175;pig:0.9:0.9:0.765;piglin:0.6:1.95:1.79;piglin_brute:0.6:1.95:1.79;pillager:0.6:1.95:1.6575;player:0.6:1.8:1.62;polar_bear:1.4:1.4:1.19;poplar_boat:1.375:0.5625:0.5625;poplar_chest_boat:1.375:0.5625:0.5625;pufferfish:0.7:0.7:0.455;rabbit:0.49:0.6:0.59;ravager:1.95:2.2:1.87;salmon:0.7:0.4:0.26;sheep:0.9:1.3:1.235;shulker:1:1:0.5;shulker_bullet:0.3125:0.3125:0.2656;silverfish:0.4:0.3:0.13;skeleton:0.6:1.99:1.74;skeleton_horse:1.3965:1.6:1.52;slime:0.52:0.52:0.325;small_fireball:0.3125:0.3125:0.2656;sniffer:1.9:1.75:1.05;snow_golem:0.7:1.9:1.7;snowball:0.25:0.25:0.2125;spawner_minecart:0.98:0.7:0.595;spectral_arrow:0.5:0.5:0.13;spider:1.4:0.9:0.65;splash_potion:0.25:0.25:0.2125;spruce_boat:1.375:0.5625:0.5625;spruce_chest_boat:1.375:0.5625:0.5625;squid:0.8:0.8:0.4;stray:0.6:1.99:1.74;strider:0.9:1.7:1.445;sulfur_cube:0.49:0.49:0.175;tadpole:0.4:0.3:0.195;text_display:0:0:0;tnt:0.98:0.98:0.15;tnt_minecart:0.98:0.7:0.595;trader_llama:0.9:1.87:1.7765;trident:0.5:0.5:0.13;tropical_fish:0.5:0.4:0.26;turtle:1.2:0.4:0.34;vex:0.4:0.8:0.5188;villager:0.6:1.95:1.62;vindicator:0.6:1.95:1.6575;wandering_trader:0.6:1.95:1.62;warden:0.9:2.9:2.465;wind_charge:0.3125:0.3125:0;witch:0.6:1.95:1.62;wither:0.9:3.5:2.975;wither_skeleton:0.7:2.4:2.1;wither_skull:0.3125:0.3125:0.2656;wolf:0.6:0.85:0.68;zoglin:1.3965:1.4:1.19;zombie:0.6:1.95:1.74;zombie_horse:1.3965:1.6:1.52;zombie_nautilus:0.875:0.95:0.2751;zombie_villager:0.6:1.95:1.74;zombified_piglin:0.6:1.95:1.79";
    private static final Map<String, double[]> SIZES = new HashMap<>();
    private static final double[] FALLBACK = {0.6, 1.8, 1.62};

    static {
        for (String row : TABLE.split(";")) {
            String[] p = row.split(":");
            SIZES.put(p[0], new double[] {Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3])});
        }
    }

    private EntitySizes() {
    }

    @SuppressWarnings("deprecation")
    static double[] of(EntityType type) {
        String name = type == null ? null : type.getName();
        double[] size = name == null ? null : SIZES.get(name);
        return size == null ? FALLBACK : size;
    }

    static BoundingBox box(Location at, double width, double height) {
        if (at == null) {
            return new BoundingBox();
        }
        double half = width / 2.0;
        return new BoundingBox(at.getX() - half, at.getY(), at.getZ() - half, at.getX() + half, at.getY() + height, at.getZ() + half);
    }
}
