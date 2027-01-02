package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenWorld;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.kyori.adventure.key.Key;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.block.data.BlockData;
import org.bukkit.entity.Player;

public final class RzmcWorld extends GenWorld {

    @Override
    protected String rzmcOwner() {
        return "world|" + name;
    }
    private final String name;
    private final UUID uid;

    RzmcWorld(String name) {
        this.name = name;
        this.uid = UUID.nameUUIDFromBytes(("rzmc-world:" + name).getBytes(StandardCharsets.UTF_8));
    }

    @Override
    public String getName() {
        return name;
    }

    @Override
    public UUID getUID() {
        return uid;
    }

    @Override
    public Key key() {
        return new NamespacedKey("minecraft", name.toLowerCase());
    }

    @Override
    public NamespacedKey getKey() {
        return new NamespacedKey("minecraft", name.toLowerCase());
    }

    @Override
    public Block getBlockAt(int x, int y, int z) {
        return new RzmcBlock(this, x, y, z);
    }

    @Override
    public boolean hasCollisionsIn(org.bukkit.util.BoundingBox box) {
        int x0 = (int) Math.floor(box.getMinX());
        int y0 = (int) Math.floor(box.getMinY());
        int z0 = (int) Math.floor(box.getMinZ());
        int x1 = (int) Math.floor(box.getMaxX() - 1.0E-7);
        int y1 = (int) Math.floor(box.getMaxY() - 1.0E-7);
        int z1 = (int) Math.floor(box.getMaxZ() - 1.0E-7);
        if ((long) (x1 - x0 + 1) * (y1 - y0 + 1) * (z1 - z0 + 1) > 4096) {
            return false;
        }
        for (int x = x0; x <= x1; x++) {
            for (int y = y0; y <= y1; y++) {
                for (int z = z0; z <= z1; z++) {
                    if (getBlockAt(x, y, z).getType().isSolid()) {
                        return true;
                    }
                }
            }
        }
        return false;
    }

    @Override
    public Block getBlockAt(Location l) {
        return new RzmcBlock(this, l.getBlockX(), l.getBlockY(), l.getBlockZ());
    }

    @Override
    public Material getType(int x, int y, int z) {
        return Materials.fromState(Natives.blockState(name, x, y, z));
    }

    @Override
    public Material getType(Location l) {
        return getType(l.getBlockX(), l.getBlockY(), l.getBlockZ());
    }

    @Override
    public BlockData getBlockData(int x, int y, int z) {
        return BlockDataProxy.fromState(Natives.blockState(name, x, y, z));
    }

    @Override
    public BlockData getBlockData(Location l) {
        return getBlockData(l.getBlockX(), l.getBlockY(), l.getBlockZ());
    }

    @Override
    public void setBlockData(int x, int y, int z, BlockData data) {
        Natives.setBlockState(name, x, y, z, BlockDataProxy.stateOf(data));
    }

    @Override
    public void setBlockData(Location l, BlockData data) {
        setBlockData(l.getBlockX(), l.getBlockY(), l.getBlockZ(), data);
    }

    @Override
    public void setType(int x, int y, int z, Material m) {
        Natives.setBlockState(name, x, y, z, m == Material.AIR ? Natives.defaultState("minecraft:air") : Natives.defaultState(Materials.toKey(m)));
    }

    @Override
    public void setType(Location l, Material m) {
        setType(l.getBlockX(), l.getBlockY(), l.getBlockZ(), m);
    }

    @Override
    public org.bukkit.WorldType getWorldType() {
        return org.bukkit.WorldType.NORMAL;
    }

    @Override
    public boolean canGenerateStructures() {
        return true;
    }

    @Override
    public int getHighestBlockYAt(int x, int z) {
        return Natives.highestY(name, x, z);
    }

    @Override
    public int getHighestBlockYAt(Location l) {
        return getHighestBlockYAt(l.getBlockX(), l.getBlockZ());
    }

    @Override
    public Block getHighestBlockAt(int x, int z) {
        return getBlockAt(x, getHighestBlockYAt(x, z), z);
    }

    @Override
    public Block getHighestBlockAt(Location l) {
        return getHighestBlockAt(l.getBlockX(), l.getBlockZ());
    }

    @Override
    public Location getSpawnLocation() {
        double[] out = new double[5];
        Natives.worldSpawn(name, out);
        return new Location(this, out[0], out[1], out[2], (float) out[3], (float) out[4]);
    }

    @Override
    public java.io.File getWorldFolder() {
        String r = Ops.call("world.folder", name);
        return r == null ? new java.io.File(Natives.serverString(5), name) : new java.io.File(r);
    }

    @Override
    public long getTime() {
        return Natives.worldTime(name);
    }

    @Override
    public void setTime(long time) {
        Natives.setWorldTime(name, time);
    }

    @Override
    public long getFullTime() {
        return Natives.worldFullTime(name);
    }

    @Override
    public boolean hasStorm() {
        return Natives.worldInt(name, 4) >= 1;
    }

    @Override
    public void setStorm(boolean storm) {
        Natives.setWeather(name, storm ? 1 : 0);
    }

    @Override
    public boolean isThundering() {
        return Natives.worldInt(name, 4) >= 2;
    }

    @Override
    public void setThundering(boolean thundering) {
        Natives.setWeather(name, thundering ? 2 : hasStorm() ? 1 : 0);
    }

    @Override
    public List<Player> getPlayers() {
        long[] ids = Natives.worldPlayers(name);
        List<Player> out = new ArrayList<>();
        for (int i = 0; i + 1 < ids.length; i += 2) {
            out.add(Rzmc.player(new UUID(ids[i], ids[i + 1])));
        }
        return out;
    }

    @Override
    public <T> boolean setGameRule(org.bukkit.GameRule<T> rule, T value) {
        if (rule instanceof RzmcApiBridge.LegacyRule<?, ?> legacy) {
            return setLegacyRule(legacy, value);
        }
        return super.setGameRule(rule, value);
    }

    @SuppressWarnings("unchecked")
    private <M, L> boolean setLegacyRule(RzmcApiBridge.LegacyRule<M, L> rule, Object value) {
        return super.setGameRule(rule.modern, rule.fromLegacy.apply((L) value));
    }

    @Override
    @SuppressWarnings("unchecked")
    public <T> T getGameRuleValue(org.bukkit.GameRule<T> rule) {
        if (rule instanceof RzmcApiBridge.LegacyRule<?, ?> legacy) {
            return (T) getLegacyRule(legacy);
        }
        return super.getGameRuleValue(rule);
    }

    private <M, L> L getLegacyRule(RzmcApiBridge.LegacyRule<M, L> rule) {
        M value = super.getGameRuleValue(rule.modern);
        return value == null ? null : rule.toLegacy.apply(value);
    }

    @Override
    public void setPVP(boolean pvp) {
        super.setGameRule(org.bukkit.GameRules.PVP, pvp);
    }

    @Override
    public boolean getPVP() {
        return Boolean.TRUE.equals(super.getGameRuleValue(org.bukkit.GameRules.PVP));
    }

    @Override
    public Environment getEnvironment() {
        return switch (Natives.worldInt(name, 3)) {
            case 1 -> Environment.NETHER;
            case 2 -> Environment.THE_END;
            default -> Environment.NORMAL;
        };
    }

    @Override
    public int getMinHeight() {
        return Natives.worldInt(name, 0);
    }

    @Override
    public int getMaxHeight() {
        return Natives.worldInt(name, 1);
    }

    @Override
    public int getSeaLevel() {
        return Natives.worldInt(name, 2);
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcWorld w && w.name.equals(name);
    }

    @Override
    public int hashCode() {
        return name.hashCode();
    }

    @Override
    public String toString() {
        return "CraftWorld{name=" + name + "}";
    }

    @Override
    public org.bukkit.block.BlockState getBlockState(Location l) {
        return getBlockAt(l).getState();
    }

    @Override
    public org.bukkit.block.BlockState getBlockState(int x, int y, int z) {
        return getBlockAt(x, y, z).getState();
    }

    @Override
    public org.bukkit.ChunkSnapshot getEmptyChunkSnapshot(int x, int z, boolean includeBiome, boolean includeBiomeTemp) {
        return RzmcChunkSnapshot.empty(this, x, z);
    }

    @Override
    public org.bukkit.Chunk getChunkAt(int x, int z) {
        return new RzmcChunk(this, x, z);
    }

    @Override
    public org.bukkit.Chunk getChunkAt(int x, int z, boolean generate) {
        return new RzmcChunk(this, x, z);
    }

    @Override
    public org.bukkit.Chunk getChunkAt(Location l) {
        return new RzmcChunk(this, l.getBlockX() >> 4, l.getBlockZ() >> 4);
    }

    @Override
    public org.bukkit.Chunk getChunkAt(Block b) {
        return new RzmcChunk(this, b.getX() >> 4, b.getZ() >> 4);
    }

    @Override
    public boolean isChunkLoaded(int x, int z) {
        return new RzmcChunk(this, x, z).isLoaded();
    }

    @Override
    public boolean isChunkLoaded(org.bukkit.Chunk c) {
        return c.isLoaded();
    }

    @Override
    public boolean loadChunk(int x, int z, boolean generate) {
        return new RzmcChunk(this, x, z).load(generate);
    }

    @Override
    public void loadChunk(int x, int z) {
        new RzmcChunk(this, x, z).load(true);
    }

    @Override
    public void loadChunk(org.bukkit.Chunk c) {
        c.load();
    }

    @Override
    public boolean unloadChunk(int x, int z) {
        return new RzmcChunk(this, x, z).unload(true);
    }

    @Override
    public boolean unloadChunk(int x, int z, boolean save) {
        return new RzmcChunk(this, x, z).unload(save);
    }

    @Override
    public boolean unloadChunk(org.bukkit.Chunk c) {
        return c.unload(true);
    }

    @Override
    public boolean unloadChunkRequest(int x, int z) {
        return new RzmcChunk(this, x, z).unload(true);
    }

    @Override
    public org.bukkit.Chunk[] getLoadedChunks() {
        String r = Ops.call("world.loaded_chunks", name);
        List<org.bukkit.Chunk> out = new java.util.ArrayList<>();
        if (r != null && !r.isEmpty()) {
            for (String s : r.split(",")) {
                String[] p = s.split(":");
                out.add(new RzmcChunk(this, Integer.parseInt(p[0]), Integer.parseInt(p[1])));
            }
        }
        return out.toArray(new org.bukkit.Chunk[0]);
    }

    @Override
    public java.nio.file.Path getWorldPath() {
        return new java.io.File(Natives.serverString(5)).toPath().resolve(Natives.worldNames()[0]);
    }

    private java.util.concurrent.CompletableFuture<org.bukkit.Chunk> chunkFuture(int x, int z, boolean gen) {
        RzmcChunk c = new RzmcChunk(this, x, z);
        if (c.isLoaded()) {
            return java.util.concurrent.CompletableFuture.completedFuture(c);
        }
        ChunkFuture f = new ChunkFuture(CHUNK_IDS.incrementAndGet(), c, gen);
        CHUNK_FUTURES.put(f.id, f);
        if (!Ops.flag("chunk.load_async", name, Integer.toString(x), Integer.toString(z), Boolean.toString(gen), Long.toString(f.id))) {
            CHUNK_FUTURES.remove(f.id);
            f.complete(c.load(gen) ? c : null);
        }
        return f;
    }

    private static final java.util.concurrent.atomic.AtomicLong CHUNK_IDS = new java.util.concurrent.atomic.AtomicLong();
    private static final java.util.Map<Long, ChunkFuture> CHUNK_FUTURES = new java.util.concurrent.ConcurrentHashMap<>();

    static void chunkLoaded(long id, boolean ok) {
        ChunkFuture f = CHUNK_FUTURES.remove(id);
        if (f != null) {
            f.complete(ok ? f.chunk : null);
        }
    }

    private static final class ChunkFuture extends java.util.concurrent.CompletableFuture<org.bukkit.Chunk> {
        private final long id;
        private final RzmcChunk chunk;
        private final boolean gen;

        private ChunkFuture(long id, RzmcChunk chunk, boolean gen) {
            this.id = id;
            this.chunk = chunk;
            this.gen = gen;
        }

        private void finishOnMainThread() {
            if (!isDone() && org.bukkit.Bukkit.isPrimaryThread()) {
                CHUNK_FUTURES.remove(id);
                complete(chunk.load(gen) ? chunk : null);
            }
        }

        @Override
        public org.bukkit.Chunk join() {
            finishOnMainThread();
            return super.join();
        }

        @Override
        public org.bukkit.Chunk get() throws InterruptedException, java.util.concurrent.ExecutionException {
            finishOnMainThread();
            return super.get();
        }

        @Override
        public org.bukkit.Chunk get(long timeout, java.util.concurrent.TimeUnit unit) throws InterruptedException, java.util.concurrent.ExecutionException, java.util.concurrent.TimeoutException {
            finishOnMainThread();
            return super.get(timeout, unit);
        }
    }

    @Override
    public java.util.concurrent.CompletableFuture<io.papermc.paper.world.chunk.ChunkGenerationState> getChunkGenerationStateAsync(int x, int z) {
        return java.util.concurrent.CompletableFuture.completedFuture(getChunkGenerationState(x, z));
    }

    @Override
    public java.util.concurrent.CompletableFuture<org.bukkit.Chunk> getChunkAtAsync(int x, int z, boolean gen, boolean urgent) {
        return chunkFuture(x, z, gen);
    }

    @Override
    public java.util.concurrent.CompletableFuture<org.bukkit.Chunk> getChunkAtAsync(int x, int z, boolean gen) {
        return chunkFuture(x, z, gen);
    }

    @Override
    public java.util.concurrent.CompletableFuture<org.bukkit.Chunk> getChunkAtAsync(int x, int z) {
        return chunkFuture(x, z, true);
    }

    @Override
    public java.util.concurrent.CompletableFuture<org.bukkit.Chunk> getChunkAtAsync(Location l) {
        return chunkFuture(l.getBlockX() >> 4, l.getBlockZ() >> 4, true);
    }

    @Override
    public java.util.concurrent.CompletableFuture<org.bukkit.Chunk> getChunkAtAsync(Block b) {
        return chunkFuture(b.getX() >> 4, b.getZ() >> 4, true);
    }

    @Override
    public boolean addPluginChunkTicket(int x, int z, org.bukkit.plugin.Plugin plugin) {
        return new RzmcChunk(this, x, z).addPluginChunkTicket(plugin);
    }

    @Override
    public boolean removePluginChunkTicket(int x, int z, org.bukkit.plugin.Plugin plugin) {
        return new RzmcChunk(this, x, z).removePluginChunkTicket(plugin);
    }

    @Override
    public void removePluginChunkTickets(org.bukkit.plugin.Plugin plugin) {
        for (org.bukkit.Chunk c : RzmcChunk.ticketedChunks(this)) {
            c.removePluginChunkTicket(plugin);
        }
    }

    @Override
    public java.util.Collection<org.bukkit.plugin.Plugin> getPluginChunkTickets(int x, int z) {
        return new RzmcChunk(this, x, z).getPluginChunkTickets();
    }

    @Override
    public java.util.Map<org.bukkit.plugin.Plugin, java.util.Collection<org.bukkit.Chunk>> getPluginChunkTickets() {
        java.util.Map<org.bukkit.plugin.Plugin, java.util.Collection<org.bukkit.Chunk>> out = new java.util.LinkedHashMap<>();
        for (org.bukkit.Chunk c : RzmcChunk.ticketedChunks(this)) {
            for (org.bukkit.plugin.Plugin p : c.getPluginChunkTickets()) {
                out.computeIfAbsent(p, k -> new java.util.ArrayList<>()).add(c);
            }
        }
        return out;
    }

    @Override
    public java.util.Collection<org.bukkit.Chunk> getForceLoadedChunks() {
        String r = Ops.call("world.forced_chunks", name);
        List<org.bukkit.Chunk> out = new java.util.ArrayList<>();
        if (r != null && !r.isEmpty()) {
            for (String s : r.split(",")) {
                String[] p = s.split(":");
                out.add(new RzmcChunk(this, Integer.parseInt(p[0]), Integer.parseInt(p[1])));
            }
        }
        return out;
    }

    @Override
    public java.util.List<org.bukkit.entity.Entity> getEntities() {
        return Worlds.entities(name);
    }

    @Override
    public java.util.List<org.bukkit.entity.LivingEntity> getLivingEntities() {
        return Worlds.livingEntities(name);
    }

    @Override
    @SuppressWarnings("unchecked")
    public <T extends org.bukkit.entity.Entity> java.util.Collection<T> getEntitiesByClass(Class<T> type) {
        return Worlds.byClass(name, type);
    }

    @Override
    public java.util.Collection<org.bukkit.entity.Entity> getEntitiesByClasses(Class<?>... types) {
        List<org.bukkit.entity.Entity> out = new java.util.ArrayList<>();
        for (org.bukkit.entity.Entity e : getEntities()) {
            for (Class<?> c : types) {
                if (c.isInstance(e)) {
                    out.add(e);
                    break;
                }
            }
        }
        return out;
    }

    @Override
    public org.bukkit.entity.Entity getEntity(java.util.UUID id) {
        for (org.bukkit.entity.Entity e : getEntities()) {
            if (e.getUniqueId().equals(id)) {
                return e;
            }
        }
        return null;
    }

    @Override
    public java.util.Collection<org.bukkit.entity.Entity> getNearbyEntities(Location l, double x, double y, double z) {
        return Worlds.nearby(name, l, x, y, z, null);
    }

    @Override
    public java.util.Collection<org.bukkit.entity.Entity> getNearbyEntities(Location l, double x, double y, double z, java.util.function.Predicate<? super org.bukkit.entity.Entity> filter) {
        return Worlds.nearby(name, l, x, y, z, filter);
    }

    @Override
    public java.util.Collection<org.bukkit.entity.Entity> getNearbyEntities(org.bukkit.util.BoundingBox box) {
        return Worlds.nearby(name, box, null);
    }

    @Override
    public java.util.Collection<org.bukkit.entity.Entity> getNearbyEntities(org.bukkit.util.BoundingBox box, java.util.function.Predicate<? super org.bukkit.entity.Entity> filter) {
        return Worlds.nearby(name, box, filter);
    }

    @Override
    public org.bukkit.entity.Entity spawnEntity(Location l, org.bukkit.entity.EntityType type) {
        return Worlds.spawn(l, type, org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.CUSTOM, null);
    }

    @Override
    public org.bukkit.entity.Entity spawnEntity(Location l, org.bukkit.entity.EntityType type, org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason reason) {
        return Worlds.spawn(l, type, reason, null);
    }

    @Override
    public <T extends org.bukkit.entity.Entity> T spawn(Location l, Class<T> type) {
        return type.cast(Worlds.spawn(l, Worlds.typeOf(type), org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.CUSTOM, null));
    }

    @Override
    @SuppressWarnings("unchecked")
    public <T extends org.bukkit.entity.Entity> T spawn(Location l, Class<T> type, java.util.function.Consumer<? super T> pre) {
        return type.cast(Worlds.spawn(l, Worlds.typeOf(type), org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.CUSTOM, e -> {
            if (pre != null) {
                pre.accept((T) e);
            }
        }));
    }

    @Override
    public org.bukkit.persistence.PersistentDataContainer getPersistentDataContainer() {
        return pdc();
    }

    private RzmcPdc pdcCache;

    private synchronized RzmcPdc pdc() {
        if (pdcCache == null) {
            pdcCache = RzmcPdc.holder("world", name);
        }
        return pdcCache;
    }

    @Override
    public void setMetadata(String key, org.bukkit.metadata.MetadataValue value) {
        Extras.setMetadata(rzmcOwner(), key, value);
    }

    @Override
    public List<org.bukkit.metadata.MetadataValue> getMetadata(String key) {
        return Extras.getMetadata(rzmcOwner(), key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Extras.hasMetadata(rzmcOwner(), key);
    }

    @Override
    public void removeMetadata(String key, org.bukkit.plugin.Plugin plugin) {
        Extras.removeMetadata(rzmcOwner(), key, plugin);
    }

    @Override
    public org.bukkit.WorldBorder getWorldBorder() {
        return Borders.of(this);
    }

    @Override
    public org.bukkit.util.RayTraceResult rayTrace(io.papermc.paper.math.Position a0, org.bukkit.util.Vector a1, double a2, org.bukkit.FluidCollisionMode a3, boolean a4, double a5, java.util.function.Predicate<? super org.bukkit.entity.Entity> a6, java.util.function.Predicate<? super Block> a7) {
        return Wire35.both(name, a0, a1, a2, a3, a4, a5, a6, a7, true, true);
    }

    @Override
    public org.bukkit.util.RayTraceResult rayTrace(java.util.function.Consumer<io.papermc.paper.raytracing.PositionedRayTraceConfigurationBuilder> a0) {
        return Wire35.builder(name, a0);
    }

    @Override
    public org.bukkit.util.RayTraceResult rayTraceEntities(io.papermc.paper.math.Position a0, org.bukkit.util.Vector a1, double a2, double a3, java.util.function.Predicate<? super org.bukkit.entity.Entity> a4) {
        return Wire35.entities(name, a0, a1, a2, a3, a4);
    }

    @Override
    public org.bukkit.util.RayTraceResult rayTraceBlocks(io.papermc.paper.math.Position a0, org.bukkit.util.Vector a1, double a2, org.bukkit.FluidCollisionMode a3, boolean a4, java.util.function.Predicate<? super Block> a5) {
        return Wire35.blocks(name, a0, a1, a2, a3, a4, a5);
    }

    @Override
    public java.util.Collection<org.bukkit.Chunk> getIntersectingChunks(org.bukkit.util.BoundingBox a0) {
        List<org.bukkit.Chunk> out = new ArrayList<>();
        int x0 = (int) Math.floor(a0.getMinX()) >> 4;
        int x1 = (int) Math.floor(a0.getMaxX()) >> 4;
        int z0 = (int) Math.floor(a0.getMinZ()) >> 4;
        int z1 = (int) Math.floor(a0.getMaxZ()) >> 4;
        for (int x = x0; x <= x1; x++) {
            for (int z = z0; z <= z1; z++) {
                out.add(getChunkAt(x, z));
            }
        }
        return out;
    }

    @Override
    public void getChunksAtAsync(int a0, int a1, int a2, int a3, boolean a4, Runnable a5) {
        for (int x = a0; x <= a2; x++) {
            for (int z = a1; z <= a3; z++) {
                new RzmcChunk(this, x, z).load(true);
            }
        }
        if (a5 != null) {
            a5.run();
        }
    }

    @Override
    public org.bukkit.generator.BiomeProvider vanillaBiomeProvider() {
        final RzmcWorld self = this;
        return new org.bukkit.generator.BiomeProvider() {
            @Override
            public org.bukkit.block.Biome getBiome(org.bukkit.generator.WorldInfo info, int x, int y, int z) {
                return self.getBiome(x, y, z);
            }

            @Override
            public java.util.List<org.bukkit.block.Biome> getBiomes(org.bukkit.generator.WorldInfo info) {
                java.util.List<org.bukkit.block.Biome> out = new ArrayList<>();
                org.bukkit.Registry.BIOME.forEach(out::add);
                return out;
            }
        };
    }

    @Override
    public org.bukkit.World.Spigot spigot() {
        final RzmcWorld self = this;
        return new org.bukkit.World.Spigot() {
            @Override
            public org.bukkit.entity.LightningStrike strikeLightning(Location loc, boolean isSilent) {
                return self.strikeLightning(loc);
            }

            @Override
            public org.bukkit.entity.LightningStrike strikeLightningEffect(Location loc, boolean isSilent) {
                return self.strikeLightningEffect(loc);
            }
        };
    }

    @Override
    public io.papermc.paper.block.fluid.FluidData getFluidData(int x, int y, int z) {
        return World36.fluidData(this, x, y, z);
    }

    @Override
    public <T extends org.bukkit.entity.Entity> T createEntity(Location location, Class<T> type) {
        return World36.create(this, location, type);
    }

    @Override
    public <T extends org.bukkit.entity.Entity> T addEntity(T entity) {
        return World36.addEntity(this, entity);
    }

    @Override
    public org.bukkit.generator.ChunkGenerator getGenerator() {
        return World36.generator(this);
    }

    @Override
    public org.bukkit.generator.BiomeProvider getBiomeProvider() {
        return World36.biomeProvider(this);
    }

    @Override
    public java.util.List<org.bukkit.generator.BlockPopulator> getPopulators() {
        return World36.populators(this);
    }

    @Override
    public int getViewDistance() {
        return World36.distance(this, 0);
    }

    @Override
    public int getSendViewDistance() {
        return World36.distance(this, 1);
    }

    @Override
    public int getSimulationDistance() {
        return World36.distance(this, 2);
    }

    @Override
    public void setViewDistance(int distance) {
        World36.setDistance(this, 0, distance);
    }

    @Override
    public void setSendViewDistance(int distance) {
        World36.setDistance(this, 1, distance);
    }

    @Override
    public void setSimulationDistance(int distance) {
        World36.setDistance(this, 2, distance);
    }

    @Override
    public org.bukkit.boss.DragonBattle getEnderDragonBattle() {
        return World36.dragonBattle(this);
    }

    @Override
    public java.util.List<org.bukkit.Raid> getRaids() {
        return World36.raids(this);
    }

    @Override
    public org.bukkit.Raid getRaid(int id) {
        return World36.raid(this, id);
    }

    @Override
    public org.bukkit.Raid locateNearestRaid(Location location, int radius) {
        return World36.nearestRaid(this, location, radius);
    }

    @Override
    public Location locateNearestPoi(Location location, io.papermc.paper.entity.poi.PoiType type, int radius, io.papermc.paper.entity.poi.PoiType.Occupancy occupancy) {
        return World36.nearestPoi(location, type, radius, occupancy);
    }

    @Override
    public java.util.List<io.papermc.paper.entity.poi.PoiSearchResult> locateAllPoiInRange(Location location, java.util.function.Predicate<io.papermc.paper.entity.poi.PoiType> predicate, int radius, io.papermc.paper.entity.poi.PoiType.Occupancy occupancy) {
        return World36.allPoi(location, predicate, radius, occupancy);
    }

    @Override
    public org.bukkit.util.BiomeSearchResult locateNearestBiome(Location origin, int radius, int horizontalInterval, int verticalInterval, org.bukkit.block.Biome... biomes) {
        return World36.nearestBiome(origin, radius, horizontalInterval, verticalInterval, biomes);
    }
}
