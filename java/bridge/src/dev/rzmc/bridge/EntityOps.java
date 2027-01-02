package dev.rzmc.bridge;

import java.util.Locale;
import java.util.UUID;
import org.bukkit.Location;
import org.bukkit.World;
import org.bukkit.entity.EntityType;

public final class EntityOps {
    private EntityOps() {
    }

    public static String info(UUID id, double[] out) {
        return Natives.entityInfo(id.getMostSignificantBits(), id.getLeastSignificantBits(), out);
    }

    public static Location location(UUID id) {
        double[] out = new double[6];
        String info = info(id, out);
        if (info == null) {
            return null;
        }
        int bar = info.indexOf('|');
        return new Location(Rzmc.world(info.substring(0, bar)), out[0], out[1], out[2], (float) out[3], (float) out[4]);
    }

    public static World world(UUID id) {
        double[] out = new double[6];
        String info = info(id, out);
        return info == null ? null : Rzmc.world(info.substring(0, info.indexOf('|')));
    }

    public static EntityType type(UUID id) {
        double[] out = new double[6];
        String info = info(id, out);
        if (info == null) {
            return EntityType.UNKNOWN;
        }
        String key = info.substring(info.indexOf('|') + 1);
        String path = key.substring(key.indexOf(':') + 1).toUpperCase(Locale.ROOT);
        try {
            return EntityType.valueOf(path);
        } catch (IllegalArgumentException e) {
            return EntityType.UNKNOWN;
        }
    }

    public static boolean valid(UUID id) {
        return info(id, new double[6]) != null;
    }

    public static int numericId(UUID id) {
        double[] out = new double[6];
        return info(id, out) == null ? -1 : (int) out[5];
    }
}
