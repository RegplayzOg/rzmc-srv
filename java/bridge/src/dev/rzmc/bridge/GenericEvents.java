package dev.rzmc.bridge;

import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.event.Cancellable;
import org.bukkit.event.Event;

public final class GenericEvents {
    private static final Map<String, Class<?>> BY_NAME = new LinkedHashMap<>();
    private static final Map<String, List<Class<?>>> BY_SIMPLE = new LinkedHashMap<>();
    private static final List<Class<? extends Event>> ALL = new ArrayList<>();
    private static final Map<Class<?>, List<Method[]>> PAIRS = new ConcurrentHashMap<>();
    private static boolean loaded;

    private GenericEvents() {
    }

    @SuppressWarnings("unchecked")
    private static synchronized void load() {
        if (loaded) {
            return;
        }
        loaded = true;
        try (InputStream in = GenericEvents.class.getResourceAsStream("/events.tsv")) {
            if (in == null) {
                return;
            }
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            String line;
            while ((line = r.readLine()) != null) {
                String[] p = line.split("\t");
                if (p.length < 2) {
                    continue;
                }
                try {
                    Class<?> c = Class.forName(p[0]);
                    BY_NAME.put(p[0], c);
                    BY_NAME.putIfAbsent(p[1], c);
                    BY_SIMPLE.computeIfAbsent(p[1], k -> new ArrayList<>()).add(c);
                    ALL.add((Class<? extends Event>) c);
                } catch (ClassNotFoundException ignored) {
                }
            }
        } catch (java.io.IOException ignored) {
        }
    }

    public static List<Class<? extends Event>> all() {
        load();
        return ALL;
    }

    public static Class<?> find(String name) {
        load();
        return BY_NAME.get(name);
    }

    public static List<Class<?>> findAll(String name) {
        load();
        if (name.indexOf('.') >= 0) {
            Class<?> c = BY_NAME.get(name);
            return c == null ? List.of() : List.of(c);
        }
        List<Class<?>> l = BY_SIMPLE.get(name);
        return l == null ? List.of() : l;
    }

    private static List<Method[]> pairs(Class<?> c) {
        return PAIRS.computeIfAbsent(c, k -> {
            List<Method[]> out = new ArrayList<>();
            for (Method g : k.getMethods()) {
                if (g.getParameterCount() != 0 || Modifier.isStatic(g.getModifiers()) || g.getDeclaringClass() == Object.class || g.getDeclaringClass() == Event.class) {
                    continue;
                }
                String n = g.getName();
                String base = n.startsWith("get") ? n.substring(3) : n.startsWith("is") ? n.substring(2) : null;
                if (base == null || base.isEmpty() || !simple(g.getReturnType())) {
                    continue;
                }
                for (String sn : new String[] {"set" + base}) {
                    try {
                        Method s = k.getMethod(sn, g.getReturnType());
                        out.add(new Method[] {g, s});
                    } catch (NoSuchMethodException ignored) {
                    }
                }
            }
            return out;
        });
    }

    private static boolean simple(Class<?> t) {
        return t.isPrimitive() || t == String.class || t.isEnum() || Number.class.isAssignableFrom(t) || t == Boolean.class || net.kyori.adventure.text.Component.class.isAssignableFrom(t) || org.bukkit.Location.class.isAssignableFrom(t) || org.bukkit.util.Vector.class.isAssignableFrom(t) || org.bukkit.inventory.ItemStack.class.isAssignableFrom(t);
    }

    private static Class<?> box(Class<?> c) {
        if (!c.isPrimitive()) {
            return c;
        }
        return switch (c.getName()) {
            case "int" -> Integer.class;
            case "long" -> Long.class;
            case "double" -> Double.class;
            case "float" -> Float.class;
            case "boolean" -> Boolean.class;
            case "short" -> Short.class;
            case "byte" -> Byte.class;
            default -> Character.class;
        };
    }

    private static Object special(String a, Class<?> type) {
        try {
            if (a.equals("#console")) {
                return Rzmc.server().getConsoleSender();
            }
            if (a.startsWith("#dmg:")) {
                org.bukkit.damage.DamageType t = org.bukkit.Registry.DAMAGE_TYPE.get(org.bukkit.NamespacedKey.minecraft(a.substring(5)));
                return org.bukkit.damage.DamageSource.builder(t == null ? org.bukkit.damage.DamageType.GENERIC : t).build();
            }
            if (a.startsWith("#profile:")) {
                String[] p = a.substring(9).split(java.util.regex.Pattern.quote("|"), 2);
                return org.bukkit.Bukkit.createProfile(java.util.UUID.fromString(p[0]), p[1]);
            }
            if (a.startsWith("#chunk:")) {
                String[] p = a.substring(7).split("\\|");
                return Rzmc.world(p[0]).getChunkAt(Integer.parseInt(p[1]), Integer.parseInt(p[2]));
            }
            if (a.startsWith("#recipe:")) {
                String[] p = a.substring(8).split("\u0002", -1);
                org.bukkit.inventory.ItemStack result = (org.bukkit.inventory.ItemStack) Wire.decode(p[5], org.bukkit.inventory.ItemStack.class, null);
                org.bukkit.inventory.MerchantRecipe r = new org.bukkit.inventory.MerchantRecipe(result, Integer.parseInt(p[1]), Integer.parseInt(p[0]), Boolean.parseBoolean(p[4]), Integer.parseInt(p[2]), Float.parseFloat(p[3]));
                for (int q = 6; q < p.length; q++) {
                    if (!p[q].isEmpty()) {
                        r.addIngredient((org.bukkit.inventory.ItemStack) Wire.decode(p[q], org.bukkit.inventory.ItemStack.class, null));
                    }
                }
                return r;
            }
            if (a.startsWith("#view:")) {
                final org.bukkit.inventory.InventoryView base = Rzmc.inventoryView(Rzmc.server().getPlayer(java.util.UUID.fromString(a.substring(6))));
                if (type != org.bukkit.inventory.InventoryView.class && type.isInterface() && type.isInstance(base)) {
                    return base;
                }
                if (type != org.bukkit.inventory.InventoryView.class && type.isInterface() && org.bukkit.inventory.InventoryView.class.isAssignableFrom(type)) {
                    return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {type}, (proxy, m, args) -> {
                        if (m.getName().equals("hashCode")) {
                            return System.identityHashCode(proxy);
                        }
                        if (m.getName().equals("equals")) {
                            return proxy == args[0];
                        }
                        if (m.getName().equals("getMerchant")) {
                            return null;
                        }
                        try {
                            return m.invoke(base, args);
                        } catch (java.lang.reflect.InvocationTargetException e) {
                            throw e.getCause();
                        } catch (IllegalArgumentException e) {
                            return Bag.defaultFor(m.getReturnType());
                        }
                    });
                }
                return base;
            }
            if (a.startsWith("#cooking:")) {
                String[] p = a.substring(9).split("\u0002", -1);
                org.bukkit.inventory.ItemStack in = (org.bukkit.inventory.ItemStack) Wire.decode(p[1], org.bukkit.inventory.ItemStack.class, null);
                org.bukkit.inventory.ItemStack out = (org.bukkit.inventory.ItemStack) Wire.decode(p[2], org.bukkit.inventory.ItemStack.class, null);
                org.bukkit.NamespacedKey key = org.bukkit.NamespacedKey.minecraft("rzmc_stub");
                int time = Integer.parseInt(p[3]);
                return switch (p[0]) {
                    case "blast" -> new org.bukkit.inventory.BlastingRecipe(key, out, in.getType(), 0.0f, time);
                    case "smoke" -> new org.bukkit.inventory.SmokingRecipe(key, out, in.getType(), 0.0f, time);
                    case "campfire" -> new org.bukkit.inventory.CampfireRecipe(key, out, in.getType(), 0.0f, time);
                    default -> new org.bukkit.inventory.FurnaceRecipe(key, out, in.getType(), 0.0f, time);
                };
            }
            if (a.startsWith("#blockinv:")) {
                String[] p = a.substring(10).split("\\|");
                org.bukkit.block.BlockState st = new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3])).getState();
                if (st instanceof org.bukkit.inventory.InventoryHolder h) {
                    final org.bukkit.inventory.Inventory inv = h.getInventory();
                    if (inv instanceof RzmcInventory wi) {
                        wi.refresh();
                    }
                    if (type.isInstance(inv)) {
                        return inv;
                    }
                    if (type.isInterface() && org.bukkit.inventory.Inventory.class.isAssignableFrom(type)) {
                        return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {type}, (proxy, m, args) -> {
                            if (m.getName().equals("hashCode")) {
                                return System.identityHashCode(proxy);
                            }
                            if (m.getName().equals("equals")) {
                                return proxy == args[0];
                            }
                            try {
                                return m.invoke(inv, args);
                            } catch (java.lang.reflect.InvocationTargetException e) {
                                throw e.getCause();
                            } catch (IllegalArgumentException e) {
                                return Bag.defaultFor(m.getReturnType());
                            }
                        });
                    }
                    return null;
                }
                return null;
            }
            if (a.startsWith("#topinv:")) {
                org.bukkit.inventory.InventoryView v = Rzmc.inventoryView(Rzmc.server().getPlayer(java.util.UUID.fromString(a.substring(8))));
                org.bukkit.inventory.Inventory top = v.getTopInventory();
                return type.isInstance(top) ? top : null;
            }
            if (a.startsWith("#crafted:")) {
                String[] p = a.substring(9).split("\\|", 2);
                org.bukkit.inventory.ItemStack result = (org.bukkit.inventory.ItemStack) Wire.decode(p[1], org.bukkit.inventory.ItemStack.class, null);
                return new org.bukkit.inventory.ShapelessRecipe(org.bukkit.NamespacedKey.fromString(p[0]), result);
            }
            if (a.startsWith("#bstates:")) {
                List<Object> out = new ArrayList<>();
                String body = a.substring(9);
                if (!body.isEmpty()) {
                    for (String one : body.split(";")) {
                        String[] p = one.split("\\|");
                        out.add(new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3])).getState());
                    }
                }
                return out;
            }
            if (a.startsWith("#effect:")) {
                String[] p = a.substring(8).split("\\|");
                org.bukkit.potion.PotionEffectType t = org.bukkit.Registry.EFFECT.get(org.bukkit.NamespacedKey.fromString(p[0]));
                return t == null ? null : new org.bukkit.potion.PotionEffect(t, Integer.parseInt(p[1]), Integer.parseInt(p[2]));
            }
            if (a.startsWith("#affected:")) {
                java.util.Map<Object, Object> out = new LinkedHashMap<>();
                String body = a.substring(10);
                if (!body.isEmpty()) {
                    for (String one : body.split(",")) {
                        String[] p = one.split("=");
                        Object e = Wire.decode("E" + p[0], org.bukkit.entity.Entity.class, null);
                        if (e instanceof org.bukkit.entity.LivingEntity) {
                            out.put(e, Double.parseDouble(p[1]));
                        }
                    }
                }
                return out;
            }
            if (a.startsWith("#strs:")) {
                List<Object> out = new ArrayList<>();
                String body = a.substring(6);
                if (!body.isEmpty()) {
                    for (String one : body.split("\u0001")) {
                        out.add(one);
                    }
                }
                if (type.isAssignableFrom(java.util.HashSet.class) && !type.isAssignableFrom(ArrayList.class)) {
                    return new java.util.LinkedHashSet<>(out);
                }
                return out;
            }
            if (a.startsWith("#bookmeta:")) {
                org.bukkit.inventory.ItemStack it = (org.bukkit.inventory.ItemStack) Wire.decode(a.substring(10), org.bukkit.inventory.ItemStack.class, null);
                return it == null ? null : it.getItemMeta();
            }
            if (a.startsWith("#ents:") || a.startsWith("#players:")) {
                boolean players = a.startsWith("#players:");
                String body = a.substring(players ? 9 : 6);
                List<Object> out = new ArrayList<>();
                if (!body.isEmpty()) {
                    for (String u : body.split(",")) {
                        Object e = players ? Rzmc.server().getPlayer(java.util.UUID.fromString(u)) : Wire.decode("E" + u, org.bukkit.entity.Entity.class, null);
                        if (e != null) {
                            out.add(e);
                        }
                    }
                }
                if (type.isAssignableFrom(java.util.HashSet.class) && !type.isAssignableFrom(ArrayList.class)) {
                    return new java.util.LinkedHashSet<>(out);
                }
                return out;
            }
            if (a.startsWith("#gamerule:")) {
                return Registries.of(org.bukkit.GameRule.class).get(new org.bukkit.NamespacedKey("minecraft", a.substring(10)));
            }
            if (a.startsWith("#clientopts:")) {
                String[] p = a.substring(12).split(java.util.regex.Pattern.quote("|"), -1);
                String[] info = new String[17];
                info[0] = p[1];
                info[1] = p[2];
                info[2] = p[3];
                info[3] = p[4];
                info[4] = p[5];
                info[5] = p[6];
                info[6] = p[7];
                info[7] = p[8];
                info[8] = p[9];
                Map<com.destroystokyo.paper.ClientOption<?>, Object> out = new LinkedHashMap<>();
                for (String n : new String[] {"SKIN_PARTS", "CHAT_COLORS_ENABLED", "CHAT_VISIBILITY", "LOCALE", "MAIN_HAND", "VIEW_DISTANCE", "TEXT_FILTERING_ENABLED", "ALLOW_SERVER_LISTINGS", "PARTICLE_VISIBILITY"}) {
                    try {
                        com.destroystokyo.paper.ClientOption<?> o = (com.destroystokyo.paper.ClientOption<?>) com.destroystokyo.paper.ClientOption.class.getField(n).get(null);
                        out.put(o, Ops36.clientOption(info, o));
                    } catch (ReflectiveOperationException e) {
                        return null;
                    }
                }
                return out;
            }
            if (a.startsWith("#brokenblock:")) {
                String[] p = a.substring(13).split(java.util.regex.Pattern.quote("|"), 5);
                final RzmcBlock live = new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]));
                final org.bukkit.block.data.BlockData frozen = org.bukkit.Bukkit.createBlockData(p[4]);
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {org.bukkit.block.Block.class}, (proxy, m, args) -> {
                    switch (m.getName()) {
                        case "getType":
                            return frozen.getMaterial();
                        case "getBlockData":
                            return frozen.clone();
                        case "isEmpty":
                            return frozen.getMaterial().isAir();
                        case "hashCode":
                            return live.hashCode();
                        case "equals":
                            return proxy == args[0];
                        case "toString":
                            return "FrozenBlock{" + live + "," + frozen.getAsString() + "}";
                        default:
                            try {
                                return m.invoke(live, args);
                            } catch (java.lang.reflect.InvocationTargetException e) {
                                throw e.getCause();
                            }
                    }
                });
            }
            if (a.startsWith("#mapview:")) {
                return World36.getMap(Integer.parseInt(a.substring(9)));
            }
            if (a.startsWith("#menuinv:")) {
                return Ops36.menuInventory(Rzmc.server().getPlayer(java.util.UUID.fromString(a.substring(9))), type);
            }
            if (a.startsWith("#stonerecipe:")) {
                String[] p = a.substring(13).split(java.util.regex.Pattern.quote("|"));
                org.bukkit.inventory.ItemStack result = new org.bukkit.inventory.ItemStack(Materials.fromKey(p[1]), Integer.parseInt(p[2]));
                return new org.bukkit.inventory.StonecuttingRecipe(org.bukkit.NamespacedKey.fromString(p[0]), result, Materials.fromKey(p[3]));
            }
            if (a.startsWith("#dragonbattle:")) {
                return World36.dragonBattle(Rzmc.world(a.substring(14)));
            }
            if (a.startsWith("#border:")) {
                return Rzmc.world(a.substring(8)).getWorldBorder();
            }
            if (a.startsWith("#raid:")) {
                String[] p = a.substring(6).split("\u0002", -1);
                final int id = Integer.parseInt(p[0]);
                final boolean started = Boolean.parseBoolean(p[1]);
                final long ticks = Long.parseLong(p[2]);
                final int omen = Integer.parseInt(p[3]);
                final org.bukkit.Raid.RaidStatus status = org.bukkit.Raid.RaidStatus.valueOf(p[4]);
                final int spawned = Integer.parseInt(p[5]);
                final int groups = Integer.parseInt(p[6]);
                final int waves = Integer.parseInt(p[7]);
                final float health = Float.parseFloat(p[8]);
                final org.bukkit.Location loc = new org.bukkit.Location(Rzmc.world(p[9]), Integer.parseInt(p[10]), Integer.parseInt(p[11]), Integer.parseInt(p[12]));
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {org.bukkit.Raid.class}, (proxy, m, args) -> switch (m.getName()) {
                    case "getId" -> id;
                    case "isStarted" -> started;
                    case "getActiveTicks" -> ticks;
                    case "getBadOmenLevel" -> omen;
                    case "getStatus" -> status;
                    case "getSpawnedGroups" -> spawned;
                    case "getTotalGroups" -> groups;
                    case "getTotalWaves" -> waves;
                    case "getTotalHealth" -> health;
                    case "getLocation" -> loc.clone();
                    case "getHeroes" -> new java.util.HashSet<java.util.UUID>();
                    case "getRaiders" -> new ArrayList<org.bukkit.entity.Raider>();
                    case "hashCode" -> id;
                    case "equals" -> proxy == args[0];
                    case "toString" -> "Raid#" + id;
                    default -> null;
                });
            }
            if (a.startsWith("#adv:")) {
                final org.bukkit.NamespacedKey key = org.bukkit.NamespacedKey.fromString(a.substring(5));
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {org.bukkit.advancement.Advancement.class}, (proxy, m, args) -> switch (m.getName()) {
                    case "getKey", "key" -> key;
                    case "getCriteria" -> new java.util.HashSet<String>();
                    case "getRoot" -> proxy;
                    case "getChildren" -> new java.util.ArrayList<>();
                    case "hashCode" -> key.hashCode();
                    case "equals" -> proxy == args[0];
                    case "toString" -> "Advancement[" + key + "]";
                    default -> Bag.defaultFor(m.getReturnType());
                });
            }
            if (a.startsWith("#slots:")) {
                Map<Integer, org.bukkit.inventory.ItemStack> out = new LinkedHashMap<>();
                String body = a.substring(7);
                if (!body.isEmpty()) {
                    for (String one : body.split("")) {
                        String[] p = one.split("\u0002", 2);
                        out.put(Integer.parseInt(p[0]), (org.bukkit.inventory.ItemStack) Wire.decode(p[1], org.bukkit.inventory.ItemStack.class, null));
                    }
                }
                return out;
            }
            if (a.startsWith("#offers:")) {
                String[] parts = a.substring(8).split(";", -1);
                org.bukkit.enchantments.EnchantmentOffer[] out = new org.bukkit.enchantments.EnchantmentOffer[parts.length];
                for (int i = 0; i < parts.length; i++) {
                    if (parts[i].isEmpty()) {
                        continue;
                    }
                    String[] p = parts[i].split("\\|");
                    org.bukkit.enchantments.Enchantment e = org.bukkit.Registry.ENCHANTMENT.get(org.bukkit.NamespacedKey.fromString(p[0]));
                    if (e != null) {
                        out[i] = new org.bukkit.enchantments.EnchantmentOffer(e, Integer.parseInt(p[1]), Integer.parseInt(p[2]));
                    }
                }
                return out;
            }
            if (a.startsWith("#enchmap:")) {
                Map<org.bukkit.enchantments.Enchantment, Integer> out = new LinkedHashMap<>();
                String body = a.substring(9);
                if (!body.isEmpty()) {
                    for (String one : body.split(";")) {
                        String[] p = one.split("=");
                        org.bukkit.enchantments.Enchantment e = org.bukkit.Registry.ENCHANTMENT.get(org.bukkit.NamespacedKey.fromString(p[0]));
                        if (e != null) {
                            out.put(e, Integer.parseInt(p[1]));
                        }
                    }
                }
                return out;
            }
            if (a.startsWith("#bsnap:")) {
                String[] p = a.substring(7).split("\\|", 5);
                org.bukkit.block.BlockState st = new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3])).getState();
                st.setBlockData(org.bukkit.Bukkit.createBlockData(p[4]));
                return st;
            }
            if (a.equals("#serverlinks")) {
                return Server35.detachedLinks();
            }
            if (a.startsWith("#conn:")) {
                if (!type.isInterface()) {
                    return null;
                }
                String[] p = a.substring(6).split("\\|", 3);
                final java.util.UUID id = java.util.UUID.fromString(p[0]);
                final String nm = p[1];
                final String addr = p.length > 2 ? p[2] : "127.0.0.1";
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {type}, (proxy, m, args) -> {
                    switch (m.getName()) {
                        case "getProfile", "getAuthenticatedProfile", "getUnsafeProfile":
                            try {
                                return Rzmc.server().createProfile(id, nm);
                            } catch (RuntimeException e) {
                                return null;
                            }
                        case "isConnected":
                            return true;
                        case "getAddress", "getClientAddress":
                            return new java.net.InetSocketAddress(addr, 25565);
                        case "getAudience":
                            org.bukkit.entity.Player pl = Rzmc.server().getPlayer(id);
                            return pl != null ? pl : net.kyori.adventure.audience.Audience.empty();
                        case "hashCode":
                            return id.hashCode();
                        case "equals":
                            return proxy == args[0];
                        case "toString":
                            return "Connection[" + nm + "]";
                        default:
                            return Bag.defaultFor(m.getReturnType());
                    }
                });
            }
            if (a.startsWith("#bedaction:")) {
                final String problem = a.substring(11);
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {io.papermc.paper.block.bed.BedEnterAction.class}, (proxy, m, args) -> {
                    switch (m.getName()) {
                        case "canSleep", "canSetSpawn":
                            return io.papermc.paper.block.bed.BedRuleResult.NEVER;
                        case "problem":
                            return switch (problem) {
                                case "TOO_FAR_AWAY" -> io.papermc.paper.block.bed.BedEnterProblem.TOO_FAR_AWAY;
                                case "OBSTRUCTED" -> io.papermc.paper.block.bed.BedEnterProblem.OBSTRUCTED;
                                case "NOT_SAFE" -> io.papermc.paper.block.bed.BedEnterProblem.NOT_SAFE;
                                case "EXPLOSION" -> io.papermc.paper.block.bed.BedEnterProblem.EXPLOSION;
                                default -> io.papermc.paper.block.bed.BedEnterProblem.OTHER;
                            };
                        case "hashCode":
                            return problem.hashCode();
                        case "equals":
                            return proxy == args[0];
                        case "toString":
                            return "BedEnterAction[" + problem + "]";
                        default:
                            return null;
                    }
                });
            }
            if (a.startsWith("#input:")) {
                final int f = Integer.parseInt(a.substring(7));
                return new org.bukkit.Input() {
                    public boolean isForward() { return (f & 1) != 0; }
                    public boolean isBackward() { return (f & 2) != 0; }
                    public boolean isLeft() { return (f & 4) != 0; }
                    public boolean isRight() { return (f & 8) != 0; }
                    public boolean isJump() { return (f & 16) != 0; }
                    public boolean isSneak() { return (f & 32) != 0; }
                    public boolean isSprint() { return (f & 64) != 0; }
                };
            }
            if (a.startsWith("#note:")) {
                return new org.bukkit.Note(Integer.parseInt(a.substring(6)));
            }
            if (a.startsWith("#loottable:")) {
                org.bukkit.NamespacedKey lk = org.bukkit.NamespacedKey.fromString(a.substring(11));
                org.bukkit.loot.LootTable lt = org.bukkit.Bukkit.getLootTable(lk);
                if (lt != null) {
                    return lt;
                }
                final org.bukkit.NamespacedKey fk = lk;
                return java.lang.reflect.Proxy.newProxyInstance(GenericEvents.class.getClassLoader(), new Class<?>[] {org.bukkit.loot.LootTable.class}, (proxy, m, args) -> switch (m.getName()) {
                    case "getKey" -> fk;
                    case "key" -> fk;
                    case "hashCode" -> fk.hashCode();
                    case "equals" -> proxy == args[0];
                    case "toString" -> "LootTable{" + fk + "}";
                    case "populateLoot" -> new ArrayList<org.bukkit.inventory.ItemStack>();
                    default -> Bag.defaultFor(m.getReturnType());
                });
            }
            if (a.startsWith("#lootctx:")) {
                String[] p = a.substring(9).split("\\|", -1);
                org.bukkit.Location where = new org.bukkit.Location(Rzmc.world(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]));
                org.bukkit.loot.LootContext.Builder b = new org.bukkit.loot.LootContext.Builder(where);
                b.luck(Float.parseFloat(p[4]));
                if (!p[5].isEmpty()) {
                    org.bukkit.entity.Entity k = Rzmc.anyEntity(java.util.UUID.fromString(p[5]));
                    if (k instanceof org.bukkit.entity.HumanEntity he) {
                        b.killer(he);
                    }
                }
                return b.build();
            }
            if (a.startsWith("#items:")) {
                List<Object> out = new ArrayList<>();
                String body = a.substring(7);
                if (!body.isEmpty()) {
                    for (String j : body.split("\u0002")) {
                        out.add(ItemCodec.fromJson(j));
                    }
                }
                return out;
            }
            if (a.startsWith("#blockholder:")) {
                String[] p = a.substring(13).split("\\|");
                org.bukkit.block.BlockState st = new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3])).getState();
                return st instanceof org.bukkit.inventory.InventoryHolder h && type.isInstance(h) ? h : null;
            }
            if (a.startsWith("#entholder:")) {
                org.bukkit.entity.Entity e = Rzmc.anyEntity(java.util.UUID.fromString(a.substring(11)));
                return e instanceof org.bukkit.inventory.InventoryHolder h && type.isInstance(h) ? h : null;
            }
            if (a.startsWith("#bdata:")) {
                return org.bukkit.Bukkit.createBlockData(a.substring(7));
            }
            if (a.startsWith("#empty:")) {
                if (type.isAssignableFrom(java.util.ArrayList.class)) {
                    return new ArrayList<>();
                }
                if (type.isAssignableFrom(java.util.HashMap.class)) {
                    return new java.util.HashMap<>();
                }
            }
        } catch (RuntimeException ignored) {
        }
        return null;
    }

    private static Object[] decodeFor(Constructor<?> k, String[] args) {
        Class<?>[] pt = k.getParameterTypes();
        Object[] out = new Object[pt.length];
        for (int i = 0; i < pt.length; i++) {
            String a = args[i];
            if (a.equals("n")) {
                if (pt[i].isPrimitive()) {
                    return null;
                }
                out[i] = null;
                continue;
            }
            Object v = a.startsWith("#") ? special(a, pt[i]) : Wire.decode(a, pt[i], null);
            if (v instanceof org.bukkit.block.Block bk) {
                if (org.bukkit.block.BlockState.class.isAssignableFrom(pt[i])) {
                    v = bk.getState();
                } else if (org.bukkit.block.data.BlockData.class.isAssignableFrom(pt[i])) {
                    v = bk.getBlockData();
                }
            }
            if (v == null && pt[i].isPrimitive()) {
                return null;
            }
            if (v != null && !box(pt[i]).isInstance(v)) {
                return null;
            }
            out[i] = v;
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    public static int fire(String name, String[] args, String[] changesOut) {
        List<Class<?>> targets = findAll(name);
        if (targets.isEmpty()) {
            Rzmc.logServer(3, "Unknown event class " + name);
            return 0;
        }
        if (targets.size() == 1) {
            return fireOne(targets.get(0), name, args, changesOut);
        }
        int flags = 0;
        List<String> merged = new ArrayList<>();
        for (Class<?> c : targets) {
            if (!Rzmc.pluginManager().hasListeners((Class<? extends Event>) c)) {
                continue;
            }
            String[] one = new String[1];
            int f = fireOne(c, name, args, one);
            flags |= f & Ev.CANCELLED;
            if (one[0] != null && !one[0].isEmpty()) {
                for (String part : one[0].split("")) {
                    String key = part.split("=", 2)[0];
                    boolean dup = false;
                    for (String m : merged) {
                        if (m.split("=", 2)[0].equals(key)) {
                            dup = true;
                            break;
                        }
                    }
                    if (!dup) {
                        merged.add(part);
                    }
                }
            }
        }
        changesOut[0] = String.join("", merged);
        return merged.isEmpty() ? flags : flags | Ev.HAS_STRING;
    }

    private static String uuids(java.util.Collection<? extends org.bukkit.entity.Entity> c) {
        StringBuilder sb = new StringBuilder();
        for (org.bukkit.entity.Entity e : c) {
            if (sb.length() > 0) {
                sb.append(',');
            }
            sb.append(e.getUniqueId());
        }
        return sb.toString();
    }

    private static int fireOne(Class<?> c, String name, String[] args, String[] changesOut) {
        Object event = null;
        for (Constructor<?> k : c.getConstructors()) {
            if (k.getParameterCount() != args.length) {
                continue;
            }
            Object[] decoded = decodeFor(k, args);
            if (decoded == null) {
                continue;
            }
            try {
                event = k.newInstance(decoded);
                break;
            } catch (ReflectiveOperationException | RuntimeException e) {
                Rzmc.logServer(3, "Could not construct " + name + ": " + e + (e.getCause() == null ? "" : " caused by " + e.getCause() + (e.getCause().getStackTrace().length > 0 ? " at " + e.getCause().getStackTrace()[0] : "")));
            }
        }
        if (event == null) {
            StringBuilder why = new StringBuilder();
            for (Constructor<?> k : c.getConstructors()) {
                if (k.getParameterCount() == args.length) {
                    why.append(" [");
                    Class<?>[] pt = k.getParameterTypes();
                    for (int q = 0; q < pt.length; q++) {
                        Object dv = args[q].startsWith("#") ? special(args[q], pt[q]) : Wire.decode(args[q], pt[q], null);
                        why.append(pt[q].getSimpleName()).append("<-").append(dv == null ? "null" : dv.getClass().getSimpleName()).append(' ');
                    }
                    why.append("]");
                }
            }
            Rzmc.logServer(3, "No matching constructor for " + name + " with " + args.length + " arguments" + why);
            return 0;
        }
        List<Method[]> pairs = pairs(c);
        String[] before = new String[pairs.size()];
        for (int i = 0; i < before.length; i++) {
            try {
                before[i] = Wire.encode(pairs.get(i)[0].invoke(event));
            } catch (ReflectiveOperationException | RuntimeException e) {
                before[i] = null;
            }
        }
        String[] signBefore = event instanceof org.bukkit.event.block.SignChangeEvent sce ? sce.getLines().clone() : null;
        Rzmc.pluginManager().callEvent((Event) event);
        List<String> changes = new ArrayList<>();
        if (signBefore != null) {
            String[] now = ((org.bukkit.event.block.SignChangeEvent) event).getLines();
            if (!java.util.Arrays.equals(signBefore, now)) {
                changes.add("Lines=" + String.join("\u0002", now));
            }
        }
        for (int i = 0; i < before.length; i++) {
            try {
                String now = Wire.encode(pairs.get(i)[0].invoke(event));
                if (before[i] != null && !before[i].equals(now)) {
                    String n = pairs.get(i)[0].getName();
                    String base = n.startsWith("get") ? n.substring(3) : n.substring(2);
                    changes.add(base + "=" + now);
                }
            } catch (ReflectiveOperationException | RuntimeException ignored) {
            }
        }
        if (event instanceof org.bukkit.event.world.LootGenerateEvent lge) {
            StringBuilder sb = new StringBuilder();
            for (org.bukkit.inventory.ItemStack it : lge.getLoot()) {
                if (it != null && !it.getType().isAir()) {
                    if (sb.length() > 0) {
                        sb.append('\u0002');
                    }
                    sb.append(ItemCodec.itemJson(it));
                }
            }
            changes.add("Loot=" + sb);
        }
        if (event instanceof org.bukkit.event.entity.PiglinBarterEvent pbe) {
            StringBuilder sb = new StringBuilder();
            for (org.bukkit.inventory.ItemStack it : pbe.getOutcome()) {
                if (it != null && !it.getType().isAir()) {
                    if (sb.length() > 0) {
                        sb.append('\u0002');
                    }
                    sb.append(ItemCodec.itemJson(it));
                }
            }
            changes.add("Outcome=" + sb);
        }
        if (event instanceof org.bukkit.event.block.BlockDropItemEvent bde) {
            StringBuilder sb = new StringBuilder();
            for (org.bukkit.entity.Item it : bde.getItems()) {
                if (sb.length() > 0) {
                    sb.append(',');
                }
                sb.append(it.getUniqueId());
            }
            changes.add("Items=" + sb);
        }
        if (event instanceof io.papermc.paper.event.connection.PlayerConnectionValidateLoginEvent ve && !ve.isAllowed()) {
            changes.add("KickMessage=" + Wire.encode(ve.getKickMessage()));
        }
        if (event instanceof org.bukkit.event.player.PlayerCommandSendEvent cse) {
            changes.add("Commands=" + String.join("\u0002", cse.getCommands()));
        }
        if (event instanceof org.bukkit.event.server.TabCompleteEvent tce) {
            changes.add("Completions=" + String.join("\u0002", tce.getCompletions()));
        }
        if (event instanceof com.destroystokyo.paper.event.server.AsyncTabCompleteEvent ace) {
            changes.add("Completions=" + String.join("\u0002", ace.getCompletions()));
        }
        if (event instanceof org.bukkit.event.player.PlayerLinksSendEvent) {
            String lj = Server35.detachedJson();
            if (lj != null) {
                changes.add("Links=" + lj);
            }
        }
        if (event instanceof org.bukkit.event.block.BlockDispenseLootEvent bdl) {
            StringBuilder sb = new StringBuilder();
            List<org.bukkit.inventory.ItemStack> dl = bdl.getDispensedLoot();
            if (dl != null) {
                for (org.bukkit.inventory.ItemStack it : dl) {
                    if (it != null && !it.getType().isAir()) {
                        if (sb.length() > 0) {
                            sb.append('');
                        }
                        sb.append(ItemCodec.itemJson(it));
                    }
                }
            }
            changes.add("Loot=" + sb);
        }
        if (event instanceof io.papermc.paper.event.entity.WaterBottleSplashEvent wbs) {
            changes.add("ToDamage=" + uuids(wbs.getToDamage()));
            changes.add("ToExtinguish=" + uuids(wbs.getToExtinguish()));
            changes.add("ToRehydrate=" + uuids(wbs.getToRehydrate()));
        } else if (event instanceof org.bukkit.event.entity.PotionSplashEvent pse) {
            StringBuilder sb = new StringBuilder();
            for (org.bukkit.entity.LivingEntity le : pse.getAffectedEntities()) {
                sb.append(le.getUniqueId()).append('=').append(pse.getIntensity(le)).append(',');
            }
            changes.add("Affected=" + sb);
        }
        changesOut[0] = String.join("\u0001", changes);
        int flags = event instanceof Cancellable cc && cc.isCancelled() ? Ev.CANCELLED : 0;
        return changes.isEmpty() ? flags : flags | Ev.HAS_STRING;
    }
}
