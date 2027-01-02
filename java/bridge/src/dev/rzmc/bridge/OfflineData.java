package dev.rzmc.bridge;

import java.util.UUID;
import org.bukkit.Location;
import org.bukkit.World;

final class OfflineData {
    private OfflineData() {
    }

    static String[] read(UUID id) {
        String r = Ops.call("offline.data", id.toString());
        if (r == null) {
            return null;
        }
        String[] parts = r.split("\t", -1);
        return parts.length < 10 ? null : parts;
    }

    static Location location(String[] data) {
        World world = Rzmc.world(data[0]);
        return world == null ? null : new Location(world, Double.parseDouble(data[1]), Double.parseDouble(data[2]), Double.parseDouble(data[3]), Float.parseFloat(data[4]), Float.parseFloat(data[5]));
    }

    static Location respawn(String[] data) {
        if (data[6].isEmpty()) {
            return null;
        }
        World world = Rzmc.world(data[6]);
        return world == null ? null : new Location(world, Integer.parseInt(data[7]), Integer.parseInt(data[8]), Integer.parseInt(data[9]));
    }
}
