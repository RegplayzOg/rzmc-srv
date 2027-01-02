package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.UUID;
import java.util.function.Predicate;
import org.bukkit.FluidCollisionMode;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.entity.Entity;
import org.bukkit.util.BoundingBox;
import org.bukkit.util.RayTraceResult;
import org.bukkit.util.Vector;

public final class Wire35 {
    private Wire35() {
    }

    public static String encodeBox(BoundingBox b) {
        return "b" + b.getMinX() + "|" + b.getMinY() + "|" + b.getMinZ() + "|" + b.getMaxX() + "|" + b.getMaxY() + "|" + b.getMaxZ();
    }

    public static Object decode(char t, String body, Class<?> rt) {
        switch (t) {
            case 'b': {
                String[] p = body.split("\\|");
                return new BoundingBox(Double.parseDouble(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]), Double.parseDouble(p[4]), Double.parseDouble(p[5]));
            }
            case 'v':
                return shape(body);
            case 'r':
                return ray(body);
            case 'q': {
                String[] p = body.split(";", -1);
                Block block = (Block) Wire.decode(p[1], Block.class, null);
                return new com.destroystokyo.paper.block.TargetBlockInfo(block, BlockFace.valueOf(p[0]));
            }
            case 'Q': {
                String[] p = body.split(";", -1);
                Entity e = Rzmc.anyEntity(UUID.fromString(p[0]));
                return new com.destroystokyo.paper.entity.TargetEntityInfo(e, new Vector(Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3])));
            }
            default:
                return null;
        }
    }

    public static org.bukkit.util.VoxelShape shape(String body) {
        final List<BoundingBox> boxes = new ArrayList<>();
        if (!body.isEmpty()) {
            for (String part : body.split(";")) {
                String[] p = part.split(",");
                boxes.add(new BoundingBox(Double.parseDouble(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]), Double.parseDouble(p[4]), Double.parseDouble(p[5])));
            }
        }
        return (org.bukkit.util.VoxelShape) java.lang.reflect.Proxy.newProxyInstance(Wire35.class.getClassLoader(), new Class<?>[] {org.bukkit.util.VoxelShape.class}, (proxy, m, args) -> switch (m.getName()) {
            case "getBoundingBoxes" -> {
                List<BoundingBox> copy = new ArrayList<>();
                for (BoundingBox b : boxes) {
                    copy.add(b.clone());
                }
                yield (Collection<BoundingBox>) copy;
            }
            case "overlaps" -> {
                boolean hit = false;
                for (BoundingBox b : boxes) {
                    if (b.overlaps((BoundingBox) args[0])) {
                        hit = true;
                    }
                }
                yield hit;
            }
            case "hashCode" -> boxes.hashCode();
            case "equals" -> proxy == args[0];
            case "toString" -> "VoxelShape" + boxes;
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    public static RayTraceResult ray(String body) {
        String[] p = body.split(";", -1);
        Vector hit = new Vector(Double.parseDouble(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]));
        BlockFace face = p[3].isEmpty() ? null : BlockFace.valueOf(p[3]);
        if (!p[4].isEmpty()) {
            Block block = (Block) Wire.decode(p[4], Block.class, null);
            return new RayTraceResult(hit, block, face);
        }
        if (!p[5].isEmpty()) {
            Entity e = Rzmc.anyEntity(UUID.fromString(p[5]));
            return new RayTraceResult(hit, e, face);
        }
        return new RayTraceResult(hit);
    }

    private static RayTraceResult parse(String r) {
        if (r == null || r.isEmpty() || r.equals("n")) {
            return null;
        }
        return ray(r.substring(1));
    }

    private static double[] pos(Object start) {
        if (start instanceof io.papermc.paper.math.Position p) {
            return new double[] {p.x(), p.y(), p.z()};
        }
        if (start instanceof org.bukkit.Location l) {
            return new double[] {l.getX(), l.getY(), l.getZ()};
        }
        throw new IllegalArgumentException("start must be a Position or Location");
    }

    private static String mode(FluidCollisionMode m) {
        return m == null ? "NEVER" : m.name();
    }

    public static RayTraceResult blocks(String world, Object start, Vector dir, double max, FluidCollisionMode mode, boolean ignorePassable, Predicate<? super Block> filter) {
        double[] o = pos(start);
        if (dir.lengthSquared() == 0 || max <= 0) {
            return null;
        }
        Vector d = dir.clone().normalize();
        double travelled = 0;
        for (int i = 0; i < 256 && travelled <= max; i++) {
            String r = Natives.op("world.ray_blocks", new String[] {world, String.valueOf(o[0]), String.valueOf(o[1]), String.valueOf(o[2]), String.valueOf(d.getX()), String.valueOf(d.getY()), String.valueOf(d.getZ()), String.valueOf(max - travelled), mode(mode), String.valueOf(ignorePassable)});
            RayTraceResult res = parse(r);
            if (res == null) {
                return null;
            }
            if (filter == null || filter.test(res.getHitBlock())) {
                return res;
            }
            Vector h = res.getHitPosition();
            double step = Math.max(h.distance(new Vector(o[0], o[1], o[2])), 0.0) + 1.0e-4;
            travelled += step;
            o = new double[] {o[0] + d.getX() * step, o[1] + d.getY() * step, o[2] + d.getZ() * step};
        }
        return null;
    }

    public static RayTraceResult entities(String world, Object start, Vector dir, double max, double raySize, Predicate<? super Entity> filter) {
        double[] o = pos(start);
        if (dir.lengthSquared() == 0 || max <= 0) {
            return null;
        }
        Vector d = dir.clone().normalize();
        String r = Natives.op("world.ray_entities", new String[] {world, String.valueOf(o[0]), String.valueOf(o[1]), String.valueOf(o[2]), String.valueOf(d.getX()), String.valueOf(d.getY()), String.valueOf(d.getZ()), String.valueOf(max), String.valueOf(raySize)});
        if (r == null || r.isEmpty() || r.charAt(0) != 'A') {
            return null;
        }
        for (String s : Wire35.list(r)) {
            RayTraceResult res = parse(s);
            if (res == null || res.getHitEntity() == null) {
                continue;
            }
            if (filter == null || filter.test(res.getHitEntity())) {
                return res;
            }
        }
        return null;
    }

    private static List<String> list(String r) {
        List<String> out = new ArrayList<>();
        com.google.gson.JsonArray a = com.google.gson.JsonParser.parseString(r.substring(1)).getAsJsonArray();
        for (com.google.gson.JsonElement e : a) {
            out.add(e.getAsString());
        }
        return out;
    }

    public static RayTraceResult both(String world, Object start, Vector dir, double max, FluidCollisionMode mode, boolean ignorePassable, double raySize, Predicate<? super Entity> entityFilter, Predicate<? super Block> blockFilter, boolean wantBlocks, boolean wantEntities) {
        RayTraceResult b = wantBlocks ? blocks(world, start, dir, max, mode, ignorePassable, blockFilter) : null;
        double[] o = pos(start);
        Vector origin = new Vector(o[0], o[1], o[2]);
        double reach = b == null ? max : b.getHitPosition().distance(origin);
        RayTraceResult e = wantEntities ? entities(world, start, dir, reach, raySize, entityFilter) : null;
        if (e != null) {
            return e;
        }
        return b;
    }

    @SuppressWarnings("unchecked")
    public static RayTraceResult builder(String world, java.util.function.Consumer<io.papermc.paper.raytracing.PositionedRayTraceConfigurationBuilder> consumer) {
        final java.util.Map<String, Object[]> set = new java.util.HashMap<>();
        Object proxy = java.lang.reflect.Proxy.newProxyInstance(Wire35.class.getClassLoader(), new Class<?>[] {io.papermc.paper.raytracing.PositionedRayTraceConfigurationBuilder.class}, (p, m, args) -> {
            String n = m.getName();
            if (n.equals("hashCode")) {
                return System.identityHashCode(p);
            }
            if (n.equals("equals")) {
                return p == args[0];
            }
            if (n.equals("toString")) {
                return "RayTraceBuilder";
            }
            set.put(n, args == null ? new Object[0] : args);
            return m.getReturnType().isInstance(p) ? p : null;
        });
        consumer.accept((io.papermc.paper.raytracing.PositionedRayTraceConfigurationBuilder) proxy);
        Object start = set.containsKey("start") ? set.get("start")[0] : null;
        Vector dir = set.containsKey("direction") ? (Vector) set.get("direction")[0] : null;
        if (start == null || dir == null) {
            throw new IllegalStateException("start and direction are required");
        }
        double max = set.containsKey("maxDistance") ? ((Number) set.get("maxDistance")[0]).doubleValue() : 128.0;
        FluidCollisionMode mode = set.containsKey("fluidCollisionMode") ? (FluidCollisionMode) set.get("fluidCollisionMode")[0] : FluidCollisionMode.NEVER;
        boolean ignore = set.containsKey("ignorePassableBlocks") && (Boolean) set.get("ignorePassableBlocks")[0];
        double size = set.containsKey("raySize") ? ((Number) set.get("raySize")[0]).doubleValue() : 0.0;
        Predicate<? super Entity> ef = set.containsKey("entityFilter") ? (Predicate<? super Entity>) set.get("entityFilter")[0] : null;
        Predicate<? super Block> bf = set.containsKey("blockFilter") ? (Predicate<? super Block>) set.get("blockFilter")[0] : null;
        boolean wantBlocks = true;
        boolean wantEntities = true;
        if (set.containsKey("targets")) {
            wantBlocks = false;
            wantEntities = false;
            for (Object a : set.get("targets")) {
                if (a instanceof Object[] arr) {
                    for (Object t : arr) {
                        String name = String.valueOf(t);
                        wantBlocks |= name.contains("BLOCK");
                        wantEntities |= name.contains("ENTIT");
                    }
                } else if (a != null) {
                    String name = String.valueOf(a);
                    wantBlocks |= name.contains("BLOCK");
                    wantEntities |= name.contains("ENTIT");
                }
            }
        }
        return both(world, start, dir, max, mode, ignore, size, ef, bf, wantBlocks, wantEntities);
    }
}
