package dev.rzmc.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;
import org.bukkit.DyeColor;
import org.bukkit.Material;
import org.bukkit.block.BlockState;
import org.bukkit.block.sign.Side;
import org.bukkit.block.sign.SignSide;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;

public final class TileStates {
    private static final Map<String, String> BY_MATERIAL = new ConcurrentHashMap<>();
    private static final Map<Class<?>, Map<String, Method>> LOOKUP = new ConcurrentHashMap<>();

    private TileStates() {
    }

    static String interfaceFor(Material m) {
        String n = m.name();
        if (n.endsWith("_WALL_HANGING_SIGN") || n.endsWith("_HANGING_SIGN")) {
            return "HangingSign";
        }
        if (n.endsWith("_SIGN")) {
            return "Sign";
        }
        if (n.endsWith("_BED")) {
            return "Bed";
        }
        if (n.endsWith("SHULKER_BOX")) {
            return "ShulkerBox";
        }
        if (n.endsWith("_BANNER")) {
            return "Banner";
        }
        if (n.endsWith("_HEAD") || n.endsWith("_SKULL")) {
            return "Skull";
        }
        return switch (n) {
            case "CHEST", "TRAPPED_CHEST" -> "Chest";
            case "ENDER_CHEST" -> "EnderChest";
            case "BARREL" -> "Barrel";
            case "FURNACE" -> "Furnace";
            case "BLAST_FURNACE" -> "BlastFurnace";
            case "SMOKER" -> "Smoker";
            case "HOPPER" -> "Hopper";
            case "DISPENSER" -> "Dispenser";
            case "DROPPER" -> "Dropper";
            case "BREWING_STAND" -> "BrewingStand";
            case "BEACON" -> "Beacon";
            case "SPAWNER" -> "CreatureSpawner";
            case "JUKEBOX" -> "Jukebox";
            case "LECTERN" -> "Lectern";
            case "COMMAND_BLOCK", "CHAIN_COMMAND_BLOCK", "REPEATING_COMMAND_BLOCK" -> "CommandBlock";
            case "ENCHANTING_TABLE" -> "EnchantingTable";
            case "DAYLIGHT_DETECTOR" -> "DaylightDetector";
            case "CAMPFIRE", "SOUL_CAMPFIRE" -> "Campfire";
            case "BELL" -> "Bell";
            case "CONDUIT" -> "Conduit";
            case "COMPARATOR" -> "Comparator";
            case "SCULK_SENSOR" -> "SculkSensor";
            case "CALIBRATED_SCULK_SENSOR" -> "CalibratedSculkSensor";
            case "SCULK_SHRIEKER" -> "SculkShrieker";
            case "SCULK_CATALYST" -> "SculkCatalyst";
            case "CHISELED_BOOKSHELF" -> "ChiseledBookshelf";
            case "DECORATED_POT" -> "DecoratedPot";
            case "CRAFTER" -> "Crafter";
            case "TRIAL_SPAWNER" -> "TrialSpawner";
            case "VAULT" -> "Vault";
            case "SUSPICIOUS_SAND", "SUSPICIOUS_GRAVEL" -> "BrushableBlock";
            case "STRUCTURE_BLOCK" -> "Structure";
            case "JIGSAW" -> "Jigsaw";
            case "END_GATEWAY" -> "EndGateway";
            case "BEE_NEST", "BEEHIVE" -> "Beehive";
            case "CREAKING_HEART" -> "CreakingHeart";
            default -> null;
        };
    }

    public static BlockState of(RzmcBlock block, int state) {
        RzmcBlockState base = new RzmcBlockState(block, state);
        String simple = interfaceFor(base.getType());
        if (simple == null) {
            return base;
        }
        Class<?> iface;
        try {
            iface = Class.forName("org.bukkit.block." + simple);
        } catch (ClassNotFoundException e) {
            return base;
        }
        return (BlockState) Proxy.newProxyInstance(TileStates.class.getClassLoader(), new Class<?>[] {iface}, new Handler(block, base, simple, iface));
    }

    private static Method find(Class<?> c, Method m) {
        String key = m.getName() + java.util.Arrays.toString(m.getParameterTypes());
        Map<String, Method> map = LOOKUP.computeIfAbsent(c, k -> new ConcurrentHashMap<>());
        Method cached = map.get(key);
        if (cached != null) {
            return cached;
        }
        try {
            Method found = c.getMethod(m.getName(), m.getParameterTypes());
            if (!java.lang.reflect.Modifier.isAbstract(found.getModifiers())) {
                map.put(key, found);
                return found;
            }
        } catch (NoSuchMethodException ignored) {
        }
        return null;
    }

    private static final class Handler implements InvocationHandler {
        private final RzmcBlock block;
        private final RzmcBlockState base;
        private final String simple;
        private final Class<?> iface;
        private final String[] pos;
        private final SignData[] sides = new SignData[2];
        private BlockInventory inventory;
        private boolean waxed;

        Handler(RzmcBlock block, RzmcBlockState base, String simple, Class<?> iface) {
            this.block = block;
            this.base = base;
            this.simple = simple;
            this.iface = iface;
            this.pos = new String[] {block.getWorld().getName(), Integer.toString(block.getX()), Integer.toString(block.getY()), Integer.toString(block.getZ())};
        }

        private boolean isSign() {
            return simple.equals("Sign") || simple.equals("HangingSign");
        }

        private SignData side(Side s) {
            int i = s == Side.FRONT ? 0 : 1;
            if (sides[i] == null) {
                sides[i] = SignData.load(pos, s);
            }
            return sides[i];
        }

        private Inventory inv() {
            if (inventory == null) {
                inventory = new BlockInventory(block, simple);
            }
            return inventory;
        }

        @Override
        public Object invoke(Object proxy, Method m, Object[] args) throws Throwable {
            String n = m.getName();
            if (m.getDeclaringClass() == Object.class) {
                return switch (n) {
                    case "hashCode" -> block.hashCode();
                    case "equals" -> args[0] != null && Proxy.isProxyClass(args[0].getClass()) && args[0].toString().equals(proxy.toString());
                    default -> "CraftBlockState{" + simple + "," + block.getX() + "," + block.getY() + "," + block.getZ() + "}";
                };
            }
            if (n.equals("copy")) {
                if (args == null || args.length == 0) {
                    return of(block, base.stateValue());
                }
                org.bukkit.Location l = (org.bukkit.Location) args[0];
                return of(new RzmcBlock((RzmcWorld) l.getWorld(), l.getBlockX(), l.getBlockY(), l.getBlockZ()), base.stateValue());
            }
            if (n.equals("getPersistentDataContainer")) {
                return RzmcPdc.holder("block", String.join("|", pos));
            }
            if (isSign()) {
                switch (n) {
                    case "getLine":
                    case "setLine":
                    case "line":
                    case "lines":
                    case "getLines":
                    case "isGlowingText":
                    case "setGlowingText":
                    case "getColor":
                    case "setColor":
                    case "getTargetSide":
                        return signSide(proxy, m, args, Side.FRONT, 0);
                    case "getSide":
                        return signSideProxy((Side) args[0]);
                    case "getInteractableSideFor":
                        return signSideProxy(Side.FRONT);
                    case "isWaxed":
                        return waxed || Ops.flag("block.sign.waxed", pos);
                    case "setWaxed":
                        waxed = (Boolean) args[0];
                        return null;
                    case "isEditable":
                        return !waxed;
                    case "setEditable":
                        waxed = !(Boolean) args[0];
                        return null;
                    case "update": {
                        for (int i = 0; i < 2; i++) {
                            if (sides[i] != null) {
                                sides[i].save(pos, i == 0 ? Side.FRONT : Side.BACK);
                            }
                        }
                        Ops.call("block.sign.waxed.set", pos[0], pos[1], pos[2], pos[3], Boolean.toString(waxed));
                        return true;
                    }
                    default:
                        break;
                }
            }
            if (n.equals("getInventory") || n.equals("getBlockInventory") || n.equals("getSnapshotInventory")) {
                if (java.util.Set.of("Chest", "Barrel", "Furnace", "BlastFurnace", "Smoker", "Hopper", "Dispenser", "Dropper", "BrewingStand", "ShulkerBox", "Beacon", "Lectern", "Jukebox", "EnderChest", "Crafter", "ChiseledBookshelf", "DecoratedPot").contains(simple)) {
                    return inv();
                }
            }
            Method target = find(RzmcBlockState.class, m);
            if (target != null) {
                try {
                    return target.invoke(base, args);
                } catch (InvocationTargetException e) {
                    throw e.getCause();
                }
            }
            if (m.isDefault()) {
                return InvocationHandler.invokeDefault(proxy, m, args);
            }
            Class<?> rt = m.getReturnType();
            Class<?> elem = null;
            if (m.getGenericReturnType() instanceof java.lang.reflect.ParameterizedType pt && pt.getActualTypeArguments().length == 1 && pt.getActualTypeArguments()[0] instanceof Class<?> c) {
                elem = c;
            }
            String sig = iface.getSimpleName() + "#" + n;
            Object r = Props.forward("block|" + String.join("|", pos), n, sig, args == null ? new Object[0] : args, rt, elem);
            if (rt == void.class) {
                return null;
            }
            if (rt.isPrimitive() && r == null) {
                return Bag.defaultFor(rt);
            }
            if (n.equals("update") && rt == boolean.class) {
                return true;
            }
            return r;
        }

        private Object signSide(Object proxy, Method m, Object[] args, Side side, int unused) throws Throwable {
            Object ss = signSideProxy(side);
            Method target = SignSide.class.getMethod(m.getName(), m.getParameterTypes());
            try {
                return target.invoke(ss, args);
            } catch (InvocationTargetException e) {
                throw e.getCause();
            }
        }

        private SignSide signSideProxy(Side s) {
            SignData d = side(s);
            return (SignSide) Proxy.newProxyInstance(TileStates.class.getClassLoader(), new Class<?>[] {SignSide.class}, (p, m, a) -> {
                switch (m.getName()) {
                    case "getLine":
                        return LegacyComponentSerializer.legacySection().serialize(d.lines[(Integer) a[0]]);
                    case "setLine":
                        d.lines[(Integer) a[0]] = LegacyComponentSerializer.legacySection().deserialize((String) a[1]);
                        return null;
                    case "line":
                        if (a.length == 1) {
                            return d.lines[(Integer) a[0]];
                        }
                        d.lines[(Integer) a[0]] = (Component) a[1];
                        return null;
                    case "lines":
                        return new ArrayList<>(java.util.Arrays.asList(d.lines));
                    case "getLines": {
                        String[] out = new String[4];
                        for (int i = 0; i < 4; i++) {
                            out[i] = LegacyComponentSerializer.legacySection().serialize(d.lines[i]);
                        }
                        return out;
                    }
                    case "isGlowingText":
                        return d.glow;
                    case "setGlowingText":
                        d.glow = (Boolean) a[0];
                        return null;
                    case "getColor":
                        return d.color;
                    case "setColor":
                        d.color = (DyeColor) a[0];
                        return null;
                    case "toString":
                        return "CraftSignSide{" + s + "}";
                    case "hashCode":
                        return System.identityHashCode(p);
                    case "equals":
                        return p == a[0];
                    default:
                        return Props.soft("SignSide#" + m.getName(), m.getReturnType());
                }
            });
        }
    }

    static final class SignData {
        Component[] lines = {Component.empty(), Component.empty(), Component.empty(), Component.empty()};
        DyeColor color = DyeColor.BLACK;
        boolean glow;

        static SignData load(String[] pos, Side side) {
            SignData d = new SignData();
            String r = Ops.call("block.sign.get", pos[0], pos[1], pos[2], pos[3], side.name());
            if (r == null || r.isEmpty()) {
                return d;
            }
            try {
                JsonObject o = JsonParser.parseString(r).getAsJsonObject();
                JsonArray a = o.getAsJsonArray("lines");
                for (int i = 0; i < 4 && i < a.size(); i++) {
                    d.lines[i] = RzmcItemMeta.GSON.deserialize(a.get(i).toString());
                }
                if (o.has("color")) {
                    d.color = DyeColor.valueOf(o.get("color").getAsString().toUpperCase(Locale.ROOT));
                }
                d.glow = o.has("glow") && o.get("glow").getAsBoolean();
            } catch (RuntimeException ignored) {
            }
            return d;
        }

        void save(String[] pos, Side side) {
            JsonObject o = new JsonObject();
            JsonArray a = new JsonArray();
            for (Component c : lines) {
                a.add(JsonParser.parseString(RzmcItemMeta.GSON.serialize(c)));
            }
            o.add("lines", a);
            o.addProperty("color", color.name().toLowerCase(Locale.ROOT));
            o.addProperty("glow", glow);
            Ops.call("block.sign.set", pos[0], pos[1], pos[2], pos[3], side.name(), o.toString());
        }
    }

    static final class BlockInventory extends RzmcInventory {
        private final RzmcBlock block;

        BlockInventory(RzmcBlock block, String simple) {
            super(null, org.bukkit.event.inventory.InventoryType.CHEST, sizeFor(simple), null);
            this.block = block;
            setLocation(block.getLocation());
        }

        static int sizeFor(String simple) {
            return switch (simple) {
                case "Chest", "Barrel", "EnderChest", "ShulkerBox" -> 27;
                case "Furnace", "BlastFurnace", "Smoker" -> 3;
                case "Hopper", "BrewingStand" -> 5;
                case "Dispenser", "Dropper", "Crafter" -> 9;
                case "Beacon", "Lectern", "Jukebox", "DecoratedPot" -> 1;
                case "ChiseledBookshelf" -> 6;
                default -> 27;
            };
        }

        private String[] pos() {
            return new String[] {block.getWorld().getName(), Integer.toString(block.getX()), Integer.toString(block.getY()), Integer.toString(block.getZ())};
        }

        @Override
        public void refresh() {
            String[] p = pos();
            String r = Ops.call("container.read", p[0], p[1], p[2], p[3]);
            if (r != null && !r.isEmpty()) {
                List<ItemStack> l = ItemCodec.listFromJson(r);
                if (l.size() != items.length) {
                    items = new ItemStack[l.size()];
                }
                for (int i = 0; i < items.length; i++) {
                    items[i] = l.get(i);
                }
            }
        }

        @Override
        protected void changed(int slot) {
            String[] p = pos();
            Ops.call("container.slot", p[0], p[1], p[2], p[3], Integer.toString(slot), items[slot] == null ? "" : ItemCodec.itemJson(items[slot]));
        }
    }
}
