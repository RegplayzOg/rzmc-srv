package dev.rzmc.bridge;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.net.InetSocketAddress;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Date;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;
import net.kyori.adventure.key.Key;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.gson.GsonComponentSerializer;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;
import org.bukkit.Bukkit;
import org.bukkit.DyeColor;
import org.bukkit.Location;
import org.bukkit.NamespacedKey;
import org.bukkit.World;
import org.bukkit.entity.Axolotl;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Player;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.inventory.ItemStack;

public final class Ops36 {
    private Ops36() {
    }

    private static final GsonComponentSerializer GSON = GsonComponentSerializer.gson();

    private static String id(Entity e) {
        return e.getUniqueId().toString();
    }

    private static String op(String name, String... args) {
        return Natives.op(name, args);
    }

    private static final Map<UUID, Map<Key, Predicate<Entity>>> ALLIED = new ConcurrentHashMap<>();

    public static Map<Key, Predicate<Entity>> rules(UUID id) {
        Map<Key, Predicate<Entity>> m = ALLIED.get(id);
        return m == null ? Collections.emptyMap() : Collections.unmodifiableMap(m);
    }

    public static void addRule(UUID id, Key key, Predicate<Entity> p) {
        if (key == null || p == null) {
            throw new NullPointerException("key and predicate must not be null");
        }
        ALLIED.computeIfAbsent(id, k -> new ConcurrentHashMap<>()).put(key, p);
    }

    public static void removeRule(UUID id, Key key) {
        Map<Key, Predicate<Entity>> m = ALLIED.get(id);
        if (m != null) {
            m.remove(key);
        }
    }

    public static void removeRule(UUID id, net.kyori.adventure.key.Namespaced key) {
        if (key instanceof Key k) {
            removeRule(id, k);
        }
    }

    public static boolean allied(UUID id, Entity other, boolean base) {
        if (base) {
            return true;
        }
        Map<Key, Predicate<Entity>> m = ALLIED.get(id);
        if (m != null) {
            for (Predicate<Entity> p : m.values()) {
                if (p.test(other)) {
                    return true;
                }
            }
        }
        return false;
    }

    private record Override(int count, EntityDamageEvent event) {
    }

    private static final Map<UUID, Override> OVERRIDE = new ConcurrentHashMap<>();

    private static long gameNow;

    private static String[] log(UUID id) {
        String raw = op("entity.damage_log", id.toString());
        if (raw == null || raw.isEmpty()) {
            return new String[0];
        }
        String[] lines = raw.split("\n");
        gameNow = Long.parseLong(lines[0]);
        return java.util.Arrays.copyOfRange(lines, 1, lines.length);
    }

    private static Entity entity(UUID id) {
        Entity e = Bukkit.getEntity(id);
        return e != null ? e : Ents.of(id);
    }

    private static EntityDamageEvent build(Entity self, String row) {
        String[] f = row.split("\t", -1);
        EntityDamageEvent.DamageCause[] causes = EntityDamageEvent.DamageCause.values();
        EntityDamageEvent.DamageCause cause = causes[Math.min(Integer.parseInt(f[0]), causes.length - 1)];
        double damage = Double.parseDouble(f[1]);
        if (!f[2].isEmpty()) {
            return new EntityDamageByEntityEvent(entity(UUID.fromString(f[2])), self, cause, damage);
        }
        return new EntityDamageEvent(self, cause, damage);
    }

    public static EntityDamageEvent lastDamage(Entity self) {
        UUID id = self.getUniqueId();
        String[] rows = log(id);
        Override o = OVERRIDE.get(id);
        if (o != null) {
            if (o.count() == rows.length) {
                return o.event();
            }
            OVERRIDE.remove(id);
        }
        return rows.length == 0 ? null : build(self, rows[rows.length - 1]);
    }

    public static void setLastDamage(Entity self, EntityDamageEvent event) {
        OVERRIDE.put(self.getUniqueId(), new Override(log(self.getUniqueId()).length, event));
    }

    public static boolean invulnerableTo(Entity self, org.bukkit.damage.DamageSource source) {
        if (source == null) {
            throw new NullPointerException("source");
        }
        return "z1".equals(op("entity.invulnerable_to", id(self), source.getDamageType().getKey().toString()));
    }

    private static Object coerce(Class<?> rt, double v) {
        if (rt == float.class) {
            return (float) v;
        }
        if (rt == int.class) {
            return (int) v;
        }
        if (rt == long.class) {
            return (long) v;
        }
        return v;
    }

    private static Object proxy(Class<?> type, InvocationHandler h) {
        return Proxy.newProxyInstance(Ops36.class.getClassLoader(), new Class<?>[] {type}, (p, m, a) -> {
            if (m.getDeclaringClass() == Object.class) {
                return switch (m.getName()) {
                    case "hashCode" -> System.identityHashCode(p);
                    case "equals" -> p == a[0];
                    default -> type.getSimpleName() + "@" + Integer.toHexString(System.identityHashCode(p));
                };
            }
            return h.invoke(p, m, a);
        });
    }

    private static final Map<UUID, Long> COMBAT_RESET = new ConcurrentHashMap<>();

    public static io.papermc.paper.world.damagesource.CombatTracker combatTracker(LivingEntity self) {
        final List<io.papermc.paper.world.damagesource.CombatEntry> injected = new ArrayList<>();
        return (io.papermc.paper.world.damagesource.CombatTracker) proxy(io.papermc.paper.world.damagesource.CombatTracker.class, (p, m, a) -> {
            List<String[]> rows = new ArrayList<>();
            long reset = COMBAT_RESET.getOrDefault(self.getUniqueId(), -1L);
            String[] raw = log(self.getUniqueId());
            long now = gameNow;
            for (String r : raw) {
                String[] f = r.split("\t", -1);
                if (Long.parseLong(f[4]) > reset) {
                    rows.add(f);
                }
            }
            boolean inCombat = false;
            boolean taking = false;
            long last = 0;
            long start = 0;
            long end = 0;
            List<String[]> live = new ArrayList<>();
            for (String[] f : rows) {
                long t = Long.parseLong(f[4]);
                if (taking && t - last > (inCombat ? 300 : 100)) {
                    end = last + (inCombat ? 300 : 100);
                    taking = false;
                    inCombat = false;
                    live.clear();
                }
                live.add(f);
                last = t;
                taking = true;
                if (!f[2].isEmpty() && !inCombat && self.getHealth() > 0) {
                    inCombat = true;
                    start = t;
                    end = t;
                }
            }
            if (taking && (self.isDead() || now - last > (inCombat ? 300 : 100))) {
                end = now;
                taking = false;
                inCombat = false;
                live.clear();
            }
            switch (m.getName()) {
                case "getEntity":
                    return self;
                case "getCombatEntries": {
                    List<Object> out = new ArrayList<>();
                    for (String[] f : live) {
                        out.add(entry(self, f));
                    }
                    out.addAll(injected);
                    return out;
                }
                case "setCombatEntries":
                    injected.clear();
                    return null;
                case "addCombatEntry":
                    injected.add((io.papermc.paper.world.damagesource.CombatEntry) a[0]);
                    return null;
                case "isInCombat":
                    return inCombat;
                case "isTakingDamage":
                    return taking;
                case "getCombatDuration":
                    return (int) Math.max(0, (inCombat ? now : end) - start);
                case "getLastDamageTime":
                    return rows.isEmpty() ? 0 : (int) Math.max(0, now - last);
                case "resetCombatState":
                    COMBAT_RESET.put(self.getUniqueId(), now);
                    injected.clear();
                    return null;
                case "computeMostSignificantFall": {
                    String[] best = null;
                    for (String[] f : live) {
                        if (f[3].equals("minecraft:fall") && (best == null || Double.parseDouble(f[1]) > Double.parseDouble(best[1]))) {
                            best = f;
                        }
                    }
                    return best == null ? null : entry(self, best);
                }
                case "calculateFallLocationType":
                    return null;
                case "getDeathMessage": {
                    if (live.isEmpty()) {
                        return Component.translatable("death.attack.generic", self.name());
                    }
                    String[] f = live.get(live.size() - 1);
                    String k = "death.attack." + f[3].substring(f[3].indexOf(':') + 1);
                    if (!f[2].isEmpty()) {
                        return Component.translatable(k + ".player", self.name(), entity(UUID.fromString(f[2])).name());
                    }
                    return Component.translatable(k, self.name());
                }
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    private static Object entry(LivingEntity self, String[] f) {
        EntityDamageEvent ev = build(self, String.join("\t", f));
        return proxy(io.papermc.paper.world.damagesource.CombatEntry.class, (p, m, a) -> switch (m.getName()) {
            case "getDamageSource" -> ev.getDamageSource();
            case "getDamage" -> coerce(m.getReturnType(), ev.getDamage());
            case "getFallDistance" -> coerce(m.getReturnType(), 0);
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    @SuppressWarnings("unchecked")
    public static <T> T getMemory(LivingEntity self, org.bukkit.entity.memory.MemoryKey<T> key) {
        String r = op("entity.memory", id(self), "get", key.getKey().getKey());
        if (r == null || r.isEmpty() || r.charAt(0) == 'n' || r.charAt(0) == 'x') {
            return null;
        }
        String b = r.substring(1);
        switch (r.charAt(0)) {
            case 'z':
                return (T) Boolean.valueOf(b.equals("1"));
            case 'l':
                return (T) Long.valueOf(Long.parseLong(b));
            case 'U':
                return (T) UUID.fromString(b);
            case 'L': {
                String[] p = b.split("\\|");
                return (T) new Location(self.getWorld(), Integer.parseInt(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]));
            }
            default:
                return null;
        }
    }

    public static <T> void setMemory(LivingEntity self, org.bukkit.entity.memory.MemoryKey<T> key, T value) {
        String v;
        if (value == null) {
            v = "n";
        } else if (value instanceof Boolean z) {
            v = z ? "z1" : "z0";
        } else if (value instanceof Number n) {
            v = "l" + n.longValue();
        } else if (value instanceof UUID u) {
            v = "U" + u;
        } else if (value instanceof Location l) {
            v = "L" + l.getBlockX() + "|" + l.getBlockY() + "|" + l.getBlockZ();
        } else {
            throw new IllegalArgumentException("unsupported memory value " + value.getClass().getName());
        }
        op("entity.memory", id(self), "set", key.getKey().getKey(), v);
    }

    private static final Map<String, String> VARIANTS = Map.ofEntries(
        Map.entry("minecraft:cat_variant", "CAT_VARIANT"),
        Map.entry("minecraft:wolf_variant", "WOLF_VARIANT"),
        Map.entry("minecraft:frog_variant", "FROG_VARIANT"),
        Map.entry("minecraft:painting_variant", "PAINTING_VARIANT"),
        Map.entry("minecraft:pig_variant", "PIG_VARIANT"),
        Map.entry("minecraft:cow_variant", "COW_VARIANT"),
        Map.entry("minecraft:chicken_variant", "CHICKEN_VARIANT")
    );

    private static final Set<String> SPECIES = Set.of(
        "minecraft:axolotl/variant", "minecraft:cat/collar", "minecraft:cat/sound_variant", "minecraft:chicken/sound_variant",
        "minecraft:cow/sound_variant", "minecraft:fox/variant", "minecraft:horse/variant", "minecraft:llama/variant",
        "minecraft:mooshroom/variant", "minecraft:parrot/variant", "minecraft:pig/sound_variant", "minecraft:rabbit/variant",
        "minecraft:salmon/size", "minecraft:sheep/color", "minecraft:shulker/color", "minecraft:tropical_fish/base_color",
        "minecraft:tropical_fish/pattern", "minecraft:tropical_fish/pattern_color", "minecraft:villager/variant",
        "minecraft:wolf/collar", "minecraft:wolf/sound_variant", "minecraft:zombie_nautilus/variant"
    );

    private static final Map<String, String> SOUND_REGISTRIES = Map.of(
        "minecraft:cat/sound_variant", "CAT_SOUND_VARIANT",
        "minecraft:chicken/sound_variant", "CHICKEN_SOUND_VARIANT",
        "minecraft:cow/sound_variant", "COW_SOUND_VARIANT",
        "minecraft:pig/sound_variant", "PIG_SOUND_VARIANT",
        "minecraft:wolf/sound_variant", "WOLF_SOUND_VARIANT",
        "minecraft:zombie_nautilus/variant", "ZOMBIE_NAUTILUS_VARIANT"
    );

    private static final org.bukkit.entity.TropicalFish.Pattern[] FISH_PATTERNS = org.bukkit.entity.TropicalFish.Pattern.values();

    private static Number num(Map<String, Object> m, String k) {
        return m.get(k) instanceof Number n ? n : null;
    }

    private static DyeColor dye(Number n) {
        if (n == null) {
            return null;
        }
        int v = n.intValue();
        for (DyeColor c : DyeColor.values()) {
            if (c.ordinal() == v) {
                return c;
            }
        }
        return null;
    }

    private static <E extends Enum<E>> E named(Class<E> type, Object name) {
        if (!(name instanceof String s)) {
            return null;
        }
        String n = s.contains(":") ? s.substring(s.indexOf(':') + 1) : s;
        try {
            return Enum.valueOf(type, n.toUpperCase(java.util.Locale.ROOT));
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    private static <E> E at(E[] all, Number n) {
        if (n == null || n.intValue() < 0 || n.intValue() >= all.length) {
            return null;
        }
        return all[n.intValue()];
    }

    private static Object speciesComponent(Entity self, String key, Map<String, Object> nbt) {
        String reg = SOUND_REGISTRIES.get(key);
        if (reg != null) {
            Object raw = nbt.get(key.equals("minecraft:zombie_nautilus/variant") ? "variant" : "sound_variant");
            NamespacedKey k = raw instanceof String s ? NamespacedKey.fromString(s) : null;
            if (k == null) {
                return null;
            }
            try {
                @SuppressWarnings({"unchecked", "rawtypes"})
                org.bukkit.Registry<?> registry = Registries.of((io.papermc.paper.registry.RegistryKey) io.papermc.paper.registry.RegistryKey.class.getField(reg).get(null));
                return registry.get(k);
            } catch (ReflectiveOperationException | RuntimeException e) {
                return null;
            }
        }
        return switch (key) {
            case "minecraft:axolotl/variant" -> self.getType() == EntityType.AXOLOTL ? at(Axolotl.Variant.values(), num(nbt, "Variant")) : null;
            case "minecraft:cat/collar" -> self.getType() == EntityType.CAT ? dye(num(nbt, "CollarColor")) : null;
            case "minecraft:wolf/collar" -> self.getType() == EntityType.WOLF ? dye(num(nbt, "CollarColor")) : null;
            case "minecraft:fox/variant" -> self.getType() == EntityType.FOX ? named(org.bukkit.entity.Fox.Type.class, nbt.get("Type")) : null;
            case "minecraft:horse/variant" -> self.getType() == EntityType.HORSE && num(nbt, "Variant") != null ? at(org.bukkit.entity.Horse.Color.values(), num(nbt, "Variant").intValue() & 255) : null;
            case "minecraft:llama/variant" -> self.getType() == EntityType.LLAMA ? at(org.bukkit.entity.Llama.Color.values(), num(nbt, "Variant")) : null;
            case "minecraft:mooshroom/variant" -> self.getType() == EntityType.MOOSHROOM ? named(org.bukkit.entity.MushroomCow.Variant.class, nbt.get("Type")) : null;
            case "minecraft:parrot/variant" -> self.getType() == EntityType.PARROT ? at(org.bukkit.entity.Parrot.Variant.values(), num(nbt, "Variant")) : null;
            case "minecraft:rabbit/variant" -> {
                if (self.getType() != EntityType.RABBIT || num(nbt, "RabbitType") == null) {
                    yield null;
                }
                int t = num(nbt, "RabbitType").intValue();
                yield t == 99 ? org.bukkit.entity.Rabbit.Type.THE_KILLER_BUNNY : at(org.bukkit.entity.Rabbit.Type.values(), t);
            }
            case "minecraft:salmon/size" -> self.getType() == EntityType.SALMON ? named(org.bukkit.entity.Salmon.Variant.class, nbt.get("type")) : null;
            case "minecraft:sheep/color" -> self.getType() == EntityType.SHEEP ? dye(num(nbt, "Color")) : null;
            case "minecraft:shulker/color" -> self.getType() == EntityType.SHULKER && num(nbt, "Color") != null && num(nbt, "Color").intValue() != 16 ? dye(num(nbt, "Color")) : null;
            case "minecraft:tropical_fish/pattern" -> {
                if (self.getType() != EntityType.TROPICAL_FISH || num(nbt, "Variant") == null) {
                    yield null;
                }
                int v = num(nbt, "Variant").intValue();
                yield at(FISH_PATTERNS, ((v & 255) == 1 ? 6 : 0) + ((v >> 8) & 255));
            }
            case "minecraft:tropical_fish/base_color" -> self.getType() == EntityType.TROPICAL_FISH && num(nbt, "Variant") != null ? dye((num(nbt, "Variant").intValue() >> 16) & 255) : null;
            case "minecraft:tropical_fish/pattern_color" -> self.getType() == EntityType.TROPICAL_FISH && num(nbt, "Variant") != null ? dye((num(nbt, "Variant").intValue() >>> 24) & 255) : null;
            case "minecraft:villager/variant" -> {
                if (self.getType() != EntityType.VILLAGER || !(nbt.get("VillagerData") instanceof Map<?, ?> vd) || !(vd.get("type") instanceof String t)) {
                    yield null;
                }
                NamespacedKey k = NamespacedKey.fromString(t);
                yield k == null ? null : org.bukkit.Registry.VILLAGER_TYPE.get(k);
            }
            default -> null;
        };
    }

    @SuppressWarnings("unchecked")
    public static <T> T componentValue(Entity self, io.papermc.paper.datacomponent.DataComponentType type) {
        String key = type.key().asString();
        if (key.equals("minecraft:custom_name")) {
            return (T) self.customName();
        }
        if (SPECIES.contains(key)) {
            return (T) speciesComponent(self, key, Snbt.compound(self.getAsString()));
        }
        String field = VARIANTS.get(key);
        if (field == null) {
            return null;
        }
        String snbt = self.getAsString();
        int at = snbt == null ? -1 : snbt.indexOf("variant:");
        if (at < 0) {
            return null;
        }
        int q1 = snbt.indexOf('"', at);
        int q2 = q1 < 0 ? -1 : snbt.indexOf('"', q1 + 1);
        if (q1 < 0 || q2 < 0) {
            return null;
        }
        try {
            org.bukkit.Registry<?> reg = (org.bukkit.Registry<?>) org.bukkit.Registry.class.getField(field).get(null);
            NamespacedKey k = NamespacedKey.fromString(snbt.substring(q1 + 1, q2));
            return k == null ? null : (T) reg.get(k);
        } catch (ReflectiveOperationException e) {
            return null;
        }
    }

    public static boolean hasComponent(Entity self, io.papermc.paper.datacomponent.DataComponentType type) {
        return componentValue(self, type) != null;
    }

    public static org.bukkit.entity.EntitySnapshot snapshot(Entity self) {
        if (self instanceof Player) {
            return null;
        }
        final String snbt = self.getAsString();
        final EntityType type = self.getType();
        return (org.bukkit.entity.EntitySnapshot) proxy(org.bukkit.entity.EntitySnapshot.class, (p, m, a) -> switch (m.getName()) {
            case "getEntityType" -> type;
            case "getAsString" -> snbt;
            case "createEntity" -> {
                Location at = a[0] instanceof Location l ? l : new Location((World) a[0], 0, 0, 0);
                try {
                    yield Class.forName("dev.rzmc.bridge.World36").getMethod("createFromSnbt", World.class, Location.class, String.class).invoke(null, at.getWorld(), at, snbt);
                } catch (java.lang.reflect.InvocationTargetException e) {
                    throw e.getCause();
                }
            }
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    public static String[] info(Player p) {
        String r = op("player.info", id(p));
        return r == null ? new String[17] : r.split("\t", -1);
    }

    private static InetSocketAddress parse(String s) {
        if (s == null || s.isEmpty()) {
            return null;
        }
        int c = s.lastIndexOf(':');
        String host = s.substring(0, c);
        if (host.startsWith("[") && host.endsWith("]")) {
            host = host.substring(1, host.length() - 1);
        }
        try {
            return new InetSocketAddress(java.net.InetAddress.getByName(host), Integer.parseInt(s.substring(c + 1)));
        } catch (java.net.UnknownHostException e) {
            return InetSocketAddress.createUnresolved(host, Integer.parseInt(s.substring(c + 1)));
        }
    }

    public static InetSocketAddress clientAddress(Player p) {
        return parse(info(p)[15]);
    }

    public static InetSocketAddress haproxy(Player p) {
        return parse(info(p)[11]);
    }

    public static InetSocketAddress virtualHost(Player p) {
        String s = info(p)[10];
        if (s == null || s.isEmpty()) {
            return null;
        }
        int c = s.lastIndexOf(':');
        return InetSocketAddress.createUnresolved(s.substring(0, c), Integer.parseInt(s.substring(c + 1)));
    }

    public static boolean transferred(Player p) {
        return "1".equals(info(p)[9]);
    }

    public static boolean allowListing(Player p) {
        return "1".equals(info(p)[7]);
    }

    public static Duration idle(Player p) {
        return Duration.ofMillis(Long.parseLong(info(p)[13]));
    }

    public static Object resourcePackStatus(Player p) {
        String s = info(p)[12];
        if (s == null || s.isEmpty()) {
            return null;
        }
        return org.bukkit.event.player.PlayerResourcePackStatusEvent.Status.valueOf(s);
    }

    @SuppressWarnings("unchecked")
    public static <T> T clientOption(Player p, com.destroystokyo.paper.ClientOption<T> o) {
        return clientOption(info(p), o);
    }

    @SuppressWarnings("unchecked")
    public static <T> T clientOption(String[] i, com.destroystokyo.paper.ClientOption<T> o) {
        if (o == com.destroystokyo.paper.ClientOption.LOCALE) {
            return (T) i[0];
        }
        if (o == com.destroystokyo.paper.ClientOption.VIEW_DISTANCE) {
            return (T) Integer.valueOf(Integer.parseInt(i[5]));
        }
        if (o == com.destroystokyo.paper.ClientOption.CHAT_COLORS_ENABLED) {
            return (T) Boolean.valueOf("1".equals(i[2]));
        }
        if (o == com.destroystokyo.paper.ClientOption.TEXT_FILTERING_ENABLED) {
            return (T) Boolean.valueOf("1".equals(i[6]));
        }
        if (o == com.destroystokyo.paper.ClientOption.ALLOW_SERVER_LISTINGS) {
            return (T) Boolean.valueOf("1".equals(i[7]));
        }
        if (o == com.destroystokyo.paper.ClientOption.MAIN_HAND) {
            return (T) ("0".equals(i[4]) ? org.bukkit.inventory.MainHand.LEFT : org.bukkit.inventory.MainHand.RIGHT);
        }
        if (o == com.destroystokyo.paper.ClientOption.CHAT_VISIBILITY) {
            return (T) switch (i[1]) {
                case "0" -> com.destroystokyo.paper.ClientOption.ChatVisibility.FULL;
                case "1" -> com.destroystokyo.paper.ClientOption.ChatVisibility.SYSTEM;
                case "2" -> com.destroystokyo.paper.ClientOption.ChatVisibility.HIDDEN;
                default -> com.destroystokyo.paper.ClientOption.ChatVisibility.UNKNOWN;
            };
        }
        if (o == com.destroystokyo.paper.ClientOption.PARTICLE_VISIBILITY) {
            return (T) switch (i[8]) {
                case "0" -> com.destroystokyo.paper.ClientOption.ParticleVisibility.ALL;
                case "1" -> com.destroystokyo.paper.ClientOption.ParticleVisibility.DECREASED;
                case "2" -> com.destroystokyo.paper.ClientOption.ParticleVisibility.MINIMAL;
                default -> com.destroystokyo.paper.ClientOption.ParticleVisibility.ALL;
            };
        }
        if (o == com.destroystokyo.paper.ClientOption.SKIN_PARTS) {
            final int raw = Integer.parseInt(i[3]);
            return (T) proxy(com.destroystokyo.paper.SkinParts.class, (pr, m, a) -> switch (m.getName()) {
                case "getRaw" -> raw;
                case "hasCapeEnabled" -> (raw & 1) != 0;
                case "hasJacketEnabled" -> (raw & 2) != 0;
                case "hasLeftSleeveEnabled" -> (raw & 4) != 0;
                case "hasRightSleeveEnabled" -> (raw & 8) != 0;
                case "hasLeftPantsEnabled" -> (raw & 16) != 0;
                case "hasRightPantsEnabled" -> (raw & 32) != 0;
                case "hasHatsEnabled" -> (raw & 64) != 0;
                default -> Bag.defaultFor(m.getReturnType());
            });
        }
        throw new IllegalArgumentException("unknown client option " + o);
    }

    public static org.bukkit.Input currentInput(Player p) {
        final int flags = Integer.parseInt(info(p)[14]);
        return (org.bukkit.Input) proxy(org.bukkit.Input.class, (pr, m, a) -> switch (m.getName()) {
            case "isForward" -> (flags & 1) != 0;
            case "isBackward" -> (flags & 2) != 0;
            case "isLeft" -> (flags & 4) != 0;
            case "isRight" -> (flags & 8) != 0;
            case "isJump" -> (flags & 16) != 0;
            case "isSneak" -> (flags & 32) != 0;
            case "isSprint" -> (flags & 64) != 0;
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    public static Set<org.bukkit.Chunk> sentChunks(Player p) {
        Set<org.bukkit.Chunk> out = new LinkedHashSet<>();
        World w = p.getWorld();
        for (Long k : p.getSentChunkKeys()) {
            out.add(w.getChunkAt((int) (long) k, (int) (k >> 32), false));
        }
        return out;
    }

    public static io.papermc.paper.connection.PlayerGameConnection connection(Player p) {
        return (io.papermc.paper.connection.PlayerGameConnection) proxy(io.papermc.paper.connection.PlayerGameConnection.class, (pr, m, a) -> switch (m.getName()) {
            case "getPlayer" -> p;
            case "getAddress", "getClientAddress" -> clientAddress(p);
            case "getHAProxyAddress" -> haproxy(p);
            case "getVirtualHost" -> virtualHost(p);
            case "isTransferred" -> transferred(p);
            case "isConnected" -> p.isOnline();
            case "disconnect" -> {
                p.kick((Component) a[0]);
                yield null;
            }
            case "getClientBrandName" -> p.getClientBrandName();
            case "getClientOption" -> clientOption(p, (com.destroystokyo.paper.ClientOption<?>) a[0]);
            case "sendLinks" -> {
                p.sendLinks((org.bukkit.ServerLinks) a[0]);
                yield null;
            }
            case "transfer" -> {
                p.transfer((String) a[0], (Integer) a[1]);
                yield null;
            }
            case "retrieveCookie" -> p.retrieveCookie((NamespacedKey) a[0]);
            case "storeCookie" -> {
                p.storeCookie((NamespacedKey) a[0], (byte[]) a[1]);
                yield null;
            }
            case "getListeningPluginChannels" -> p.getListeningPluginChannels();
            case "sendPluginMessage" -> {
                p.sendPluginMessage((org.bukkit.plugin.Plugin) a[0], (String) a[1], (byte[]) a[2]);
                yield null;
            }
            case "sendReportDetails" -> null;
            case "reenterConfiguration" -> throw new UnsupportedOperationException("Rzmc cannot move a connected player back to the configuration phase from a plugin");
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    private static final Map<String, CompletableFuture<byte[]>> COOKIES = new ConcurrentHashMap<>();
    private static final Map<String, Long> COOKIE_DEADLINE = new ConcurrentHashMap<>();

    public static CompletableFuture<byte[]> retrieveCookie(Player p, NamespacedKey key) {
        String k = p.getUniqueId() + "|" + key;
        CompletableFuture<byte[]> existing = COOKIES.get(k);
        if (existing != null && !existing.isDone()) {
            return existing;
        }
        CompletableFuture<byte[]> f = new CompletableFuture<>();
        COOKIES.put(k, f);
        COOKIE_DEADLINE.put(k, Rzmc.tickCount() + 600);
        op("player.cookie_request", id(p), key.toString());
        return f;
    }

    public static void storeCookie(Player p, NamespacedKey key, byte[] payload) {
        StringBuilder sb = new StringBuilder();
        for (byte b : payload) {
            sb.append(String.format("%02x", b & 0xff));
        }
        String r = op("player.cookie_store", id(p), key.toString(), sb.toString());
        if (r != null && r.startsWith("err:")) {
            throw new IllegalArgumentException(r.substring(4));
        }
    }

    public static void tick(long count) {
        if (COOKIES.isEmpty()) {
            return;
        }
        for (Map.Entry<String, CompletableFuture<byte[]>> e : new ArrayList<>(COOKIES.entrySet())) {
            if (e.getValue().isDone()) {
                COOKIES.remove(e.getKey());
                continue;
            }
            String[] kv = e.getKey().split("\\|", 2);
            String r = op("player.cookie_poll", kv[0], kv[1]);
            if (r != null && !r.isEmpty()) {
                COOKIES.remove(e.getKey());
                if (r.charAt(0) == 'n') {
                    e.getValue().complete(null);
                } else {
                    byte[] out = new byte[(r.length() - 1) / 2];
                    for (int i = 0; i < out.length; i++) {
                        out[i] = (byte) Integer.parseInt(r.substring(1 + 2 * i, 3 + 2 * i), 16);
                    }
                    e.getValue().complete(out);
                }
            } else if (count > COOKIE_DEADLINE.getOrDefault(e.getKey(), Long.MAX_VALUE)) {
                COOKIES.remove(e.getKey());
                e.getValue().completeExceptionally(new java.util.concurrent.TimeoutException("cookie request timed out"));
            }
        }
    }

    public static org.bukkit.advancement.AdvancementProgress progress(Player p, org.bukkit.advancement.Advancement adv) {
        final String key = adv.getKey().toString();
        return (org.bukkit.advancement.AdvancementProgress) proxy(org.bukkit.advancement.AdvancementProgress.class, (pr, m, a) -> {
            String raw = op("player.adv", id(p), key);
            if (raw == null || raw.isEmpty()) {
                throw new IllegalArgumentException("unknown advancement " + key);
            }
            List<String> remaining = new ArrayList<>();
            List<String> awarded = new ArrayList<>();
            Map<String, Long> when = new java.util.HashMap<>();
            boolean done = false;
            for (String line : raw.split("\n")) {
                String[] f = line.split("\t");
                if (f[0].equals("done")) {
                    done = f[1].equals("1");
                } else if (Long.parseLong(f[1]) < 0) {
                    remaining.add(f[0]);
                } else {
                    awarded.add(f[0]);
                    when.put(f[0], Long.parseLong(f[1]));
                }
            }
            switch (m.getName()) {
                case "getAdvancement":
                    return adv;
                case "isDone":
                    return done;
                case "getRemainingCriteria":
                    return remaining;
                case "getAwardedCriteria":
                    return awarded;
                case "getDateAwarded": {
                    Long t = when.get((String) a[0]);
                    return t == null ? null : new Date(t);
                }
                case "awardCriteria":
                    return "z1".equals(op("player.adv_award", id(p), key, (String) a[0]));
                case "revokeCriteria":
                    return "z1".equals(op("player.adv_revoke", id(p), key, (String) a[0]));
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    private static final Map<UUID, org.bukkit.WorldBorder> BORDERS = new ConcurrentHashMap<>();

    public static org.bukkit.WorldBorder worldBorder(Player p) {
        return BORDERS.get(p.getUniqueId());
    }

    private static final Map<UUID, Runnable> BORDER_LINKS = new ConcurrentHashMap<>();

    private static void pushBorder(Player p, org.bukkit.WorldBorder b) {
        Location c = b.getCenter();
        op("player.border", id(p), Double.toString(c.getX()), Double.toString(c.getZ()), Double.toString(b.getSize()), Integer.toString((int) b.getWarningDistance()), Integer.toString(b.getWarningTime()));
    }

    public static void setWorldBorder(Player p, org.bukkit.WorldBorder b) {
        org.bukkit.WorldBorder old = BORDERS.get(p.getUniqueId());
        Runnable link = BORDER_LINKS.remove(p.getUniqueId());
        if (old != null && link != null) {
            Server35.unwatchBorder(old, link);
        }
        if (b == null) {
            BORDERS.remove(p.getUniqueId());
            op("player.border_reset", id(p));
            return;
        }
        BORDERS.put(p.getUniqueId(), b);
        final UUID uid = p.getUniqueId();
        final org.bukkit.WorldBorder watched = b;
        Runnable resend = () -> {
            Player now = Bukkit.getPlayer(uid);
            if (now != null && BORDERS.get(uid) == watched) {
                pushBorder(now, watched);
            }
        };
        BORDER_LINKS.put(uid, resend);
        Server35.watchBorder(b, resend);
        pushBorder(p, b);
    }

    public static void sendLinks(Player p, org.bukkit.ServerLinks links) {
        com.google.gson.JsonArray arr = new com.google.gson.JsonArray();
        for (org.bukkit.ServerLinks.ServerLink l : links.getLinks()) {
            com.google.gson.JsonObject o = new com.google.gson.JsonObject();
            org.bukkit.ServerLinks.Type t = l.getType();
            if (t == null) {
                o.add("type", com.google.gson.JsonNull.INSTANCE);
            } else {
                o.addProperty("type", t.ordinal());
            }
            o.addProperty("label", PlainTextComponentSerializer.plainText().serialize(l.displayName()));
            o.addProperty("url", l.getUrl().toString());
            arr.add(o);
        }
        op("player.send_links", id(p), arr.toString());
    }

    public static void sendBlockChanges(Player p, Collection<org.bukkit.block.BlockState> states) {
        for (org.bukkit.block.BlockState s : states) {
            p.sendBlockChange(s.getLocation(), s.getBlockData());
        }
    }

    public static void sendMultiBlockChange(Player p, Map<? extends io.papermc.paper.math.Position, org.bukkit.block.data.BlockData> changes) {
        for (Map.Entry<? extends io.papermc.paper.math.Position, org.bukkit.block.data.BlockData> e : changes.entrySet()) {
            io.papermc.paper.math.Position pos = e.getKey();
            p.sendBlockChange(new Location(p.getWorld(), pos.blockX(), pos.blockY(), pos.blockZ()), e.getValue());
        }
    }

    public static void sendBlockUpdate(Player p, Location loc, org.bukkit.block.TileState state) {
        if (state instanceof org.bukkit.block.Sign sign) {
            org.bukkit.block.sign.SignSide side = sign.getSide(org.bukkit.block.sign.Side.FRONT);
            p.sendSignChange(loc, side.lines(), side.getColor(), side.isGlowingText());
            return;
        }
        String name = "";
        if (state instanceof org.bukkit.Nameable nm && nm.customName() != null) {
            name = GSON.serialize(nm.customName());
        }
        String r = op("player.block_entity", id(p), loc.getWorld().getName(), Integer.toString(loc.getBlockX()), Integer.toString(loc.getBlockY()), Integer.toString(loc.getBlockZ()), name);
        if (r != null && r.startsWith("err:")) {
            throw new IllegalArgumentException("There is no tile entity at " + loc);
        }
    }

    public static void playNote(Player p, Location loc, org.bukkit.Instrument instrument, org.bukkit.Note note) {
        op("player.block_event", id(p), Integer.toString(loc.getBlockX()), Integer.toString(loc.getBlockY()), Integer.toString(loc.getBlockZ()), "minecraft:note_block", Integer.toString(instrument.ordinal()), Integer.toString(note.getId()));
    }

    public static void openSign(Player p, org.bukkit.block.Sign sign, org.bukkit.block.sign.Side side) {
        Location l = sign.getLocation();
        String r = op("player.open_sign", id(p), l.getWorld().getName(), Integer.toString(l.getBlockX()), Integer.toString(l.getBlockY()), Integer.toString(l.getBlockZ()), side == org.bukkit.block.sign.Side.FRONT ? "1" : "0");
        if (r != null && r.startsWith("err:")) {
            throw new IllegalArgumentException(r.substring(4));
        }
    }

    public static void openVirtualSign(Player p, io.papermc.paper.math.Position pos, org.bukkit.block.sign.Side side) {
        op("player.open_virtual_sign", id(p), Integer.toString(pos.blockX()), Integer.toString(pos.blockY()), Integer.toString(pos.blockZ()), side == org.bukkit.block.sign.Side.FRONT ? "1" : "0");
    }

    public static boolean setWindowProperty(Player p, org.bukkit.inventory.InventoryView.Property prop, int value) {
        String open = op("player.open_kind", id(p));
        String want = switch (prop.getType()) {
            case BREWING -> "brewingstand";
            case ENCHANTING -> "enchantment";
            case CARTOGRAPHY -> "cartographytable";
            case WORKBENCH -> "crafting";
            default -> prop.getType().name().replace("_", "").toLowerCase(java.util.Locale.ROOT);
        };
        if (open == null || !open.equals(want)) {
            return false;
        }
        return "z1".equals(op("player.window_property", id(p), Integer.toString(prop.getId()), Integer.toString(value)));
    }

    public static void sendPotionEffectChange(Player p, LivingEntity target, org.bukkit.potion.PotionEffect e) {
        int flags = (e.isAmbient() ? 1 : 0) | (e.hasParticles() ? 2 : 0) | (e.hasIcon() ? 4 : 0);
        op("player.effect_change", id(p), id(target), e.getType().getKey().toString(), Integer.toString(e.getAmplifier()), Integer.toString(e.getDuration()), Integer.toString(flags));
    }

    public static net.kyori.adventure.util.TriState flyingFallDamage(Player p) {
        return net.kyori.adventure.util.TriState.valueOf(op("player.ffd", id(p), "get"));
    }

    public static void setFlyingFallDamage(Player p, net.kyori.adventure.util.TriState v) {
        op("player.ffd", id(p), v.name());
    }

    public static void loadData(Player p) {
        op("player.load_data", id(p));
    }

    public static void setPlayerProfile(Player p, com.destroystokyo.paper.profile.PlayerProfile profile) {
        String value = "";
        String sig = "";
        for (com.destroystokyo.paper.profile.ProfileProperty pp : profile.getProperties()) {
            if (pp.getName().equals("textures")) {
                value = pp.getValue();
                sig = pp.getSignature() == null ? "" : pp.getSignature();
            }
        }
        op("player.profile_set", id(p), value, sig);
    }

    public static Entity shoulder(Player p, boolean left) {
        String snbt = op("player.shoulder", id(p), left ? "left" : "right");
        if (snbt == null || snbt.isEmpty()) {
            return null;
        }
        try {
            return (Entity) Class.forName("dev.rzmc.bridge.World36").getMethod("createFromSnbt", World.class, Location.class, String.class).invoke(null, p.getWorld(), p.getLocation(), snbt);
        } catch (java.lang.reflect.InvocationTargetException e) {
            throw new IllegalStateException(e.getCause());
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    public static io.papermc.paper.entity.PlayerPostEffects postEffects(Player p) {
        final List<Key> active = new ArrayList<>();
        return (io.papermc.paper.entity.PlayerPostEffects) proxy(io.papermc.paper.entity.PlayerPostEffects.class, (pr, m, a) -> {
            switch (m.getName()) {
                case "values":
                    return List.copyOf(active);
                case "set": {
                    List<Key> next = new ArrayList<>((Collection<Key>) a[0]);
                    boolean changed = !next.equals(active);
                    active.clear();
                    active.addAll(next);
                    push(p, active);
                    return changed;
                }
                case "add": {
                    boolean added = !active.contains((Key) a[0]);
                    if (added) {
                        active.add((Key) a[0]);
                        push(p, active);
                    }
                    return added;
                }
                case "remove": {
                    boolean removed = active.remove((Key) a[0]);
                    if (removed) {
                        push(p, active);
                    }
                    return removed;
                }
                case "clear": {
                    boolean had = !active.isEmpty();
                    active.clear();
                    if (had) {
                        push(p, active);
                    }
                    return had;
                }
                default:
                    return null;
            }
        });
    }

    private static void push(Player p, List<Key> active) {
        StringBuilder sb = new StringBuilder();
        for (Key k : active) {
            sb.append(sb.length() == 0 ? "" : ",").append(k.asString());
        }
        op("player.post_effects", id(p), sb.toString());
    }

    private static Component component(net.md_5.bungee.api.chat.BaseComponent... parts) {
        return parts == null || parts.length == 0 ? Component.empty() : GSON.deserialize(net.md_5.bungee.chat.ComponentSerializer.toString(parts));
    }

    public static void showTitle(Player p, net.md_5.bungee.api.chat.BaseComponent[] title, net.md_5.bungee.api.chat.BaseComponent[] subtitle, int fadeIn, int stay, int fadeOut) {
        p.showTitle(net.kyori.adventure.title.Title.title(component(title), component(subtitle), net.kyori.adventure.title.Title.Times.times(Duration.ofMillis(fadeIn * 50L), Duration.ofMillis(stay * 50L), Duration.ofMillis(fadeOut * 50L))));
    }

    public static void updateTitle(Player p, com.destroystokyo.paper.Title t) {
        showTitle(p, t.getTitle(), t.getSubtitle(), t.getFadeIn(), t.getStay(), t.getFadeOut());
    }

    public static void setSubtitle(Player p, net.md_5.bungee.api.chat.BaseComponent... subtitle) {
        p.sendTitlePart(net.kyori.adventure.title.TitlePart.SUBTITLE, component(subtitle));
    }

    private static ItemStack menuItem(Player p, int slot) {
        String r = op("player.menu_item", id(p), Integer.toString(slot));
        if (r == null || r.isEmpty()) {
            return null;
        }
        return ItemCodec.fromJson(r);
    }

    public static Object menuInventory(Player p, Class<?> type) {
        final boolean loom = type == org.bukkit.inventory.LoomInventory.class;
        return proxy(type, (pr, m, a) -> switch (m.getName()) {
            case "getSize" -> loom ? 4 : 2;
            case "getType" -> loom ? org.bukkit.event.inventory.InventoryType.LOOM : org.bukkit.event.inventory.InventoryType.STONECUTTER;
            case "getItem" -> menuItem(p, (Integer) a[0]);
            case "getInputItem", "getInputBanner", "getBanner" -> menuItem(p, 0);
            case "getDye", "getInputDye" -> menuItem(p, 1);
            case "getPattern", "getInputPattern" -> menuItem(p, 2);
            case "getResult" -> menuItem(p, loom ? 3 : 1);
            case "getViewers" -> new ArrayList<org.bukkit.entity.HumanEntity>(List.of(p));
            case "getHolder", "getLocation" -> null;
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    private static org.bukkit.inventory.InventoryView merchantView(Player p, Component title, final org.bukkit.inventory.Merchant merchant) {
        final org.bukkit.inventory.MerchantInventory top = (org.bukkit.inventory.MerchantInventory) proxy(org.bukkit.inventory.MerchantInventory.class, (pr, m, a) -> switch (m.getName()) {
            case "getSize" -> 3;
            case "getType" -> org.bukkit.event.inventory.InventoryType.MERCHANT;
            case "getItem" -> menuItem(p, (Integer) a[0]);
            case "setItem" -> {
                ItemStack put = (ItemStack) a[1];
                op("player.menu_set_item", id(p), Integer.toString((Integer) a[0]), put == null || put.getType().isAir() ? "" : ItemCodec.itemJson(put));
                yield null;
            }
            case "getContents", "getStorageContents" -> new ItemStack[] {menuItem(p, 0), menuItem(p, 1), menuItem(p, 2)};
            case "getMerchant" -> merchant;
            case "getSelectedRecipeIndex" -> 0;
            case "getSelectedRecipe" -> merchant == null || merchant.getRecipeCount() == 0 ? null : merchant.getRecipe(0);
            case "isEmpty" -> menuItem(p, 0) == null && menuItem(p, 1) == null && menuItem(p, 2) == null;
            case "getHolder" -> null;
            case "getLocation" -> null;
            case "getViewers" -> new ArrayList<org.bukkit.entity.HumanEntity>(List.of(p));
            case "getMaxStackSize" -> 64;
            default -> Bag.defaultFor(m.getReturnType());
        });
        org.bukkit.inventory.InventoryView view = InventoryViews.open(p, top, title);
        if (p instanceof RzmcPlayer wp) {
            wp.adoptView(view);
        }
        return view;
    }

    public static org.bukkit.inventory.InventoryView openMerchant(Player p, org.bukkit.inventory.Merchant merchant, boolean force) {
        if (merchant instanceof org.bukkit.entity.AbstractVillager v) {
            boolean ok = "z1".equals(op("player.open_trade", id(p), id(v), force ? "1" : "0"));
            return ok ? merchantView(p, Component.translatable("entity.minecraft.villager"), merchant) : null;
        }
        if (merchant.isTrading() && !force) {
            return null;
        }
        com.google.gson.JsonArray arr = new com.google.gson.JsonArray();
        for (org.bukkit.inventory.MerchantRecipe r : merchant.getRecipes()) {
            com.google.gson.JsonObject o = new com.google.gson.JsonObject();
            List<org.bukkit.inventory.ItemStack> ing = r.getIngredients();
            if (ing.isEmpty()) {
                continue;
            }
            o.addProperty("a", ItemCodec.itemJson(ing.get(0)));
            if (ing.size() > 1) {
                o.addProperty("b", ItemCodec.itemJson(ing.get(1)));
            }
            o.addProperty("result", ItemCodec.itemJson(r.getResult()));
            o.addProperty("uses", r.getUses());
            o.addProperty("max", r.getMaxUses());
            o.addProperty("exp", r.hasExperienceReward());
            o.addProperty("mult", r.getPriceMultiplier());
            o.addProperty("xp", r.getVillagerExperience());
            arr.add(o);
        }
        net.kyori.adventure.text.Component title = merchant instanceof org.bukkit.entity.Villager ? Component.translatable("entity.minecraft.villager") : Component.text("Merchant");
        boolean ok = "z1".equals(op("player.open_merchant", id(p), GSON.serialize(title), arr.toString()));
        return ok ? merchantView(p, title, merchant) : null;
    }

    private static String hex(byte[] b) {
        StringBuilder sb = new StringBuilder(b.length * 2);
        for (byte v : b) {
            sb.append(Character.forDigit((v >> 4) & 15, 16)).append(Character.forDigit(v & 15, 16));
        }
        return sb.toString();
    }

    private static byte[] unhex(String s) {
        byte[] out = new byte[s.length() / 2];
        for (int i = 0; i < out.length; i++) {
            out[i] = (byte) Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
        }
        return out;
    }

    public static void sendMap(Player p, org.bukkit.map.MapView view) {
        final byte[] base = new byte[128 * 128];
        String stored = op("map.colors", Integer.toString(view.getId()));
        if (stored != null && stored.length() == 128 * 128 * 2) {
            System.arraycopy(unhex(stored), 0, base, 0, base.length);
        }
        final byte[] buffer = base.clone();
        final java.util.List<org.bukkit.map.MapCursor> cursors = new java.util.ArrayList<>();
        final org.bukkit.map.MapCanvas[] self = new org.bukkit.map.MapCanvas[1];
        self[0] = (org.bukkit.map.MapCanvas) proxy(org.bukkit.map.MapCanvas.class, (pr, m, a) -> {
            switch (m.getName()) {
                case "getMapView":
                    return view;
                case "getCursors":
                    return new org.bukkit.map.MapCursorCollection();
                case "setCursors":
                    return null;
                case "setPixel":
                    if ((Integer) a[0] >= 0 && (Integer) a[0] < 128 && (Integer) a[1] >= 0 && (Integer) a[1] < 128) {
                        buffer[(Integer) a[1] * 128 + (Integer) a[0]] = (Byte) a[2];
                    }
                    return null;
                case "getPixel":
                    return buffer[(Integer) a[1] * 128 + (Integer) a[0]];
                case "getBasePixel":
                    return base[(Integer) a[1] * 128 + (Integer) a[0]];
                case "setPixelColor":
                    if ((Integer) a[0] >= 0 && (Integer) a[0] < 128 && (Integer) a[1] >= 0 && (Integer) a[1] < 128) {
                        buffer[(Integer) a[1] * 128 + (Integer) a[0]] = a[2] == null ? 0 : org.bukkit.map.MapPalette.matchColor((java.awt.Color) a[2]);
                    }
                    return null;
                case "getPixelColor": {
                    byte v = buffer[(Integer) a[1] * 128 + (Integer) a[0]];
                    return v >= 0 && v < 4 ? null : org.bukkit.map.MapPalette.getColor(v);
                }
                case "getBasePixelColor": {
                    byte v = base[(Integer) a[1] * 128 + (Integer) a[0]];
                    return v >= 0 && v < 4 ? null : org.bukkit.map.MapPalette.getColor(v);
                }
                case "drawImage": {
                    int x = (Integer) a[0];
                    int y = (Integer) a[1];
                    java.awt.Image img = (java.awt.Image) a[2];
                    byte[] bytes = org.bukkit.map.MapPalette.imageToBytes(img);
                    for (int i = 0; i < img.getWidth(null); i++) {
                        for (int j = 0; j < img.getHeight(null); j++) {
                            if (x + i >= 0 && x + i < 128 && y + j >= 0 && y + j < 128) {
                                buffer[(y + j) * 128 + x + i] = bytes[j * img.getWidth(null) + i];
                            }
                        }
                    }
                    return null;
                }
                case "drawText": {
                    int x = (Integer) a[0];
                    int y = (Integer) a[1];
                    org.bukkit.map.MapFont font = (org.bukkit.map.MapFont) a[2];
                    String text = (String) a[3];
                    int start = x;
                    byte color = 44;
                    for (int i = 0; i < text.length(); i++) {
                        char ch = text.charAt(i);
                        if (ch == '\n') {
                            x = start;
                            y += font.getHeight() + 1;
                            continue;
                        }
                        if (ch == 167) {
                            int end = text.indexOf(';', i);
                            if (end >= 0) {
                                try {
                                    color = Byte.parseByte(text.substring(i + 1, end));
                                    i = end;
                                    continue;
                                } catch (NumberFormatException ignored) {
                                }
                            }
                        }
                        org.bukkit.map.MapFont.CharacterSprite sprite = font.getChar(ch);
                        if (sprite == null) {
                            continue;
                        }
                        for (int r = 0; r < font.getHeight(); r++) {
                            for (int c = 0; c < sprite.getWidth(); c++) {
                                int px = x + c;
                                int py = y + r;
                                if (sprite.get(r, c) && px >= 0 && px < 128 && py >= 0 && py < 128) {
                                    buffer[py * 128 + px] = color;
                                }
                            }
                        }
                        x += sprite.getWidth() + 1;
                    }
                    return null;
                }
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
        for (org.bukkit.map.MapRenderer r : view.getRenderers()) {
            r.initialize(view);
            r.render(view, self[0], p);
        }
        String r = op("player.map_data", id(p), Integer.toString(view.getId()), Integer.toString(view.getScale().getValue()), view.isLocked() ? "1" : "0", hex(buffer));
        if (r == null) {
            throw new IllegalStateException("map data was not sent");
        }
    }
}
