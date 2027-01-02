package dev.rzmc.bridge;

import net.kyori.adventure.key.Key;
import org.bukkit.ChunkSnapshot;
import org.bukkit.Material;
import org.bukkit.block.Biome;
import org.bukkit.block.data.BlockData;

public final class RzmcChunkSnapshot implements ChunkSnapshot {
    private final RzmcWorld world;
    private final int cx;
    private final int cz;
    private final int minY;
    private final int height;
    private final int[] states;
    private final long time;
    private final int[] heights = new int[256];

    private RzmcChunkSnapshot(RzmcWorld world, int cx, int cz, int[] states, int minY, int height) {
        this.world = world;
        this.cx = cx;
        this.cz = cz;
        this.states = states;
        this.minY = minY;
        this.height = height;
        this.time = world.getFullTime();
        java.util.Arrays.fill(heights, Integer.MIN_VALUE);
    }

    public static RzmcChunkSnapshot capture(RzmcWorld world, int cx, int cz) {
        int minY = world.getMinHeight();
        int height = world.getMaxHeight() - minY;
        int[] st = new int[16 * 16 * height];
        java.util.Arrays.fill(st, -1);
        return new RzmcChunkSnapshot(world, cx, cz, st, minY, height);
    }

    public static RzmcChunkSnapshot empty(RzmcWorld world, int cx, int cz) {
        int minY = world.getMinHeight();
        int height = world.getMaxHeight() - minY;
        RzmcChunkSnapshot snap = new RzmcChunkSnapshot(world, cx, cz, new int[16 * 16 * height], minY, height);
        java.util.Arrays.fill(snap.heights, minY);
        return snap;
    }

    private int at(int x, int y, int z) {
        if (x < 0 || x > 15 || z < 0 || z > 15 || y < minY || y >= minY + height) {
            throw new IllegalArgumentException("Coordinates out of range");
        }
        return load(((y - minY) * 16 + z) * 16 + x);
    }

    private int load(int i) {
        int v = states[i];
        if (v < 0) {
            v = Natives.blockState(world.getName(), (cx << 4) + (i & 15), minY + (i >> 8), (cz << 4) + ((i >> 4) & 15));
            states[i] = v;
        }
        return v;
    }

    public int stateAt(int x, int y, int z) {
        return at(x, y, z);
    }

    public int minY() {
        return minY;
    }

    public int height() {
        return height;
    }

    @Override
    public int getX() {
        return cx;
    }

    @Override
    public int getZ() {
        return cz;
    }

    @Override
    public String getWorldName() {
        return world.getName();
    }

    @Override
    public Key getWorldKey() {
        return world.getKey();
    }

    @Override
    public Material getBlockType(int x, int y, int z) {
        return Materials.fromState(at(x, y, z));
    }

    @Override
    public BlockData getBlockData(int x, int y, int z) {
        return BlockDataProxy.fromState(at(x, y, z));
    }

    @Override
    public int getData(int x, int y, int z) {
        return 0;
    }

    @Override
    public int getBlockSkyLight(int x, int y, int z) {
        at(x, y, z);
        return 0;
    }

    @Override
    public int getBlockEmittedLight(int x, int y, int z) {
        at(x, y, z);
        return 0;
    }

    @Override
    public int getHighestBlockYAt(int x, int z) {
        if (x < 0 || x > 15 || z < 0 || z > 15) {
            throw new IllegalArgumentException("Coordinates out of range");
        }
        int i = z * 16 + x;
        if (heights[i] == Integer.MIN_VALUE) {
            heights[i] = Natives.highestY(world.getName(), (cx << 4) + x, (cz << 4) + z);
        }
        return heights[i];
    }

    @Override
    public Biome getBiome(int x, int z) {
        return getBiome(x, 0, z);
    }

    @Override
    public Biome getBiome(int x, int y, int z) {
        return world.getBiome((cx << 4) + x, y, (cz << 4) + z);
    }

    @Override
    public double getRawBiomeTemperature(int x, int z) {
        return 0.8;
    }

    @Override
    public double getRawBiomeTemperature(int x, int y, int z) {
        return 0.8;
    }

    @Override
    public long getCaptureFullTime() {
        return time;
    }

    @Override
    public boolean isSectionEmpty(int sy) {
        int from = sy * 16;
        for (int y = from; y < from + 16 && y < height; y++) {
            for (int i = 0; i < 256; i++) {
                if (!Materials.isAirState(load(y * 256 + i))) {
                    return false;
                }
            }
        }
        return true;
    }

    @Override
    public boolean contains(BlockData data) {
        int s = BlockDataProxy.stateOf(data);
        for (int i = 0; i < states.length; i++) {
            if (load(i) == s) {
                return true;
            }
        }
        return false;
    }

    @Override
    public boolean contains(Biome biome) {
        return false;
    }
}
