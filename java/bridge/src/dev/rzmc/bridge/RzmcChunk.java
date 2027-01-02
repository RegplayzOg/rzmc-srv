package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenChunk;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Chunk;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.entity.Entity;
import org.bukkit.persistence.PersistentDataContainer;
import org.bukkit.plugin.Plugin;

public final class RzmcChunk extends GenChunk {
    private static final Map<String, Set<Plugin>> TICKETS = new ConcurrentHashMap<>();
    private final RzmcWorld world;
    private final int x;
    private final int z;

    public RzmcChunk(RzmcWorld world, int x, int z) {
        this.world = world;
        this.x = x;
        this.z = z;
    }

    private String key() {
        return world.getName() + "|" + x + "|" + z;
    }

    @Override
    protected String rzmcOwner() {
        return "chunk|" + key();
    }

    public static Collection<Chunk> ticketedChunks(RzmcWorld w) {
        Collection<Chunk> out = new ArrayList<>();
        for (Map.Entry<String, Set<Plugin>> e : TICKETS.entrySet()) {
            String[] p = e.getKey().split("[|]");
            if (p[0].equals(w.getName()) && !e.getValue().isEmpty()) {
                out.add(new RzmcChunk(w, Integer.parseInt(p[1]), Integer.parseInt(p[2])));
            }
        }
        return out;
    }

    public static Collection<Plugin> ticketsOf(String key) {
        Set<Plugin> s = TICKETS.get(key);
        return s == null ? Collections.emptySet() : new LinkedHashSet<>(s);
    }

    @Override
    public int getX() {
        return x;
    }

    @Override
    public int getZ() {
        return z;
    }

    @Override
    public World getWorld() {
        return world;
    }

    @Override
    public Block getBlock(int bx, int by, int bz) {
        if (bx < 0 || bx > 15 || bz < 0 || bz > 15) {
            throw new IllegalArgumentException("Chunk-relative coordinates out of range");
        }
        return world.getBlockAt((x << 4) + bx, by, (z << 4) + bz);
    }

    @Override
    public boolean isLoaded() {
        return Ops.flag("chunk.loaded", world.getName(), Integer.toString(x), Integer.toString(z));
    }

    @Override
    public boolean load() {
        return load(true);
    }

    @Override
    public boolean load(boolean generate) {
        return Ops.flag("chunk.load", world.getName(), Integer.toString(x), Integer.toString(z), Boolean.toString(generate));
    }

    @Override
    public boolean unload() {
        return unload(true);
    }

    @Override
    public boolean unload(boolean save) {
        return Ops.flag("chunk.unload", world.getName(), Integer.toString(x), Integer.toString(z), Boolean.toString(save));
    }

    @Override
    public boolean isForceLoaded() {
        return Ops.flag("chunk.forced", world.getName(), Integer.toString(x), Integer.toString(z));
    }

    @Override
    public void setForceLoaded(boolean forced) {
        Ops.call("chunk.force", world.getName(), Integer.toString(x), Integer.toString(z), Boolean.toString(forced));
    }

    @Override
    public boolean addPluginChunkTicket(Plugin plugin) {
        Set<Plugin> s = TICKETS.computeIfAbsent(key(), k -> ConcurrentHashMap.newKeySet());
        boolean added = s.add(plugin);
        if (added) {
            Ops.call("chunk.ticket", world.getName(), Integer.toString(x), Integer.toString(z), plugin.getName(), "add");
        }
        return added;
    }

    @Override
    public boolean removePluginChunkTicket(Plugin plugin) {
        Set<Plugin> s = TICKETS.get(key());
        boolean removed = s != null && s.remove(plugin);
        if (removed) {
            Ops.call("chunk.ticket", world.getName(), Integer.toString(x), Integer.toString(z), plugin.getName(), "remove");
            if (s.isEmpty()) {
                TICKETS.remove(key());
            }
        }
        return removed;
    }

    @Override
    public Collection<Plugin> getPluginChunkTickets() {
        return ticketsOf(key());
    }

    @Override
    public boolean isSlimeChunk() {
        long seed = world.getSeed();
        java.util.Random r = new java.util.Random(seed + (long) (x * x * 0x4c1906) + (long) (x * 0x5ac0db) + (long) (z * z) * 0x4307a7L + (long) (z * 0x5f24f) ^ 0x3ad8025fL);
        return r.nextInt(10) == 0;
    }

    @Override
    public Entity[] getEntities() {
        Collection<Entity> all = world.getEntities();
        java.util.List<Entity> out = new ArrayList<>();
        for (Entity e : all) {
            if (((int) Math.floor(e.getLocation().getX())) >> 4 == x && ((int) Math.floor(e.getLocation().getZ())) >> 4 == z) {
                out.add(e);
            }
        }
        return out.toArray(new Entity[0]);
    }

    @Override
    public org.bukkit.ChunkSnapshot getChunkSnapshot(boolean includeMaxBlockY, boolean includeBiome, boolean includeBiomeTempRain, boolean useDefault) {
        return RzmcChunkSnapshot.capture(world, x, z);
    }

    @Override
    public org.bukkit.block.BlockState[] getTileEntities(boolean useSnapshot) {
        return getTileEntities(b -> true, useSnapshot).toArray(new org.bukkit.block.BlockState[0]);
    }

    @Override
    public Collection<org.bukkit.block.BlockState> getTileEntities(java.util.function.Predicate<? super Block> blockPredicate, boolean useSnapshot) {
        RzmcChunkSnapshot snap = RzmcChunkSnapshot.capture(world, x, z);
        java.util.List<org.bukkit.block.BlockState> out = new ArrayList<>();
        for (int y = 0; y < snap.height(); y++) {
            for (int bz = 0; bz < 16; bz++) {
                for (int bx = 0; bx < 16; bx++) {
                    int st = snap.stateAt(bx, snap.minY() + y, bz);
                    if (TileStates.interfaceFor(Materials.fromState(st)) == null) {
                        continue;
                    }
                    Block b = world.getBlockAt((x << 4) + bx, snap.minY() + y, (z << 4) + bz);
                    if (blockPredicate.test(b)) {
                        out.add(b.getState());
                    }
                }
            }
        }
        return out;
    }

    @Override
    public PersistentDataContainer getPersistentDataContainer() {
        return RzmcPdc.holder("chunk", key());
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcChunk c && c.x == x && c.z == z && c.world.getName().equals(world.getName());
    }

    @Override
    public int hashCode() {
        return (x * 31 + z) * 31 + world.getName().hashCode();
    }

    @Override
    public String toString() {
        return "CraftChunk{x=" + x + "z=" + z + "}";
    }
}
