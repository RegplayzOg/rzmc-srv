package dev.rzmc.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.File;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.net.URI;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer;

public final class Server35 {
    private Server35() {
    }

    private static Object proxy(Class<?> type, InvocationHandler h) {
        return Proxy.newProxyInstance(Server35.class.getClassLoader(), new Class<?>[] {type}, (p, m, a) -> {
            switch (m.getName()) {
                case "hashCode":
                    if (m.getParameterCount() == 0) {
                        return System.identityHashCode(p);
                    }
                    break;
                case "equals":
                    if (m.getParameterCount() == 1) {
                        return p == a[0];
                    }
                    break;
                case "toString":
                    if (m.getParameterCount() == 0) {
                        return type.getSimpleName() + "@" + Integer.toHexString(System.identityHashCode(p));
                    }
                    break;
                default:
                    break;
            }
            return h.invoke(p, m, a);
        });
    }

    private static String tick(String... args) {
        return Natives.op("server.tick", args);
    }

    public static org.bukkit.ServerTickManager tickManager() {
        return (org.bukkit.ServerTickManager) proxy(org.bukkit.ServerTickManager.class, (p, m, a) -> {
            switch (m.getName()) {
                case "isRunningNormally":
                    return "z1".equals(tick("normal"));
                case "isStepping":
                    return "z1".equals(tick("stepping"));
                case "isSprinting":
                    return "z1".equals(tick("sprinting"));
                case "isFrozen":
                    return "z1".equals(tick("frozen"));
                case "setFrozen":
                    tick("set_frozen", String.valueOf(a[0]));
                    return null;
                case "getTickRate": {
                    String r = tick("rate");
                    return r == null || r.length() < 2 ? 20.0f : Float.parseFloat(r.substring(1));
                }
                case "setTickRate":
                    tick("set_rate", String.valueOf(a[0]));
                    return null;
                case "requestGameToSprint":
                    return "z1".equals(tick("sprint", String.valueOf(a[0])));
                case "stopSprinting":
                    return "z1".equals(tick("stop_sprint"));
                case "stepGameIfFrozen":
                case "requestGameToStep":
                    return "z1".equals(tick("step", String.valueOf(a[0])));
                case "stopStepping":
                    return "z1".equals(tick("stop_step"));
                case "getFrozenTicksToRun": {
                    String r = tick("steps");
                    return r == null || r.length() < 2 ? 0 : Integer.parseInt(r.substring(1));
                }
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    private static final java.util.concurrent.atomic.AtomicReference<List<Object[]>> LINKS = new java.util.concurrent.atomic.AtomicReference<>();
    private static final org.bukkit.ServerLinks.Type[] KINDS = org.bukkit.ServerLinks.Type.values();

    private static List<Object[]> links() {
        List<Object[]> l = LINKS.get();
        if (l != null) {
            return l;
        }
        l = new ArrayList<>();
        String r = Natives.op("server.links.get", new String[0]);
        if (r != null && !r.isEmpty()) {
            for (JsonElement e : JsonParser.parseString(r).getAsJsonArray()) {
                JsonObject o = e.getAsJsonObject();
                org.bukkit.ServerLinks.Type t = o.get("type").isJsonNull() ? null : KINDS[o.get("type").getAsInt()];
                l.add(new Object[] {t, o.get("label").getAsString(), URI.create(o.get("url").getAsString())});
            }
        }
        LINKS.set(l);
        return l;
    }

    private static void pushLinks() {
        JsonArray arr = new JsonArray();
        for (Object[] row : links()) {
            JsonObject o = new JsonObject();
            org.bukkit.ServerLinks.Type t = (org.bukkit.ServerLinks.Type) row[0];
            if (t == null) {
                o.add("type", com.google.gson.JsonNull.INSTANCE);
            } else {
                o.addProperty("type", t.ordinal());
            }
            o.addProperty("label", (String) row[1]);
            o.addProperty("url", row[2].toString());
            arr.add(o);
        }
        Natives.op("server.links.set", new String[] {arr.toString()});
    }

    private static Object link(Object[] row) {
        return proxy(org.bukkit.ServerLinks.ServerLink.class, (p, m, a) -> switch (m.getName()) {
            case "getType" -> row[0];
            case "getUrl" -> row[2];
            case "displayName" -> row[0] == null ? Component.text((String) row[1]) : Component.translatable("known_server_link." + ((org.bukkit.ServerLinks.Type) row[0]).name().toLowerCase(java.util.Locale.ROOT));
            case "getDisplayName" -> row[1];
            case "isKnownType" -> row[0] != null;
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    private static volatile List<Object[]> detached;
    private static volatile String detachedBase;

    public static org.bukkit.ServerLinks detachedLinks() {
        List<Object[]> own = new ArrayList<>();
        for (Object[] r : links()) {
            own.add(r.clone());
        }
        detached = own;
        detachedBase = rowsJson(own);
        return serverLinksOver(own);
    }

    public static String detachedJson() {
        List<Object[]> own = detached;
        detached = null;
        if (own == null) {
            return null;
        }
        String now = rowsJson(own);
        return now.equals(detachedBase) ? null : now;
    }

    private static String rowsJson(List<Object[]> rows) {
        JsonArray arr = new JsonArray();
        for (Object[] row : rows) {
            JsonObject o = new JsonObject();
            org.bukkit.ServerLinks.Type t = (org.bukkit.ServerLinks.Type) row[0];
            if (t == null) {
                o.add("type", com.google.gson.JsonNull.INSTANCE);
            } else {
                o.addProperty("type", t.ordinal());
            }
            o.addProperty("label", (String) row[1]);
            o.addProperty("url", row[2].toString());
            arr.add(o);
        }
        return arr.toString();
    }

    public static org.bukkit.ServerLinks serverLinks() {
        return serverLinksOver(null);
    }

    @SuppressWarnings("unchecked")
    private static org.bukkit.ServerLinks serverLinksOver(final List<Object[]> own) {
        final Map<Object[], Object> made = new java.util.IdentityHashMap<>();
        return (org.bukkit.ServerLinks) proxy(org.bukkit.ServerLinks.class, (p, m, a) -> {
            switch (m.getName()) {
                case "getLink": {
                    for (Object[] row : (own != null ? own : links())) {
                        if (row[0] == a[0]) {
                            return made.computeIfAbsent(row, Server35::link);
                        }
                    }
                    return null;
                }
                case "getLinks": {
                    List<Object> out = new ArrayList<>();
                    for (Object[] row : (own != null ? own : links())) {
                        out.add(made.computeIfAbsent(row, Server35::link));
                    }
                    return out;
                }
                case "addLink": {
                    Object[] row;
                    if (a[0] instanceof org.bukkit.ServerLinks.Type t) {
                        row = new Object[] {t, "", a[1]};
                    } else {
                        row = new Object[] {null, PlainTextComponentSerializer.plainText().serialize((Component) a[0]), a[1]};
                    }
                    (own != null ? own : links()).add(row);
                    if (own == null) {
                        pushLinks();
                    }
                    return made.computeIfAbsent(row, Server35::link);
                }
                case "setLink": {
                    (own != null ? own : links()).removeIf(r -> r[0] == a[0]);
                    Object[] row = new Object[] {a[0], "", a[1]};
                    (own != null ? own : links()).add(row);
                    if (own == null) {
                        pushLinks();
                    }
                    return made.computeIfAbsent(row, Server35::link);
                }
                case "removeLink": {
                    boolean removed = false;
                    for (Object[] row : new ArrayList<>((own != null ? own : links()))) {
                        if (made.get(row) == a[0]) {
                            (own != null ? own : links()).remove(row);
                            removed = true;
                        }
                    }
                    if (removed) {
                        if (own == null) {
                        pushLinks();
                    }
                    }
                    return removed;
                }
                case "copy": {
                    List<Object[]> dup = new ArrayList<>();
                    for (Object[] r : (own != null ? own : links())) {
                        dup.add(r.clone());
                    }
                    return serverLinksOver(dup);
                }
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    @SuppressWarnings("unchecked")
    public static org.bukkit.inventory.Merchant merchant() {
        final List<org.bukkit.inventory.MerchantRecipe> recipes = new ArrayList<>();
        return (org.bukkit.inventory.Merchant) proxy(org.bukkit.inventory.Merchant.class, (p, m, a) -> {
            switch (m.getName()) {
                case "getRecipes":
                    return new ArrayList<>(recipes);
                case "setRecipes":
                    recipes.clear();
                    recipes.addAll((List<org.bukkit.inventory.MerchantRecipe>) a[0]);
                    return null;
                case "getRecipe":
                    return recipes.get((Integer) a[0]);
                case "setRecipe":
                    recipes.set((Integer) a[0], (org.bukkit.inventory.MerchantRecipe) a[1]);
                    return null;
                case "getRecipeCount":
                    return recipes.size();
                case "isTrading":
                    return false;
                case "getTrader":
                    return null;
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    public static org.bukkit.util.CachedServerIcon icon(byte[] png) {
        final String data = "data:image/png;base64," + java.util.Base64.getEncoder().encodeToString(png);
        return (org.bukkit.util.CachedServerIcon) proxy(org.bukkit.util.CachedServerIcon.class, (p, m, a) -> switch (m.getName()) {
            case "getData" -> data;
            case "isEmpty" -> false;
            default -> Bag.defaultFor(m.getReturnType());
        });
    }

    public static org.bukkit.util.CachedServerIcon loadIcon(java.awt.image.BufferedImage image) throws Exception {
        if (image.getWidth() != 64 || image.getHeight() != 64) {
            throw new IllegalArgumentException("Must be 64x64, not " + image.getWidth() + "x" + image.getHeight());
        }
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        javax.imageio.ImageIO.write(image, "PNG", out);
        return icon(out.toByteArray());
    }

    public static org.bukkit.util.CachedServerIcon loadIcon(File file) throws Exception {
        java.awt.image.BufferedImage img = javax.imageio.ImageIO.read(file);
        if (img == null) {
            throw new IllegalArgumentException("Not an image: " + file);
        }
        return loadIcon(img);
    }

    public static org.bukkit.util.CachedServerIcon serverIcon(File root) {
        File f = new File(root, "server-icon.png");
        if (!f.isFile()) {
            return null;
        }
        try {
            return icon(Files.readAllBytes(f.toPath()));
        } catch (java.io.IOException e) {
            return null;
        }
    }

    public static Map<String, String[]> commandAliases(File root) {
        Map<String, String[]> out = new LinkedHashMap<>();
        File f = new File(root, "commands.yml");
        if (!f.isFile()) {
            return out;
        }
        org.bukkit.configuration.file.YamlConfiguration y = org.bukkit.configuration.file.YamlConfiguration.loadConfiguration(f);
        org.bukkit.configuration.ConfigurationSection s = y.getConfigurationSection("aliases");
        if (s == null) {
            return out;
        }
        for (String k : s.getKeys(false)) {
            if (s.isList(k)) {
                out.put(k, s.getStringList(k).toArray(new String[0]));
            } else if (s.isString(k)) {
                out.put(k, new String[] {s.getString(k)});
            }
        }
        return out;
    }

    public static org.bukkit.command.CommandSender sender(Consumer<? super Component> sink) {
        return (org.bukkit.command.CommandSender) proxy(org.bukkit.command.CommandSender.class, (p, m, a) -> {
            switch (m.getName()) {
                case "sendMessage":
                    if (a != null && a.length >= 1) {
                        Object x = a[a.length - 1];
                        if (x instanceof Component c) {
                            sink.accept(c);
                        } else if (x instanceof String s) {
                            sink.accept(Component.text(s));
                        } else if (x instanceof String[] arr) {
                            for (String s : arr) {
                                sink.accept(Component.text(s));
                            }
                        }
                    }
                    return null;
                case "getName":
                    return "Server";
                case "name":
                    return Component.text("Server");
                case "hasPermission":
                case "isPermissionSet":
                case "isOp":
                    return true;
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        });
    }

    private static final Map<Object, java.util.List<Runnable>> BORDER_WATCH = java.util.Collections.synchronizedMap(new java.util.IdentityHashMap<>());

    public static void watchBorder(org.bukkit.WorldBorder b, Runnable r) {
        BORDER_WATCH.computeIfAbsent(b, k -> new java.util.concurrent.CopyOnWriteArrayList<>()).add(r);
    }

    public static void unwatchBorder(org.bukkit.WorldBorder b, Runnable r) {
        java.util.List<Runnable> l = BORDER_WATCH.get(b);
        if (l != null) {
            l.remove(r);
            if (l.isEmpty()) {
                BORDER_WATCH.remove(b);
            }
        }
    }

    private static void notifyBorder(Object b) {
        java.util.List<Runnable> l = BORDER_WATCH.get(b);
        if (l != null) {
            for (Runnable r : l) {
                r.run();
            }
        }
    }

    public static org.bukkit.WorldBorder detachedBorder() {
        final Map<String, Double> v = new java.util.HashMap<>();
        v.put("size", 5.9999968E7);
        v.put("centerX", 0.0);
        v.put("centerZ", 0.0);
        v.put("damageBuffer", 5.0);
        v.put("damageAmount", 0.2);
        v.put("warningTime", 15.0);
        v.put("warningDistance", 5.0);
        return (org.bukkit.WorldBorder) proxy(org.bukkit.WorldBorder.class, (p, m, a) -> {
            String mn = m.getName();
            Object res = detachedBorderCall(v, p, m, a);
            if (mn.startsWith("set") || mn.equals("reset") || mn.equals("changeSize")) {
                notifyBorder(p);
            }
            return res;
        });
    }

    private static Object detachedBorderCall(final Map<String, Double> v, Object p, java.lang.reflect.Method m, Object[] a) {
        {
            switch (m.getName()) {
                case "getWorld":
                    return null;
                case "getSize":
                    return v.get("size");
                case "getMaxSize":
                    return 5.9999968E7;
                case "getMaxCenterCoordinate":
                    return 2.9999984E7;
                case "setSize":
                case "changeSize":
                    v.put("size", ((Number) a[0]).doubleValue());
                    return null;
                case "getCenter":
                    return new org.bukkit.Location(null, v.get("centerX"), 0, v.get("centerZ"));
                case "setCenter":
                    if (a[0] instanceof org.bukkit.Location l) {
                        v.put("centerX", l.getX());
                        v.put("centerZ", l.getZ());
                    } else {
                        v.put("centerX", ((Number) a[0]).doubleValue());
                        v.put("centerZ", ((Number) a[1]).doubleValue());
                    }
                    return null;
                case "getDamageBuffer":
                    return v.get("damageBuffer");
                case "setDamageBuffer":
                    v.put("damageBuffer", ((Number) a[0]).doubleValue());
                    return null;
                case "getDamageAmount":
                    return v.get("damageAmount");
                case "setDamageAmount":
                    v.put("damageAmount", ((Number) a[0]).doubleValue());
                    return null;
                case "getWarningTime":
                    return v.get("warningTime").intValue();
                case "setWarningTime":
                    v.put("warningTime", ((Number) a[0]).doubleValue());
                    return null;
                case "getWarningDistance":
                    return v.get("warningDistance").intValue();
                case "setWarningDistance":
                    v.put("warningDistance", ((Number) a[0]).doubleValue());
                    return null;
                case "reset":
                    v.put("size", 5.9999968E7);
                    v.put("centerX", 0.0);
                    v.put("centerZ", 0.0);
                    return null;
                case "isInside": {
                    org.bukkit.Location l = (org.bukkit.Location) a[0];
                    double half = v.get("size") / 2.0;
                    return l.getX() >= v.get("centerX") - half && l.getX() < v.get("centerX") + half && l.getZ() >= v.get("centerZ") - half && l.getZ() < v.get("centerZ") + half;
                }
                default:
                    return Bag.defaultFor(m.getReturnType());
            }
        }
    }
}
