package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import java.util.function.Consumer;
import java.util.function.Predicate;
import org.bukkit.Location;
import org.bukkit.World;
import org.bukkit.WorldCreator;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Player;
import org.bukkit.event.entity.CreatureSpawnEvent;
import org.bukkit.util.BoundingBox;

public final class Worlds {
    private Worlds() {
    }

    public static List<Entity> entities(String world) {
        String r = Ops.call("world.entities", world);
        List<Entity> out = new ArrayList<>();
        if (r == null || r.isEmpty()) {
            return out;
        }
        for (String s : r.split(",")) {
            if (!s.isBlank()) {
                out.add(Rzmc.anyEntity(UUID.fromString(s.trim())));
            }
        }
        return out;
    }

    public static List<LivingEntity> livingEntities(String world) {
        List<LivingEntity> out = new ArrayList<>();
        for (Entity e : entities(world)) {
            if (e instanceof LivingEntity l) {
                out.add(l);
            }
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    public static <T extends Entity> Collection<T> byClass(String world, Class<T> type) {
        List<T> out = new ArrayList<>();
        for (Entity e : entities(world)) {
            if (type.isInstance(e)) {
                out.add((T) e);
            }
        }
        return out;
    }

    public static Collection<Entity> nearby(String world, BoundingBox box, Predicate<? super Entity> filter) {
        List<Entity> out = new ArrayList<>();
        for (Entity e : entities(world)) {
            Location l = e.getLocation();
            if (box.contains(l.getX(), l.getY(), l.getZ()) && (filter == null || filter.test(e))) {
                out.add(e);
            }
        }
        return out;
    }

    public static Collection<Entity> nearby(String world, Location c, double x, double y, double z, Predicate<? super Entity> filter) {
        return nearby(world, new BoundingBox(c.getX() - x, c.getY() - y, c.getZ() - z, c.getX() + x, c.getY() + y, c.getZ() + z), filter);
    }

    public static Entity spawn(Location l, EntityType type, CreatureSpawnEvent.SpawnReason reason, Consumer<? super Entity> pre) {
        String id = Ops.call("world.spawn", l.getWorld().getName(), "minecraft:" + type.name().toLowerCase(Locale.ROOT), Double.toString(l.getX()), Double.toString(l.getY()), Double.toString(l.getZ()), Float.toString(l.getYaw()), Float.toString(l.getPitch()), reason.name());
        if (id == null || id.isEmpty()) {
            throw new IllegalArgumentException("Cannot spawn entity " + type + " at " + l);
        }
        Entity e = Rzmc.anyEntity(UUID.fromString(id));
        if (pre != null) {
            pre.accept(e);
        }
        return e;
    }

    public static EntityType typeOf(Class<? extends Entity> c) {
        for (EntityType t : EntityType.values()) {
            if (t != EntityType.UNKNOWN && t.getEntityClass() == c) {
                return t;
            }
        }
        for (EntityType t : EntityType.values()) {
            if (t != EntityType.UNKNOWN && t.getEntityClass() != null && c.isAssignableFrom(t.getEntityClass())) {
                return t;
            }
        }
        throw new IllegalArgumentException("Cannot spawn an entity for " + c.getName());
    }

    public static World create(WorldCreator c) {
        String name = c.name();
        for (String w : Natives.worldNames()) {
            if (w.equals(name)) {
                return Rzmc.world(name);
            }
        }
        PluginGenerators.register(name, c.environment(), c.seed(), c.generator(), c.biomeProvider());
        String r = Ops.call("world.create", name, c.environment().name(), Long.toString(c.seed()), c.type().name(), Boolean.toString(c.generateStructures()), Boolean.toString(c.hardcore()), c.generatorSettings(), c.generator() == null ? "" : c.generator().getClass().getName(), c.biomeProvider() == null ? "" : c.biomeProvider().getClass().getName(), c.key() == null ? "" : c.key().toString());
        if (r == null || r.isEmpty() || r.equals("false")) {
            return null;
        }
        if (c.generator() != null) {
            Generators.register(name, c.generator());
        }
        World world = Rzmc.world(r);
        Rzmc.pluginManager().callEvent(new org.bukkit.event.world.WorldLoadEvent(world));
        return world;
    }

    public static boolean unload(String name, boolean save) {
        if (Natives.worldNames().length > 0 && name.equals(Natives.serverString(6))) {
            return false;
        }
        if (!java.util.List.of(Natives.worldNames()).contains(name)) {
            return false;
        }
        org.bukkit.event.world.WorldUnloadEvent event = new org.bukkit.event.world.WorldUnloadEvent(Rzmc.world(name));
        Rzmc.pluginManager().callEvent(event);
        if (event.isCancelled()) {
            return false;
        }
        boolean ok = Ops.flag("world.unload", name, Boolean.toString(save));
        if (ok) {
            Rzmc.forgetWorld(name);
        }
        return ok;
    }

    public static final class Generators {
        private static final java.util.Map<String, org.bukkit.generator.ChunkGenerator> MAP = new java.util.concurrent.ConcurrentHashMap<>();

        private Generators() {
        }

        static void register(String world, org.bukkit.generator.ChunkGenerator g) {
            MAP.put(world, g);
        }

        public static org.bukkit.generator.ChunkGenerator of(String world) {
            return MAP.get(world);
        }
    }

    static boolean isPlayer(Entity e) {
        return e instanceof Player;
    }
}
