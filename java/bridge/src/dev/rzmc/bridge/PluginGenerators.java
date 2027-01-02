package dev.rzmc.bridge;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.World;
import org.bukkit.block.Biome;
import org.bukkit.block.data.BlockData;
import org.bukkit.generator.BiomeProvider;
import org.bukkit.generator.ChunkGenerator;
import org.bukkit.generator.WorldInfo;

public final class PluginGenerators {
    private static final Map<String, Entry> MAP = new ConcurrentHashMap<>();
    private static final ThreadLocal<Holder> LAST = new ThreadLocal<>();

    private PluginGenerators() {
    }

    static final class Entry {
        final ChunkGenerator generator;
        final BiomeProvider biomes;
        final WorldInfo info;
        final int minY;
        final int maxY;

        Entry(ChunkGenerator generator, BiomeProvider biomes, WorldInfo info, int minY, int maxY) {
            this.generator = generator;
            this.biomes = biomes;
            this.info = info;
            this.minY = minY;
            this.maxY = maxY;
        }
    }

    static BiomeProvider biomes(String world) {
        Entry e = MAP.get(world);
        return e == null ? null : e.biomes;
    }

    public static void register(String world, World.Environment env, long seed, ChunkGenerator generator, BiomeProvider biomes) {
        if (generator == null && biomes == null) {
            return;
        }
        int minY = env == World.Environment.NORMAL ? -64 : 0;
        int maxY = env == World.Environment.NORMAL ? 320 : 256;
        UUID uid = UUID.nameUUIDFromBytes(("rzmc-world:" + world).getBytes(StandardCharsets.UTF_8));
        WorldInfo info = new WorldInfo() {
            @Override
            public String getName() {
                return world;
            }

            @Override
            public UUID getUID() {
                return uid;
            }

            @Override
            public World.Environment getEnvironment() {
                return env;
            }

            @Override
            public long getSeed() {
                return seed;
            }

            @Override
            public int getMinHeight() {
                return minY;
            }

            @Override
            public int getMaxHeight() {
                return maxY;
            }

            public org.bukkit.generator.BiomeProvider vanillaBiomeProvider() {
                return null;
            }

            public java.util.Set<org.bukkit.FeatureFlag> getFeatureFlags() {
                return java.util.Set.of();
            }

            public org.bukkit.NamespacedKey getKey() {
                return new org.bukkit.NamespacedKey("rzmc", world.toLowerCase(java.util.Locale.ROOT).replaceAll("[^a-z0-9_./-]", "_"));
            }
        };
        MAP.put(world, new Entry(generator, biomes, info, minY, maxY));
    }

    public static boolean has(String world) {
        return MAP.containsKey(world);
    }

    public static ChunkGenerator.ChunkData newData(WorldInfo info, int minY, int maxY, List<String> palette) {
        int height = maxY - minY;
        short[] cells = new short[height * 256];
        Map<String, Integer> index = new HashMap<>();
        palette.add("minecraft:air");
        index.put("minecraft:air", 0);
        Holder h = new Holder(cells, palette, index, minY, maxY);
        LAST.set(h);
        return (ChunkGenerator.ChunkData) Proxy.newProxyInstance(PluginGenerators.class.getClassLoader(), new Class<?>[] {ChunkGenerator.ChunkData.class, Holder.Access.class}, (proxy, m, a) -> h.call(proxy, m.getName(), a));
    }

    static final class Holder {
        interface Access {
        }

        final short[] cells;
        final List<String> palette;
        final Map<String, Integer> index;
        final int minY;
        final int maxY;

        Holder(short[] cells, List<String> palette, Map<String, Integer> index, int minY, int maxY) {
            this.cells = cells;
            this.palette = palette;
            this.index = index;
            this.minY = minY;
            this.maxY = maxY;
        }

        int id(Object value) {
            String s;
            if (value instanceof Material m) {
                s = Materials.toKey(m);
            } else if (value instanceof BlockData d) {
                s = d.getAsString();
                if (!s.startsWith("minecraft:") && !s.contains(":")) {
                    s = "minecraft:" + s;
                }
            } else {
                s = Materials.toKey(((org.bukkit.material.MaterialData) value).getItemType());
            }
            Integer i = index.get(s);
            if (i == null) {
                i = palette.size();
                palette.add(s);
                index.put(s, i);
            }
            return i;
        }

        boolean in(int x, int y, int z) {
            return x >= 0 && x < 16 && z >= 0 && z < 16 && y >= minY && y < maxY;
        }

        int pos(int x, int y, int z) {
            return ((y - minY) * 16 + z) * 16 + x;
        }

        Object call(Object proxy, String name, Object[] a) {
            switch (name) {
                case "getMinHeight":
                    return minY;
                case "getMaxHeight":
                    return maxY;
                case "setBlock": {
                    int x = (Integer) a[0];
                    int y = (Integer) a[1];
                    int z = (Integer) a[2];
                    if (in(x, y, z)) {
                        cells[pos(x, y, z)] = (short) id(a[3]);
                    }
                    return null;
                }
                case "setRegion": {
                    if (a.length == 7) {
                        int id = id(a[6]);
                        for (int y = Math.max((Integer) a[1], minY); y < Math.min((Integer) a[4], maxY); y++) {
                            for (int z = Math.max((Integer) a[2], 0); z < Math.min((Integer) a[5], 16); z++) {
                                for (int x = Math.max((Integer) a[0], 0); x < Math.min((Integer) a[3], 16); x++) {
                                    cells[pos(x, y, z)] = (short) id;
                                }
                            }
                        }
                    }
                    return null;
                }
                case "getType": {
                    int x = (Integer) a[0];
                    int y = (Integer) a[1];
                    int z = (Integer) a[2];
                    if (!in(x, y, z)) {
                        return Material.AIR;
                    }
                    return Materials.fromKey(palette.get(cells[pos(x, y, z)]).split("\\[")[0]);
                }
                case "getBlockData":
                case "getTypeAndData": {
                    int x = (Integer) a[0];
                    int y = (Integer) a[1];
                    int z = (Integer) a[2];
                    String s = in(x, y, z) ? palette.get(cells[pos(x, y, z)]) : "minecraft:air";
                    return org.bukkit.Bukkit.createBlockData(s);
                }
                case "toString":
                    return "RzmcChunkData";
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == a[0];
                default:
                    return Bag.defaultFor(Object.class);
            }
        }
    }

    public static byte[] generate(String world, int cx, int cz) {
        Entry e = MAP.get(world);
        if (e == null) {
            return null;
        }
        try {
            List<String> palette = new ArrayList<>();
            ChunkGenerator.ChunkData data = newData(e.info, e.minY, e.maxY, palette);
            Holder h = LAST.get();
            boolean vanilla = false;
            if (e.generator != null) {
                long s = e.info.getSeed();
                Random r = new Random(s ^ (cx * 341873128712L) ^ (cz * 132897987541L));
                vanilla = e.generator.shouldGenerateNoise() || e.generator.shouldGenerateSurface() || e.generator.shouldGenerateBedrock() || e.generator.shouldGenerateCaves();
                e.generator.generateNoise(e.info, r, cx, cz, data);
                e.generator.generateSurface(e.info, r, cx, cz, data);
                e.generator.generateBedrock(e.info, r, cx, cz, data);
                e.generator.generateCaves(e.info, r, cx, cz, data);
                populate(e, h, cx, cz);
            }
            ByteArrayOutputStream bytes = new ByteArrayOutputStream(1 << 16);
            DataOutputStream out = new DataOutputStream(bytes);
            out.writeInt(vanilla ? 1 : 0);
            out.writeInt(e.minY);
            out.writeInt(e.maxY);
            writePalette(out, h.palette);
            for (short c : h.cells) {
                out.writeShort(c);
            }
            List<String> biomePalette = new ArrayList<>();
            Map<String, Integer> biomeIndex = new HashMap<>();
            int cellsY = (e.maxY - e.minY) / 4;
            short[] biomeCells = new short[cellsY * 16];
            boolean hasBiomes = e.biomes != null;
            if (hasBiomes) {
                for (int cy = 0; cy < cellsY; cy++) {
                    for (int cz2 = 0; cz2 < 4; cz2++) {
                        for (int cx2 = 0; cx2 < 4; cx2++) {
                            Biome b = e.biomes.getBiome(e.info, cx * 16 + cx2 * 4, e.minY + cy * 4, cz * 16 + cz2 * 4);
                            String k = b == null ? "minecraft:plains" : b.getKey().toString();
                            Integer i = biomeIndex.get(k);
                            if (i == null) {
                                i = biomePalette.size();
                                biomePalette.add(k);
                                biomeIndex.put(k, i);
                            }
                            biomeCells[(cy * 4 + cz2) * 4 + cx2] = (short) (int) i;
                        }
                    }
                }
            }
            out.writeInt(hasBiomes ? 1 : 0);
            if (hasBiomes) {
                writePalette(out, biomePalette);
                for (short c : biomeCells) {
                    out.writeShort(c);
                }
            }
            out.flush();
            return bytes.toByteArray();
        } catch (Throwable t) {
            Rzmc.logServer(4, "Chunk generator for " + world + " failed at " + cx + "," + cz + ": " + t + (t.getCause() != null ? " caused by " + t.getCause() : "") + " at " + java.util.Arrays.toString(java.util.Arrays.copyOf(t.getStackTrace(), Math.min(6, t.getStackTrace().length))) + (t.getCause() != null ? " cause at " + java.util.Arrays.toString(java.util.Arrays.copyOf(t.getCause().getStackTrace(), Math.min(6, t.getCause().getStackTrace().length))) : ""));
            return null;
        }
    }

    private static void populate(Entry e, Holder h, int cx, int cz) {
        List<org.bukkit.generator.BlockPopulator> pops;
        try {
            World w = org.bukkit.Bukkit.getWorld(e.info.getName());
            pops = e.generator.getDefaultPopulators(w);
        } catch (Throwable t) {
            return;
        }
        if (pops == null || pops.isEmpty()) {
            return;
        }
        org.bukkit.generator.LimitedRegion region = (org.bukkit.generator.LimitedRegion) Proxy.newProxyInstance(PluginGenerators.class.getClassLoader(), new Class<?>[] {org.bukkit.generator.LimitedRegion.class}, (proxy, m, a) -> regionCall(h, cx, cz, proxy, m, a));
        for (org.bukkit.generator.BlockPopulator p : pops) {
            Random r = new Random(e.info.getSeed());
            long xr = r.nextLong() / 2L * 2L + 1L;
            long zr = r.nextLong() / 2L * 2L + 1L;
            r.setSeed(((long) cx * xr + (long) cz * zr) ^ e.info.getSeed());
            try {
                p.populate(e.info, r, cx, cz, region);
            } catch (Throwable t) {
                Rzmc.logServer(4, "Populator " + p.getClass().getName() + " failed at " + cx + "," + cz + ": " + t);
            }
        }
    }

    private static Object regionCall(Holder h, int cx, int cz, Object proxy, java.lang.reflect.Method m, Object[] a) {
        String name = m.getName();
        Object[] args = a == null ? new Object[0] : a;
        int x = 0;
        int y = 0;
        int z = 0;
        boolean coords = args.length >= 3 && args[0] instanceof Integer && args[1] instanceof Integer && args[2] instanceof Integer;
        boolean loc = args.length >= 1 && args[0] instanceof org.bukkit.Location;
        if (coords) {
            x = (Integer) args[0] - cx * 16;
            y = (Integer) args[1];
            z = (Integer) args[2] - cz * 16;
        } else if (loc) {
            org.bukkit.Location l = (org.bukkit.Location) args[0];
            x = l.getBlockX() - cx * 16;
            y = l.getBlockY();
            z = l.getBlockZ() - cz * 16;
        }
        switch (name) {
            case "getBuffer":
                return 0;
            case "getCenterChunkX":
                return cx;
            case "getCenterChunkZ":
                return cz;
            case "isInRegion":
                return h.in(x, y, z);
            case "getType": {
                if (!h.in(x, y, z)) {
                    return Material.AIR;
                }
                return Materials.fromKey(h.palette.get(h.cells[h.pos(x, y, z)]).split("\\[")[0]);
            }
            case "getBlockData": {
                String s = h.in(x, y, z) ? h.palette.get(h.cells[h.pos(x, y, z)]) : "minecraft:air";
                return org.bukkit.Bukkit.createBlockData(s);
            }
            case "setType":
            case "setBlockData": {
                Object v = args[coords ? 3 : 1];
                if (h.in(x, y, z)) {
                    h.cells[h.pos(x, y, z)] = (short) h.id(v);
                }
                return null;
            }
            case "getHighestBlockYAt": {
                int bx = coords ? x : (args[0] instanceof Integer ? (Integer) args[0] - cx * 16 : x);
                int bz = args.length >= 2 && args[0] instanceof Integer && args[1] instanceof Integer ? (Integer) args[1] - cz * 16 : z;
                for (int yy = h.maxY - 1; yy >= h.minY; yy--) {
                    if (h.in(bx, yy, bz) && h.cells[h.pos(bx, yy, bz)] != 0) {
                        return yy;
                    }
                }
                return h.minY;
            }
            case "toString":
                return "RzmcLimitedRegion";
            case "hashCode":
                return System.identityHashCode(proxy);
            case "equals":
                return proxy == args[0];
            default:
                return Bag.defaultFor(m.getReturnType());
        }
    }

    private static void writePalette(DataOutputStream out, List<String> palette) throws IOException {
        out.writeInt(palette.size());
        for (String s : palette) {
            byte[] b = s.getBytes(StandardCharsets.UTF_8);
            out.writeShort(b.length);
            out.write(b);
        }
    }

    public static ChunkGenerator.ChunkData createData(World world) {
        int minY = world == null ? -64 : world.getMinHeight();
        int maxY = world == null ? 320 : world.getMaxHeight();
        return newData(world, minY, maxY, new ArrayList<>());
    }
}
