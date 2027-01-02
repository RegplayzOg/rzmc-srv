package dev.rzmc.bridge;

import java.io.File;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;
import org.bukkit.Bukkit;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.data.Ageable;
import org.bukkit.block.data.BlockData;
import org.bukkit.block.data.Directional;
import org.bukkit.block.data.Levelled;
import org.bukkit.block.data.Orientable;
import org.bukkit.block.data.Rotatable;
import org.bukkit.block.data.type.Slab;
import org.bukkit.block.data.type.Stairs;
import org.bukkit.block.data.type.Snow;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.event.entity.CreatureSpawnEvent;
import org.bukkit.material.MaterialData;

public final class World36 {
    private World36() {
    }

    static Object proxy(Class<?> type, InvocationHandler h) {
        return Proxy.newProxyInstance(World36.class.getClassLoader(), new Class<?>[] {type}, (p, m, a) -> {
            if (m.getDeclaringClass() == Object.class || m.getParameterCount() == 0 && (m.getName().equals("hashCode") || m.getName().equals("toString")) || m.getName().equals("equals") && m.getParameterCount() == 1) {
                switch (m.getName()) {
                    case "hashCode":
                        return System.identityHashCode(p);
                    case "equals":
                        return p == a[0];
                    case "toString":
                        return type.getSimpleName() + "@" + Integer.toHexString(System.identityHashCode(p));
                    default:
                        break;
                }
            }
            return h.invoke(p, m, a);
        });
    }

    static Object dflt(Class<?> rt) {
        if (rt == boolean.class) {
            return false;
        }
        if (rt == int.class) {
            return 0;
        }
        if (rt == long.class) {
            return 0L;
        }
        if (rt == float.class) {
            return 0f;
        }
        if (rt == double.class) {
            return 0d;
        }
        if (rt == short.class) {
            return (short) 0;
        }
        if (rt == byte.class) {
            return (byte) 0;
        }
        if (rt == char.class) {
            return (char) 0;
        }
        return null;
    }

    static String[] a(Object... v) {
        String[] out = new String[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = String.valueOf(v[i]);
        }
        return out;
    }

    static String op(String name, Object... args) {
        return Natives.op(name, a(args));
    }

    static org.bukkit.Sound sound(String key) {
        if (key == null || key.isEmpty()) {
            return null;
        }
        return org.bukkit.Registry.SOUNDS.get(NamespacedKey.fromString(key));
    }

    private static String[] soundRow(Block b) {
        String r = op("block.sound", b.getWorld().getName(), b.getX(), b.getY(), b.getZ());
        if (r == null || r.isEmpty()) {
            throw new IllegalStateException("no sound type for " + b.getType());
        }
        return r.split("[|]", -1);
    }

    public static org.bukkit.SoundGroup soundGroup(Block b) {
        String[] r = soundRow(b);
        return (org.bukkit.SoundGroup) proxy(org.bukkit.SoundGroup.class, (p, m, args) -> switch (m.getName()) {
            case "getVolume" -> Float.parseFloat(r[1]);
            case "getPitch" -> Float.parseFloat(r[2]);
            case "getBreakSound" -> sound(r[3]);
            case "getStepSound" -> sound(r[4]);
            case "getPlaceSound" -> sound(r[5]);
            case "getHitSound" -> sound(r[6]);
            case "getFallSound" -> sound(r[7]);
            default -> dflt(m.getReturnType());
        });
    }

    public static boolean canPlace(Block b, BlockData data) {
        if (data == null) {
            throw new IllegalArgumentException("data");
        }
        return Ops.flag("block.can_place", b.getWorld().getName(), String.valueOf(b.getX()), String.valueOf(b.getY()), String.valueOf(b.getZ()), data.getAsString());
    }

    private static int dirTorch(BlockFace f) {
        return switch (f) {
            case EAST -> 1;
            case WEST -> 2;
            case SOUTH -> 3;
            case NORTH -> 4;
            default -> 5;
        };
    }

    private static int dirFull(BlockFace f) {
        return switch (f) {
            case DOWN -> 0;
            case UP -> 1;
            case NORTH -> 2;
            case SOUTH -> 3;
            case WEST -> 4;
            case EAST -> 5;
            default -> 0;
        };
    }

    private static BlockFace faceTorch(int v) {
        return switch (v) {
            case 1 -> BlockFace.EAST;
            case 2 -> BlockFace.WEST;
            case 3 -> BlockFace.SOUTH;
            case 4 -> BlockFace.NORTH;
            default -> BlockFace.UP;
        };
    }

    private static BlockFace faceFull(int v) {
        return switch (v) {
            case 0 -> BlockFace.DOWN;
            case 1 -> BlockFace.UP;
            case 2 -> BlockFace.NORTH;
            case 3 -> BlockFace.SOUTH;
            case 4 -> BlockFace.WEST;
            default -> BlockFace.EAST;
        };
    }

    private static boolean traits(BlockData d) {
        return d instanceof Ageable || d instanceof Levelled || d instanceof Slab || d instanceof Stairs || d instanceof Orientable || d instanceof Rotatable || d instanceof Directional || d instanceof Snow;
    }

    public static byte rawData(BlockData d) {
        int v = Legacy.dataOf(d.getMaterial()) & 0xFF;
        if (d instanceof Ageable x) {
            v |= x.getAge() & 15;
        } else if (d instanceof Levelled x) {
            v |= x.getLevel() & 15;
        } else if (d instanceof Snow x) {
            v |= (x.getLayers() - 1) & 7;
        } else if (d instanceof Slab x) {
            if (x.getType() == Slab.Type.TOP) {
                v |= 8;
            }
        } else if (d instanceof Stairs x) {
            int f = switch (x.getFacing()) {
                case EAST -> 0;
                case WEST -> 1;
                case SOUTH -> 2;
                default -> 3;
            };
            v |= f | (x.getHalf() == org.bukkit.block.data.Bisected.Half.TOP ? 4 : 0);
        } else if (d instanceof Orientable x) {
            v |= switch (x.getAxis()) {
                case X -> 4;
                case Z -> 8;
                default -> 0;
            };
        } else if (d instanceof Rotatable x) {
            v |= switch (x.getRotation()) {
                case SOUTH -> 0;
                case SOUTH_SOUTH_WEST -> 1;
                case SOUTH_WEST -> 2;
                case WEST_SOUTH_WEST -> 3;
                case WEST -> 4;
                case WEST_NORTH_WEST -> 5;
                case NORTH_WEST -> 6;
                case NORTH_NORTH_WEST -> 7;
                case NORTH -> 8;
                case NORTH_NORTH_EAST -> 9;
                case NORTH_EAST -> 10;
                case EAST_NORTH_EAST -> 11;
                case EAST -> 12;
                case EAST_SOUTH_EAST -> 13;
                case SOUTH_EAST -> 14;
                default -> 15;
            };
        } else if (d instanceof Directional x) {
            v |= d.getMaterial().name().contains("TORCH") ? dirTorch(x.getFacing()) : dirFull(x.getFacing());
        }
        return (byte) v;
    }

    public static BlockData withRaw(BlockData d, int raw) {
        BlockData out = d.clone();
        if (!traits(out)) {
            Material v = Legacy.fromLegacy(Legacy.toLegacy(d.getMaterial()), (byte) raw);
            if (v != null && v != Material.AIR && v.isBlock() && v != d.getMaterial()) {
                return v.createBlockData();
            }
            return out;
        }
        if (out instanceof Ageable x) {
            tryAge(x, raw & 15);
        } else if (out instanceof Levelled x) {
            tryLevel(x, raw & 15);
        } else if (out instanceof Snow x) {
            x.setLayers(Math.max(1, Math.min((raw & 7) + 1, 8)));
        } else if (out instanceof Slab x) {
            x.setType((raw & 8) != 0 ? Slab.Type.TOP : Slab.Type.BOTTOM);
        } else if (out instanceof Stairs x) {
            x.setFacing(switch (raw & 3) {
                case 0 -> BlockFace.EAST;
                case 1 -> BlockFace.WEST;
                case 2 -> BlockFace.SOUTH;
                default -> BlockFace.NORTH;
            });
            x.setHalf((raw & 4) != 0 ? org.bukkit.block.data.Bisected.Half.TOP : org.bukkit.block.data.Bisected.Half.BOTTOM);
        } else if (out instanceof Orientable x) {
            x.setAxis(switch (raw & 12) {
                case 4 -> org.bukkit.Axis.X;
                case 8 -> org.bukkit.Axis.Z;
                default -> org.bukkit.Axis.Y;
            });
        } else if (out instanceof Rotatable x) {
            BlockFace[] order = {BlockFace.SOUTH, BlockFace.SOUTH_SOUTH_WEST, BlockFace.SOUTH_WEST, BlockFace.WEST_SOUTH_WEST, BlockFace.WEST, BlockFace.WEST_NORTH_WEST, BlockFace.NORTH_WEST, BlockFace.NORTH_NORTH_WEST, BlockFace.NORTH, BlockFace.NORTH_NORTH_EAST, BlockFace.NORTH_EAST, BlockFace.EAST_NORTH_EAST, BlockFace.EAST, BlockFace.EAST_SOUTH_EAST, BlockFace.SOUTH_EAST, BlockFace.SOUTH_SOUTH_EAST};
            x.setRotation(order[raw & 15]);
        } else if (out instanceof Directional x) {
            BlockFace f = d.getMaterial().name().contains("TORCH") ? faceTorch(raw & 7) : faceFull(raw & 7);
            if (x.getFaces().contains(f)) {
                x.setFacing(f);
            }
        }
        return out;
    }

    public static MaterialData materialData(BlockData d) {
        Material legacy = Legacy.toLegacy(d.getMaterial());
        return legacy.getNewData(rawData(d));
    }

    public static BlockData fromMaterialData(MaterialData md) {
        Material nm = Legacy.fromLegacy(md);
        if (nm == null || nm == Material.AIR && md.getItemType() != Material.LEGACY_AIR || !nm.isBlock()) {
            throw new IllegalArgumentException("not a block: " + md);
        }
        BlockData bd = nm.createBlockData();
        return traits(bd) ? withRaw(bd, md.getData()) : bd;
    }

    public static org.bukkit.Fluid fluidOf(BlockData d) {
        if (d.getMaterial() == Material.WATER) {
            return org.bukkit.Fluid.WATER;
        }
        if (d.getMaterial() == Material.LAVA) {
            return org.bukkit.Fluid.LAVA;
        }
        if (d instanceof org.bukkit.block.data.Waterlogged w && w.isWaterlogged()) {
            return org.bukkit.Fluid.WATER;
        }
        return org.bukkit.Fluid.EMPTY;
    }

    public static io.papermc.paper.block.fluid.FluidData fluidData(World w, int x, int y, int z) {
        BlockData d = w.getBlockAt(x, y, z).getBlockData();
        org.bukkit.Fluid type = fluidOf(d);
        int level;
        if (type == org.bukkit.Fluid.EMPTY) {
            level = 0;
        } else if (d instanceof Levelled l && (d.getMaterial() == Material.WATER || d.getMaterial() == Material.LAVA)) {
            level = l.getLevel() == 0 || l.getLevel() >= 8 ? 8 : 8 - l.getLevel();
        } else {
            level = 8;
        }
        boolean source = type == org.bukkit.Fluid.WATER || type == org.bukkit.Fluid.LAVA;
        int lv = level;
        return (io.papermc.paper.block.fluid.FluidData) proxy(io.papermc.paper.block.fluid.FluidData.class, (p, m, args) -> switch (m.getName()) {
            case "getFluidType" -> type;
            case "getLevel" -> lv;
            case "isSource" -> source;
            case "clone" -> fluidData(w, x, y, z);
            case "computeHeight" -> type == org.bukkit.Fluid.EMPTY ? 0f : lv / 9f;
            case "computeFlowDirection" -> new org.bukkit.util.Vector(0, 0, 0);
            default -> dflt(m.getReturnType());
        });
    }

    static final class Detached {
        final Class<? extends Entity> type;
        final World world;
        Location loc;
        final UUID uuid = UUID.randomUUID();
        final List<Object[]> calls = new ArrayList<>();
        Entity real;
        String snbt;

        Detached(Class<? extends Entity> type, World world, Location loc) {
            this.type = type;
            this.world = world;
            this.loc = loc.clone();
        }
    }

    private static final Map<Object, Detached> DETACHED = java.util.Collections.synchronizedMap(new IdentityHashMap<>());

    @SuppressWarnings("unchecked")
    public static <T extends Entity> T create(World w, Location at, Class<T> type) {
        if (at == null || type == null) {
            throw new IllegalArgumentException("location and type are required");
        }
        EntityType et = Worlds.typeOf(type);
        if (et == null || et == EntityType.PLAYER || et == EntityType.UNKNOWN) {
            throw new IllegalArgumentException("Cannot spawn an entity for " + type.getName());
        }
        Detached d = new Detached(type, w, at);
        T proxy = (T) proxy(type, (p, m, args) -> detachedCall(d, et, p, m, args));
        DETACHED.put(proxy, d);
        return proxy;
    }

    public static Entity createFromSnbt(World w, Location at, String snbtWithId) {
        java.util.regex.Matcher mt = java.util.regex.Pattern.compile("id\\s*:\\s*[\"']?([a-z0-9_:./-]+)[\"']?").matcher(snbtWithId == null ? "" : snbtWithId);
        if (!mt.find()) {
            return null;
        }
        String id = mt.group(1);
        NamespacedKey key = NamespacedKey.fromString(id);
        EntityType et = key == null ? null : org.bukkit.Registry.ENTITY_TYPE.get(key);
        if (et == null || et == EntityType.PLAYER || et == EntityType.UNKNOWN || !et.isSpawnable()) {
            return null;
        }
        Class<? extends Entity> cls = et.getEntityClass();
        if (cls == null) {
            return null;
        }
        Entity e = create(w, at, cls);
        Detached d = DETACHED.get(e);
        d.snbt = snbtWithId.replaceFirst("id\\s*:\\s*[\"']?[a-z0-9_:./-]+[\"']?\\s*,?", "").replaceFirst("^\\{\\s*,", "{");
        return e;
    }

    private static Object detachedCall(Detached d, EntityType et, Object p, Method m, Object[] args) throws Throwable {
        String n = m.getName();
        if (d.real != null && !n.equals("spawnAt") && !n.equals("isInWorld")) {
            try {
                return m.invoke(d.real, args);
            } catch (java.lang.reflect.InvocationTargetException e) {
                throw e.getCause();
            }
        }
        switch (n) {
            case "getType":
                return et;
            case "getWorld":
                return d.world;
            case "getLocation":
                if (m.getParameterCount() == 1 && args[0] instanceof Location l) {
                    l.setWorld(d.loc.getWorld());
                    l.setX(d.loc.getX());
                    l.setY(d.loc.getY());
                    l.setZ(d.loc.getZ());
                    l.setYaw(d.loc.getYaw());
                    l.setPitch(d.loc.getPitch());
                    return l;
                }
                return d.loc.clone();
            case "getX":
                return d.loc.getX();
            case "getY":
                return d.loc.getY();
            case "getZ":
                return d.loc.getZ();
            case "getUniqueId":
                return d.uuid;
            case "isValid":
            case "isDead":
            case "isInWorld":
                return false;
            case "teleport":
                if (args.length > 0 && args[0] instanceof Location l) {
                    d.loc = l.clone();
                    return true;
                }
                return false;
            case "spawnAt":
                if (args[0] == null) {
                    throw new IllegalArgumentException("location");
                }
                d.loc = ((Location) args[0]).clone();
                CreatureSpawnEvent.SpawnReason reason = args.length > 1 && args[1] != null ? (CreatureSpawnEvent.SpawnReason) args[1] : CreatureSpawnEvent.SpawnReason.CUSTOM;
                Entity spawned = spawnDetached(p, d, reason);
                return spawned != null;
            default:
                break;
        }
        Class<?> rt = m.getReturnType();
        if (rt == void.class || n.startsWith("set") || n.startsWith("add") || n.startsWith("remove") || n.startsWith("put")) {
            d.calls.add(new Object[] {m, args});
        }
        return dflt(rt);
    }

    static Entity spawnDetached(Object proxy, Detached d, CreatureSpawnEvent.SpawnReason reason) {
        if (d.real != null) {
            throw new IllegalArgumentException("Entity has already been added to a world");
        }
        EntityType et = Worlds.typeOf(d.type);
        Entity real = Worlds.spawn(d.loc, et, reason, e -> {
            for (Object[] c : d.calls) {
                try {
                    ((Method) c[0]).invoke(e, (Object[]) c[1]);
                } catch (Exception ignored) {
                }
            }
        });
        if (real == null) {
            return null;
        }
        d.real = real;
        if (d.snbt != null && !d.snbt.isEmpty() && !d.snbt.equals("{}")) {
            Bukkit.dispatchCommand(Bukkit.getConsoleSender(), "data merge entity " + real.getUniqueId() + " " + d.snbt);
        }
        return real;
    }

    @SuppressWarnings("unchecked")
    public static <T extends Entity> T addEntity(World w, T entity) {
        if (entity == null) {
            throw new IllegalArgumentException("entity");
        }
        Detached d = DETACHED.get(entity);
        if (d == null || d.real != null) {
            throw new IllegalArgumentException("Entity has already been added to a world");
        }
        Entity real = spawnDetached(entity, d, CreatureSpawnEvent.SpawnReason.CUSTOM);
        return (T) real;
    }

    public static boolean spawnAtReal(Entity e, Location l, CreatureSpawnEvent.SpawnReason r) {
        throw new IllegalArgumentException("Entity has already been added to a world");
    }

    public static org.bukkit.generator.ChunkGenerator generator(World w) {
        return Worlds.Generators.of(w.getName());
    }

    public static org.bukkit.generator.BiomeProvider biomeProvider(World w) {
        return PluginGenerators.biomes(w.getName());
    }

    public static List<org.bukkit.generator.BlockPopulator> populators(World w) {
        org.bukkit.generator.ChunkGenerator g = generator(w);
        if (g == null) {
            return new ArrayList<>();
        }
        List<org.bukkit.generator.BlockPopulator> list = g.getDefaultPopulators(w);
        return list == null ? new ArrayList<>() : new ArrayList<>(list);
    }

    private static final Map<String, int[]> DISTANCES = new ConcurrentHashMap<>();

    public static int distance(World w, int which) {
        int[] v = DISTANCES.get(w.getName());
        if (v != null && v[which] > 0) {
            return v[which];
        }
        return which == 2 ? Natives.serverInt(3) : Natives.serverInt(2);
    }

    public static void setDistance(World w, int which, int value) {
        int lo = which == 2 ? 2 : 2;
        if (value < lo || value > 32) {
            throw new IllegalArgumentException("distance must be between 2 and 32");
        }
        DISTANCES.computeIfAbsent(w.getName(), k -> new int[3])[which] = value;
        for (org.bukkit.entity.Player pl : w.getPlayers()) {
            switch (which) {
                case 0 -> pl.setViewDistance(value);
                case 1 -> pl.setSendViewDistance(value);
                default -> pl.setSimulationDistance(value);
            }
        }
    }

    private static final Map<String, org.bukkit.boss.BossBar> RAID_BARS = new ConcurrentHashMap<>();

    private static org.bukkit.Raid raid(World w, String[] f) {
        int id = Integer.parseInt(f[1]);
        boolean started = f[2].equals("1");
        boolean over = f[3].equals("1");
        boolean victory = f[4].equals("1");
        boolean loss = f[5].equals("1");
        Location center = new Location(w, Integer.parseInt(f[6]), Integer.parseInt(f[7]), Integer.parseInt(f[8]));
        int spawned = Integer.parseInt(f[10]);
        int total = Integer.parseInt(f[11]);
        int omen = Integer.parseInt(f[14]);
        boolean stopped = f[16].equals("1");
        String dim = f[0];
        return (org.bukkit.Raid) proxy(org.bukkit.Raid.class, (p, m, args) -> switch (m.getName()) {
            case "isStarted" -> started;
            case "getActiveTicks" -> 0L;
            case "getBadOmenLevel" -> omen;
            case "getId" -> id;
            case "getLocation" -> center.clone();
            case "getSpawnedGroups" -> spawned;
            case "getTotalGroups", "getTotalWaves" -> total;
            case "getStatus" -> stopped ? org.bukkit.Raid.RaidStatus.STOPPED : victory ? org.bukkit.Raid.RaidStatus.VICTORY : loss ? org.bukkit.Raid.RaidStatus.LOSS : org.bukkit.Raid.RaidStatus.ONGOING;
            case "getHeroes" -> new HashSet<UUID>();
            case "getRaiders" -> raiders(w, dim, id);
            case "getTotalHealth" -> {
                float sum = 0;
                for (org.bukkit.entity.Raider r : raiders(w, dim, id)) {
                    sum += (float) r.getHealth();
                }
                yield sum;
            }
            case "getBossBar" -> RAID_BARS.computeIfAbsent(w.getName() + "#" + id, k -> Bukkit.createBossBar("Raid", org.bukkit.boss.BarColor.RED, org.bukkit.boss.BarStyle.SOLID));
            case "setBadOmenLevel", "setTotalWaves", "getPersistentDataContainer" -> throw new UnsupportedOperationException("Rzmc raids are driven by the native raid manager and expose no mutation or storage hook to plugins");
            default -> dflt(m.getReturnType());
        });
    }

    private static List<org.bukkit.entity.Raider> raiders(World w, String dim, int id) {
        String r = op("world.raid_members", w.getName(), id);
        List<org.bukkit.entity.Raider> out = new ArrayList<>();
        if (r == null || r.isEmpty()) {
            return out;
        }
        Set<Integer> ids = new HashSet<>();
        for (String s : r.split(",")) {
            ids.add(Integer.parseInt(s));
        }
        for (Entity e : w.getEntities()) {
            if (e instanceof org.bukkit.entity.Raider rd && ids.contains(e.getEntityId())) {
                out.add(rd);
            }
        }
        return out;
    }

    public static List<org.bukkit.Raid> raids(World w) {
        String r = op("world.raids", w.getName());
        List<org.bukkit.Raid> out = new ArrayList<>();
        if (r != null && !r.isEmpty()) {
            for (String row : r.split("\n")) {
                out.add(raid(w, row.split(";", -1)));
            }
        }
        return out;
    }

    public static org.bukkit.Raid raid(World w, int id) {
        for (org.bukkit.Raid r : raids(w)) {
            if (r.getId() == id) {
                return r;
            }
        }
        return null;
    }

    public static org.bukkit.Raid nearestRaid(World w, Location at, int radius) {
        org.bukkit.Raid best = null;
        double bd = Double.MAX_VALUE;
        for (org.bukkit.Raid r : raids(w)) {
            double d = r.getLocation().distanceSquared(at);
            if (d <= (double) radius * radius && d < bd) {
                bd = d;
                best = r;
            }
        }
        return best;
    }

    private static String poiName(Object type) {
        if (type instanceof org.bukkit.Keyed k) {
            return k.getKey().getKey();
        }
        return String.valueOf(type).toLowerCase(Locale.ROOT);
    }

    private static List<String[]> poiRows(Location at, int radius, io.papermc.paper.entity.poi.PoiType.Occupancy occ, Predicate<String> filter) {
        List<String[]> out = new ArrayList<>();
        String csv = "";
        String r = op("world.poi", at.getWorld().getName(), at.getBlockX(), at.getBlockY(), at.getBlockZ(), radius, occ == null ? "ANY" : String.valueOf(occ).toUpperCase(Locale.ROOT), csv);
        if (r == null || r.isEmpty()) {
            return out;
        }
        for (String row : r.split("\n")) {
            String[] f = row.split(";", -1);
            if (filter.test(f[0])) {
                out.add(f);
            }
        }
        return out;
    }

    public static Location nearestPoi(Location at, io.papermc.paper.entity.poi.PoiType type, int radius, io.papermc.paper.entity.poi.PoiType.Occupancy occ) {
        String want = poiName(type);
        List<String[]> rows = poiRows(at, radius, occ, want::equals);
        if (rows.isEmpty()) {
            return null;
        }
        String[] f = rows.get(0);
        return new Location(at.getWorld(), Integer.parseInt(f[1]), Integer.parseInt(f[2]), Integer.parseInt(f[3]));
    }

    public static List<io.papermc.paper.entity.poi.PoiSearchResult> allPoi(Location at, Predicate<io.papermc.paper.entity.poi.PoiType> pred, int radius, io.papermc.paper.entity.poi.PoiType.Occupancy occ) {
        List<io.papermc.paper.entity.poi.PoiSearchResult> out = new ArrayList<>();
        for (String[] f : poiRows(at, radius, occ, s -> true)) {
            io.papermc.paper.entity.poi.PoiType t = org.bukkit.Registry.POINT_OF_INTEREST_TYPE.get(NamespacedKey.minecraft(f[0]));
            if (t == null || !pred.test(t)) {
                continue;
            }
            Location l = new Location(at.getWorld(), Integer.parseInt(f[1]), Integer.parseInt(f[2]), Integer.parseInt(f[3]));
            int free = Integer.parseInt(f[4]);
            out.add((io.papermc.paper.entity.poi.PoiSearchResult) proxy(io.papermc.paper.entity.poi.PoiSearchResult.class, (p, m, args) -> switch (m.getName()) {
                case "location", "getLocation" -> l.clone();
                case "poiType", "getPoiType", "type" -> t;
                case "freeTickets", "getFreeTickets" -> free;
                default -> dflt(m.getReturnType());
            }));
        }
        return out;
    }

    public static org.bukkit.util.BiomeSearchResult nearestBiome(Location at, int radius, int h, int v, org.bukkit.block.Biome[] biomes) {
        StringBuilder csv = new StringBuilder();
        for (org.bukkit.block.Biome b : biomes) {
            if (csv.length() > 0) {
                csv.append(',');
            }
            csv.append(b.getKey().getKey());
        }
        String r = op("world.biome_search", at.getWorld().getName(), at.getBlockX(), at.getBlockY(), at.getBlockZ(), radius, h, v, csv);
        if (r == null || r.isEmpty()) {
            return null;
        }
        String[] f = r.split(";");
        Location l = new Location(at.getWorld(), Integer.parseInt(f[0]), Integer.parseInt(f[1]), Integer.parseInt(f[2]));
        org.bukkit.block.Biome biome = org.bukkit.Registry.BIOME.get(NamespacedKey.minecraft(f[3]));
        return (org.bukkit.util.BiomeSearchResult) proxy(org.bukkit.util.BiomeSearchResult.class, (p, m, args) -> switch (m.getName()) {
            case "getBiome" -> biome;
            case "getLocation" -> l.clone();
            default -> dflt(m.getReturnType());
        });
    }

    private static final Map<String, org.bukkit.boss.BossBar> BARS = new ConcurrentHashMap<>();

    private static String[] battleState(World w) {
        String r = op("dragon.state", w.getName());
        return r == null || r.isEmpty() ? null : r.split("\t", -1);
    }

    private static List<org.bukkit.entity.EnderCrystal> crystals(World w, String kind) {
        List<org.bukkit.entity.EnderCrystal> out = new ArrayList<>();
        String r = op("dragon.crystals", w.getName(), kind);
        if (r != null && !r.isEmpty()) {
            for (String u : r.split(",")) {
                Entity e = Rzmc.anyEntity(java.util.UUID.fromString(u));
                if (e instanceof org.bukkit.entity.EnderCrystal c) {
                    out.add(c);
                }
            }
        }
        return out;
    }

    public static org.bukkit.boss.DragonBattle dragonBattle(World w) {
        if (w.getEnvironment() != World.Environment.THE_END) {
            return null;
        }
        final org.bukkit.boss.BossBar bar = BARS.computeIfAbsent(w.getName(), k -> Bukkit.createBossBar("Ender Dragon", org.bukkit.boss.BarColor.PINK, org.bukkit.boss.BarStyle.SOLID));
        return (org.bukkit.boss.DragonBattle) proxy(org.bukkit.boss.DragonBattle.class, (p, m, args) -> switch (m.getName()) {
            case "getEnderDragon" -> {
                String[] st = battleState(w);
                yield st == null || st[4].isEmpty() ? null : Rzmc.anyEntity(java.util.UUID.fromString(st[4]));
            }
            case "getBossBar" -> {
                String[] st = battleState(w);
                if (st != null && !st[4].isEmpty()) {
                    Entity e = Rzmc.anyEntity(java.util.UUID.fromString(st[4]));
                    if (e instanceof org.bukkit.entity.EnderDragon dr) {
                        bar.setProgress(Math.max(0, Math.min(1, dr.getHealth() / dr.getAttribute(org.bukkit.attribute.Attribute.MAX_HEALTH).getValue())));
                    }
                }
                yield bar;
            }
            case "getEndPortalLocation" -> {
                String[] st = battleState(w);
                if (st == null || st[1].isEmpty()) {
                    yield null;
                }
                String[] c = st[1].split(",");
                yield new Location(w, Integer.parseInt(c[0]), Integer.parseInt(c[1]), Integer.parseInt(c[2]));
            }
            case "generateEndPortal" -> "z1".equals(op("dragon.generate_portal", w.getName(), (Boolean) args[0] ? "1" : "0"));
            case "hasBeenPreviouslyKilled" -> {
                String[] st = battleState(w);
                yield st != null && st[0].equals("1");
            }
            case "setPreviouslyKilled" -> {
                op("dragon.set_killed", w.getName(), (Boolean) args[0] ? "1" : "0");
                yield null;
            }
            case "initiateRespawn" -> {
                boolean ok = "z1".equals(op("dragon.initiate_respawn", w.getName()));
                yield m.getReturnType() == void.class ? null : (Object) ok;
            }
            case "getRespawnPhase" -> {
                String[] st = battleState(w);
                yield org.bukkit.boss.DragonBattle.RespawnPhase.valueOf(st == null ? "NONE" : st[3]);
            }
            case "setRespawnPhase" -> "z1".equals(op("dragon.set_respawn_phase", w.getName(), ((Enum<?>) args[0]).name()));
            case "resetCrystals" -> {
                op("dragon.reset_crystals", w.getName());
                yield null;
            }
            case "getGatewayCount" -> {
                String[] st = battleState(w);
                yield st == null ? 0 : Integer.parseInt(st[2]);
            }
            case "spawnNewGateway" -> {
                if (args != null && args.length == 1) {
                    io.papermc.paper.math.Position pos = (io.papermc.paper.math.Position) args[0];
                    op("dragon.spawn_gateway", w.getName(), Integer.toString(pos.blockX()), Integer.toString(pos.blockY()), Integer.toString(pos.blockZ()));
                    yield null;
                }
                yield "z1".equals(op("dragon.spawn_gateway", w.getName()));
            }
            case "getHealingCrystals" -> crystals(w, "healing");
            case "getRespawnCrystals" -> crystals(w, "respawn");
            default -> dflt(m.getReturnType());
        });
    }

    private static final Map<Integer, org.bukkit.map.MapView> MAPS = new ConcurrentHashMap<>();

    public static org.bukkit.map.MapView createMap(World w) {
        if (w == null) {
            throw new IllegalArgumentException("world");
        }
        String r = op("map.create", w.getName());
        if (r == null || r.isEmpty()) {
            return null;
        }
        return mapView(Integer.parseInt(r));
    }

    public static org.bukkit.map.MapView getMap(int id) {
        String r = op("map.get", id);
        if (r == null || r.isEmpty()) {
            return null;
        }
        return mapView(id);
    }

    private static org.bukkit.map.MapView mapView(int id) {
        return MAPS.computeIfAbsent(id, k -> {
            List<org.bukkit.map.MapRenderer> renderers = new ArrayList<>();
            return (org.bukkit.map.MapView) proxy(org.bukkit.map.MapView.class, (p, m, args) -> {
                String[] f = op("map.get", id).split(";", -1);
                switch (m.getName()) {
                    case "getId":
                        return id;
                    case "isVirtual":
                        return false;
                    case "getScale":
                        return org.bukkit.map.MapView.Scale.values()[Math.min(4, Integer.parseInt(f[0]))];
                    case "setScale":
                        op("map.set", id, "scale", ((org.bukkit.map.MapView.Scale) args[0]).ordinal());
                        return null;
                    case "getCenterX":
                        return Integer.parseInt(f[1]);
                    case "getCenterZ":
                        return Integer.parseInt(f[2]);
                    case "setCenterX":
                        op("map.set", id, "cx", args[0]);
                        return null;
                    case "setCenterZ":
                        op("map.set", id, "cz", args[0]);
                        return null;
                    case "getWorld":
                        for (World w : Bukkit.getWorlds()) {
                            if (f[3].equals(dimKey(w))) {
                                return w;
                            }
                        }
                        return Bukkit.getWorlds().get(0);
                    case "setWorld":
                        return null;
                    case "isTrackingPosition":
                        return f[4].equals("1");
                    case "setTrackingPosition":
                        op("map.set", id, "tracking", (Boolean) args[0] ? 1 : 0);
                        return null;
                    case "isUnlimitedTracking":
                        return f[5].equals("1");
                    case "setUnlimitedTracking":
                        op("map.set", id, "unlimited", (Boolean) args[0] ? 1 : 0);
                        return null;
                    case "isLocked":
                        return f[6].equals("1");
                    case "setLocked":
                        op("map.set", id, "locked", (Boolean) args[0] ? 1 : 0);
                        return null;
                    case "getRenderers":
                        return new ArrayList<>(renderers);
                    case "addRenderer":
                        renderers.add((org.bukkit.map.MapRenderer) args[0]);
                        return null;
                    case "removeRenderer":
                        return renderers.remove(args[0]);
                    default:
                        return dflt(m.getReturnType());
                }
            });
        });
    }

    private static String dimKey(World w) {
        return switch (w.getEnvironment()) {
            case NETHER -> "minecraft:the_nether";
            case THE_END -> "minecraft:the_end";
            default -> "minecraft:overworld";
        };
    }

    public static org.bukkit.inventory.Recipe craftingRecipe(org.bukkit.inventory.ItemStack[] matrix, World w) {
        if (matrix == null || matrix.length != 4 && matrix.length != 9) {
            throw new IllegalArgumentException("Crafting matrix must have 4 or 9 slots");
        }
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < matrix.length; i++) {
            if (i > 0) {
                sb.append(',');
            }
            org.bukkit.inventory.ItemStack s = matrix[i];
            if (s == null || s.getType().isAir()) {
                sb.append("\"\"");
            } else {
                sb.append(new com.google.gson.JsonPrimitive(ItemCodec.itemJson(s)).toString());
            }
        }
        sb.append(']');
        String r = op("server.crafting_match", sb.toString());
        if (r == null || r.isEmpty()) {
            return null;
        }
        int nl = r.indexOf('\n');
        String id = r.substring(0, nl);
        NamespacedKey key = NamespacedKey.fromString(id);
        org.bukkit.inventory.Recipe known = key == null ? null : RecipeStore.get(key);
        if (known != null) {
            return known;
        }
        org.bukkit.inventory.ItemStack result = ItemCodec.fromJson(r.substring(nl + 1));
        return new org.bukkit.inventory.ShapelessRecipe(key, result);
    }

    public static void allowPausing(org.bukkit.plugin.Plugin plugin, boolean value) {
        if (plugin == null) {
            throw new IllegalArgumentException("plugin");
        }
        op("server.pause_veto", plugin.getName(), value);
    }

    public static org.bukkit.packs.ResourcePack serverResourcePack() {
        String url = Bukkit.getServer().getResourcePack();
        if (url == null || url.isEmpty()) {
            return null;
        }
        String hash = Bukkit.getServer().getResourcePackHash();
        String prompt = Bukkit.getServer().getResourcePackPrompt();
        boolean required = Bukkit.getServer().isResourcePackRequired();
        UUID id = UUID.nameUUIDFromBytes(url.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        return (org.bukkit.packs.ResourcePack) proxy(org.bukkit.packs.ResourcePack.class, (p, m, args) -> switch (m.getName()) {
            case "getId" -> id;
            case "getUrl" -> url;
            case "getHash" -> hash == null || hash.isEmpty() ? null : hash;
            case "getPrompt" -> prompt == null || prompt.isEmpty() ? null : prompt;
            case "isRequired" -> required;
            default -> dflt(m.getReturnType());
        });
    }

    public static io.papermc.paper.configuration.ServerConfiguration serverConfig() {
        String[] cfg = op("server.proxy").split(";");
        boolean proxy = cfg[0].equals("1");
        boolean online = cfg[1].equals("1");
        return (io.papermc.paper.configuration.ServerConfiguration) proxy(io.papermc.paper.configuration.ServerConfiguration.class, (p, m, args) -> switch (m.getName()) {
            case "isProxyEnabled" -> proxy;
            case "isProxyOnlineMode" -> online;
            default -> dflt(m.getReturnType());
        });
    }

    @SuppressWarnings("removal")
    public static org.bukkit.potion.PotionBrewer potionBrewer() {
        return (org.bukkit.potion.PotionBrewer) proxy(org.bukkit.potion.PotionBrewer.class, (p, m, args) -> switch (m.getName()) {
            case "createEffect" -> new org.bukkit.potion.PotionEffect((org.bukkit.potion.PotionEffectType) args[0], (int) args[1], (int) args[2]);
            case "getEffects" -> {
                org.bukkit.potion.PotionType t = (org.bukkit.potion.PotionType) args[0];
                yield new ArrayList<>(t.getPotionEffects());
            }
            case "getEffectsFromDamage" -> new ArrayList<org.bukkit.potion.PotionEffect>();
            case "addPotionMix", "removePotionMix", "resetPotionMixes" -> throw new UnsupportedOperationException("Rzmc brewing stands use the data-driven potion recipes; custom PotionMix registration is not supported");
            default -> dflt(m.getReturnType());
        });
    }

    public static com.destroystokyo.paper.entity.ai.MobGoals mobGoals() {
        return (com.destroystokyo.paper.entity.ai.MobGoals) proxy(com.destroystokyo.paper.entity.ai.MobGoals.class, (p, m, args) -> switch (m.getName()) {
            case "addGoal", "removeGoal", "removeAllGoals", "removeGoals" -> null;
            case "hasGoal" -> false;
            case "getGoal", "getAllGoals", "getAllGoalsWithout", "getRunningGoals", "getRunningGoalsWithout" -> m.getReturnType() == java.util.Collection.class ? new ArrayList<>() : null;
            default -> dflt(m.getReturnType());
        });
    }

    public static org.bukkit.entity.EntityFactory entityFactory() {
        return (org.bukkit.entity.EntityFactory) proxy(org.bukkit.entity.EntityFactory.class, (p, m, args) -> switch (m.getName()) {
            case "createEntitySnapshot" -> snapshot((String) args[0]);
            default -> dflt(m.getReturnType());
        });
    }

    public static org.bukkit.entity.EntitySnapshot snapshot(String input) {
        if (input == null) {
            throw new IllegalArgumentException("input");
        }
        java.util.regex.Matcher mt = java.util.regex.Pattern.compile("id\\s*:\\s*[\"']?([a-z0-9_:./-]+)[\"']?").matcher(input);
        NamespacedKey key = mt.find() ? NamespacedKey.fromString(mt.group(1)) : null;
        EntityType et = key == null ? null : org.bukkit.Registry.ENTITY_TYPE.get(key);
        if (et == null || et == EntityType.PLAYER || et == EntityType.UNKNOWN || !et.isSpawnable()) {
            throw new IllegalArgumentException("Invalid or unsupported entity snapshot: " + input);
        }
        EntityType type = et;
        return (org.bukkit.entity.EntitySnapshot) proxy(org.bukkit.entity.EntitySnapshot.class, (p, m, args) -> switch (m.getName()) {
            case "getEntityType" -> type;
            case "getAsString" -> input;
            case "createEntity" -> {
                if (args[0] instanceof World w) {
                    yield createFromSnbt(w, new Location(w, 0, 0, 0), input);
                }
                Location l = (Location) args[0];
                Entity e = createFromSnbt(l.getWorld(), l, input);
                yield e == null ? null : addEntity(l.getWorld(), e);
            }
            default -> dflt(m.getReturnType());
        });
    }

    public static io.papermc.paper.datapack.DatapackManager datapackManager() {
        File dir = new File(Bukkit.getWorlds().get(0).getWorldFolder(), "datapacks");
        return (io.papermc.paper.datapack.DatapackManager) proxy(io.papermc.paper.datapack.DatapackManager.class, (p, m, args) -> switch (m.getName()) {
            case "getPacks", "getEnabledPacks" -> packs(dir);
            case "getPack" -> {
                io.papermc.paper.datapack.Datapack found = null;
                for (io.papermc.paper.datapack.Datapack d : packs(dir)) {
                    if (d.getName().equals(args[0])) {
                        found = d;
                    }
                }
                yield found;
            }
            case "refreshPacks" -> {
                Bukkit.reloadData();
                yield null;
            }
            default -> dflt(m.getReturnType());
        });
    }

    private static List<io.papermc.paper.datapack.Datapack> packs(File dir) {
        List<io.papermc.paper.datapack.Datapack> out = new ArrayList<>();
        out.add(pack("vanilla", "vanilla", "The default data for Minecraft", true, "BUILT_IN"));
        File[] files = dir.listFiles();
        if (files != null) {
            java.util.Arrays.sort(files);
            for (File f : files) {
                if (f.isDirectory() && new File(f, "pack.mcmeta").isFile() || f.isFile() && f.getName().endsWith(".zip")) {
                    String n = f.getName();
                    out.add(pack("file/" + n, n, "", false, "WORLD"));
                }
            }
        }
        return out;
    }

    private static io.papermc.paper.datapack.Datapack pack(String name, String title, String desc, boolean required, String source) {
        return (io.papermc.paper.datapack.Datapack) proxy(io.papermc.paper.datapack.Datapack.class, (p, m, args) -> switch (m.getName()) {
            case "getName" -> name;
            case "getTitle" -> net.kyori.adventure.text.Component.text(title);
            case "getDescription" -> net.kyori.adventure.text.Component.text(desc);
            case "isRequired" -> required;
            case "isEnabled" -> true;
            case "getSource" -> datapackSource(source);
            default -> dflt(m.getReturnType());
        });
    }

    public static org.bukkit.structure.StructureManager structureManager() {
        File root = new File(Bukkit.getWorlds().get(0).getWorldFolder(), "generated");
        return (org.bukkit.structure.StructureManager) proxy(org.bukkit.structure.StructureManager.class, (p, m, args) -> switch (m.getName()) {
            case "getStructures" -> new HashMap<NamespacedKey, org.bukkit.structure.Structure>();
            case "getStructure" -> null;
            case "getStructureFile" -> new File(root, ((NamespacedKey) args[0]).getNamespace() + "/structures/" + ((NamespacedKey) args[0]).getKey() + ".nbt");
            case "deleteStructure" -> {
                File f = new File(root, ((NamespacedKey) args[0]).getNamespace() + "/structures/" + ((NamespacedKey) args[0]).getKey() + ".nbt");
                yield f.delete();
            }
            case "loadStructure", "registerStructure", "unregisterStructure", "saveStructure", "createStructure", "copy" -> throw new UnsupportedOperationException("Rzmc does not implement the Structure API (template placement runs inside the world generator)");
            default -> dflt(m.getReturnType());
        });
    }

    private static io.papermc.paper.datapack.DatapackSource datapackSource(String name) {
        try {
            return (io.papermc.paper.datapack.DatapackSource) io.papermc.paper.datapack.DatapackSource.class.getField(name).get(null);
        } catch (ReflectiveOperationException e) {
            return null;
        }
    }

    private static void tryAge(Ageable x, int v) {
        for (int a = v; a >= 0; a--) {
            try {
                x.setAge(a);
                return;
            } catch (IllegalArgumentException ignored) {
            }
        }
    }

    private static void tryLevel(Levelled x, int v) {
        for (int a = v; a >= 0; a--) {
            try {
                x.setLevel(a);
                return;
            } catch (IllegalArgumentException ignored) {
            }
        }
    }
}
