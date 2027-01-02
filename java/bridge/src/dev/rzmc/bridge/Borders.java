package dev.rzmc.bridge;

import java.lang.reflect.Proxy;
import java.util.Locale;
import org.bukkit.Location;
import org.bukkit.World;
import org.bukkit.WorldBorder;

public final class Borders {
    private Borders() {
    }

    private static double num(String world, String prop, double def) {
        String r = Ops.call("worldborder.get", world, prop);
        if (r == null || r.isEmpty()) {
            return def;
        }
        try {
            return Double.parseDouble(r);
        } catch (NumberFormatException e) {
            return def;
        }
    }

    private static void put(String world, String prop, Object v) {
        Ops.call("worldborder.set", world, prop, String.valueOf(v));
    }

    public static WorldBorder of(RzmcWorld world) {
        String w = world.getName();
        return (WorldBorder) Proxy.newProxyInstance(Borders.class.getClassLoader(), new Class<?>[] {WorldBorder.class}, (proxy, m, a) -> {
            String n = m.getName();
            switch (n) {
                case "getWorld":
                    return world;
                case "getSize":
                    return num(w, "size", 5.9999968E7);
                case "getMaxSize":
                    return 5.9999968E7;
                case "getMaxCenterCoordinate":
                    return 2.9999984E7;
                case "setSize":
                    put(w, "size", a[0]);
                    if (a.length > 1) {
                        put(w, "lerp", a[a.length - 1] + "," + a[0]);
                    }
                    return null;
                case "changeSize":
                    put(w, "size", a[0]);
                    return null;
                case "getCenter":
                    return new Location(world, num(w, "centerX", 0), 0, num(w, "centerZ", 0));
                case "setCenter":
                    if (a[0] instanceof Location l) {
                        put(w, "centerX", l.getX());
                        put(w, "centerZ", l.getZ());
                    } else {
                        put(w, "centerX", a[0]);
                        put(w, "centerZ", a[1]);
                    }
                    return null;
                case "getDamageBuffer":
                    return num(w, "damageBuffer", 5.0);
                case "setDamageBuffer":
                    put(w, "damageBuffer", a[0]);
                    return null;
                case "getDamageAmount":
                    return num(w, "damageAmount", 0.2);
                case "setDamageAmount":
                    put(w, "damageAmount", a[0]);
                    return null;
                case "getWarningTime":
                    return (int) num(w, "warningTime", 15);
                case "getWarningTimeTicks":
                    return (int) num(w, "warningTime", 15) * 20;
                case "setWarningTime":
                    put(w, "warningTime", a[0]);
                    return null;
                case "setWarningTimeTicks":
                    put(w, "warningTime", (Integer) a[0] / 20);
                    return null;
                case "getWarningDistance":
                    return (int) num(w, "warningDistance", 5);
                case "setWarningDistance":
                    put(w, "warningDistance", a[0]);
                    return null;
                case "reset":
                    Ops.call("worldborder.reset", w);
                    return null;
                case "isInside": {
                    Location l = (Location) a[0];
                    double half = num(w, "size", 5.9999968E7) / 2.0;
                    double cx = num(w, "centerX", 0);
                    double cz = num(w, "centerZ", 0);
                    return l.getWorld() == world && l.getX() >= cx - half && l.getX() < cx + half && l.getZ() >= cz - half && l.getZ() < cz + half;
                }
                case "toString":
                    return "CraftWorldBorder{world=" + w + "}";
                case "hashCode":
                    return w.hashCode();
                case "equals":
                    return a[0] != null && Proxy.isProxyClass(a[0].getClass()) && a[0].toString().equals("CraftWorldBorder{world=" + w + "}");
                default:
                    if (m.isDefault()) {
                        return java.lang.reflect.InvocationHandler.invokeDefault(proxy, m, a);
                    }
                    return Props.soft("WorldBorder#" + n, m.getReturnType());
            }
        });
    }

    static String lower(World w) {
        return w.getName().toLowerCase(Locale.ROOT);
    }
}
