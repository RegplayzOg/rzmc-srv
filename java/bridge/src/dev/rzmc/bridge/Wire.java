package dev.rzmc.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.entity.Entity;
import org.bukkit.inventory.ItemStack;
import org.bukkit.util.Vector;

public final class Wire {
    private Wire() {
    }

    public static String encode(Object o) {
        if (o == null) {
            return "n";
        }
        if (o instanceof Boolean b) {
            return b ? "z1" : "z0";
        }
        if (o instanceof Integer || o instanceof Short || o instanceof Byte) {
            return "i" + o;
        }
        if (o instanceof Long) {
            return "l" + o;
        }
        if (o instanceof Float) {
            return "f" + o;
        }
        if (o instanceof Double) {
            return "d" + o;
        }
        if (o instanceof Character c) {
            return "s" + c;
        }
        if (o instanceof String s) {
            return "s" + s;
        }
        if (o instanceof UUID u) {
            return "u" + u;
        }
        if (o instanceof Entity e) {
            return "E" + e.getUniqueId();
        }
        if (o instanceof org.bukkit.World w) {
            return "w" + w.getName();
        }
        if (o instanceof Block b) {
            return "B" + b.getWorld().getName() + "|" + b.getX() + "|" + b.getY() + "|" + b.getZ();
        }
        if (o instanceof Location l) {
            return "L" + (l.getWorld() == null ? "" : l.getWorld().getName()) + "|" + l.getX() + "|" + l.getY() + "|" + l.getZ() + "|" + l.getYaw() + "|" + l.getPitch();
        }
        if (o instanceof io.papermc.paper.math.Position pos) {
            return "P" + pos.x() + "|" + pos.y() + "|" + pos.z();
        }
        if (o instanceof Vector v) {
            return "V" + v.getX() + "|" + v.getY() + "|" + v.getZ();
        }
        if (o instanceof ItemStack s) {
            return "I" + (s.getType().isAir() ? "" : ItemCodec.itemJson(s));
        }
        if (o instanceof Component c) {
            return "C" + RzmcItemMeta.GSON.serialize(c);
        }
        if (o instanceof org.bukkit.Color col) {
            return "c" + col.asRGB();
        }
        if (o instanceof Material m) {
            return "M" + Materials.toKey(m);
        }
        if (o instanceof NamespacedKey k) {
            return "K" + k;
        }
        if (o instanceof net.kyori.adventure.key.Keyed k) {
            return "K" + k.key().asString();
        }
        if (o instanceof Enum<?> e) {
            return "e" + e.getDeclaringClass().getSimpleName() + "." + e.name();
        }
        if (o instanceof Collection<?> c) {
            JsonArray a = new JsonArray();
            for (Object x : c) {
                a.add(encode(x));
            }
            return "A" + a;
        }
        if (o instanceof Object[] arr) {
            JsonArray a = new JsonArray();
            for (Object x : arr) {
                a.add(encode(x));
            }
            return "A" + a;
        }
        if (o instanceof int[] arr) {
            JsonArray a = new JsonArray();
            for (int x : arr) {
                a.add(encode(x));
            }
            return "A" + a;
        }
        if (o instanceof org.bukkit.Keyed k) {
            return "K" + k.getKey();
        }
        if (o instanceof org.bukkit.util.BoundingBox bb) {
            return Wire35.encodeBox(bb);
        }
        return "s" + o;
    }

    public static String[] encodeAll(Object[] args) {
        String[] out = new String[args.length];
        for (int i = 0; i < args.length; i++) {
            out[i] = encode(args[i]);
        }
        return out;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static Object decode(String s, Class<?> rt, Class<?> elem) {
        if (s == null || rt == void.class) {
            return Bag.defaultFor(rt);
        }
        if (s.isEmpty()) {
            return Bag.defaultFor(rt);
        }
        char t = s.charAt(0);
        String body = s.substring(1);
        try {
            if (t == 'A') {
                JsonArray a = JsonParser.parseString(body).getAsJsonArray();
                List<Object> out = new ArrayList<>();
                for (JsonElement e : a) {
                    out.add(decode(e.getAsString(), elem == null ? Object.class : elem, null));
                }
                if (rt.isArray()) {
                    Object arr = java.lang.reflect.Array.newInstance(rt.getComponentType(), out.size());
                    for (int i = 0; i < out.size(); i++) {
                        java.lang.reflect.Array.set(arr, i, out.get(i));
                    }
                    return arr;
                }
                if (Set.class.isAssignableFrom(rt)) {
                    return new LinkedHashSet<>(out);
                }
                return out;
            }
            switch (t) {
                case 'n':
                    return Bag.defaultFor(rt);
                case 'z':
                    return convertNumber(body.equals("1"), rt);
                case 'i':
                    return convertNumber(Integer.parseInt(body), rt);
                case 'l':
                    return convertNumber(Long.parseLong(body), rt);
                case 'f':
                    return convertNumber(Float.parseFloat(body), rt);
                case 'd':
                    return convertNumber(Double.parseDouble(body), rt);
                case 's':
                    if (rt == char.class || rt == Character.class) {
                        return body.isEmpty() ? (char) 0 : body.charAt(0);
                    }
                    if (rt.isEnum()) {
                        return Enum.valueOf((Class<Enum>) rt, body);
                    }
                    if (rt == Component.class) {
                        return Component.text(body);
                    }
                    return body;
                case 'u':
                    return UUID.fromString(body);
                case 'E':
                    return Rzmc.anyEntity(UUID.fromString(body));
                case 'w':
                    return Rzmc.world(body);
                case 'B': {
                    String[] p = body.split("\\|");
                    return new RzmcBlock(Rzmc.world(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]));
                }
                case 'L': {
                    String[] p = body.split("\\|", -1);
                    return new Location(p[0].isEmpty() ? null : Rzmc.world(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]), Float.parseFloat(p[4]), Float.parseFloat(p[5]));
                }
                case 'R': {
                    String[] p = body.split("\\|");
                    final NamespacedKey sk = NamespacedKey.fromString(p[0]);
                    final Location loc = new Location(null, Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]));
                    if (rt == Location.class) {
                        return loc;
                    }
                    return new org.bukkit.util.StructureSearchResult() {
                        public org.bukkit.generator.structure.Structure getStructure() { return (org.bukkit.generator.structure.Structure) Registries.byKey(org.bukkit.generator.structure.Structure.class, sk); }
                        public Location getLocation() { return loc; }
                    };
                }
                case 'G': {
                    String[] p = body.split("\\|");
                    final NamespacedKey gk = NamespacedKey.fromString(p[0]);
                    final org.bukkit.util.BoundingBox box = new org.bukkit.util.BoundingBox(Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3]), Double.parseDouble(p[4]) + 1, Double.parseDouble(p[5]) + 1, Double.parseDouble(p[6]) + 1);
                    return java.lang.reflect.Proxy.newProxyInstance(Wire.class.getClassLoader(), new Class<?>[] {org.bukkit.generator.structure.GeneratedStructure.class}, (proxy, m, args) -> switch (m.getName()) {
                        case "getStructure" -> Registries.byKey(org.bukkit.generator.structure.Structure.class, gk);
                        case "getBoundingBox" -> box.clone();
                        case "getPieces" -> new ArrayList<>();
                        case "hashCode" -> System.identityHashCode(proxy);
                        case "equals" -> proxy == args[0];
                        case "toString" -> "GeneratedStructure{" + gk + "}";
                        default -> Bag.defaultFor(m.getReturnType());
                    });
                }
                case 'V': {
                    String[] p = body.split("\\|");
                    return new Vector(Double.parseDouble(p[0]), Double.parseDouble(p[1]), Double.parseDouble(p[2]));
                }
                case 'I':
                    return ItemCodec.fromJson(body);
                case 'C':
                    return RzmcItemMeta.GSON.deserialize(body);
                case 'c':
                    return org.bukkit.Color.fromRGB(Integer.parseInt(body) & 0xFFFFFF);
                case 'M':
                    return Materials.fromKey(body);
                case 'K': {
                    NamespacedKey k = NamespacedKey.fromString(body);
                    if (rt == NamespacedKey.class || rt == Object.class || rt.isAssignableFrom(NamespacedKey.class)) {
                        return k;
                    }
                    Object reg = Registries.byKey(rt, k);
                    return reg;
                }
                case 'e': {
                    String name = body.substring(body.indexOf('.') + 1);
                    if (rt.isEnum()) {
                        return Enum.valueOf((Class<Enum>) rt, name.toUpperCase(Locale.ROOT));
                    }
                    return name;
                }
                default: {
                    Object x = Wire35.decode(t, body, rt);
                    return x == null ? Bag.defaultFor(rt) : x;
                }
            }
        } catch (RuntimeException e) {
            return Bag.defaultFor(rt);
        }
    }

    private static Object convertNumber(Object n, Class<?> rt) {
        if (n instanceof Boolean b) {
            if (rt == boolean.class || rt == Boolean.class || rt == Object.class) {
                return b;
            }
            return Bag.defaultFor(rt);
        }
        Number num = (Number) n;
        if (rt == int.class || rt == Integer.class) {
            return num.intValue();
        }
        if (rt == long.class || rt == Long.class) {
            return num.longValue();
        }
        if (rt == double.class || rt == Double.class) {
            return num.doubleValue();
        }
        if (rt == float.class || rt == Float.class) {
            return num.floatValue();
        }
        if (rt == short.class || rt == Short.class) {
            return num.shortValue();
        }
        if (rt == byte.class || rt == Byte.class) {
            return num.byteValue();
        }
        if (rt == boolean.class || rt == Boolean.class) {
            return num.intValue() != 0;
        }
        if (rt == String.class) {
            return String.valueOf(n);
        }
        return n;
    }
}
