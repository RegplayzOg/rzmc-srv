package dev.rzmc.bridge;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import org.bukkit.Material;
import org.bukkit.block.data.BlockData;

public final class BlockDataProxy implements InvocationHandler {
    private Material material;
    private final Map<String, String> props = new TreeMap<>();

    private BlockDataProxy(Material material) {
        this.material = material;
    }

    public static BlockData create(Material material) {
        if (!material.isBlock()) {
            throw new IllegalArgumentException("Cannot get data for not block " + material);
        }
        return fromState(Natives.defaultState(Materials.toKey(material)));
    }

    public static BlockData fromState(int state) {
        return parse(Natives.stateName(state));
    }

    public static BlockData parse(String s) {
        String name = s;
        String propText = "";
        int br = s.indexOf('[');
        if (br >= 0) {
            name = s.substring(0, br);
            propText = s.substring(br + 1, s.lastIndexOf(']'));
        }
        Material m = Materials.fromKey(name.contains(":") ? name : "minecraft:" + name);
        if (m == Material.AIR && !name.endsWith("air")) {
            throw new IllegalArgumentException("Could not parse data: " + s);
        }
        int def = Natives.defaultState(Materials.toKey(m));
        if (def < 0) {
            throw new IllegalArgumentException("Could not parse data: " + s);
        }
        BlockDataProxy h = new BlockDataProxy(m);
        String defName = Natives.stateName(def);
        int dbr = defName.indexOf('[');
        if (dbr >= 0) {
            h.readProps(defName.substring(dbr + 1, defName.lastIndexOf(']')));
        }
        h.readProps(propText);
        Class<?> iface = BlockData.class.isAssignableFrom(m.data) ? m.data : BlockData.class;
        return (BlockData) Proxy.newProxyInstance(BlockDataProxy.class.getClassLoader(), new Class<?>[] {iface}, h);
    }

    private void readProps(String text) {
        if (text.isEmpty()) {
            return;
        }
        for (String kv : text.split(",")) {
            int eq = kv.indexOf('=');
            props.put(kv.substring(0, eq).trim(), kv.substring(eq + 1).trim());
        }
    }

    String asString(boolean hideUnspecified) {
        StringBuilder sb = new StringBuilder(Materials.toKey(material));
        if (!props.isEmpty()) {
            sb.append('[');
            boolean first = true;
            for (Map.Entry<String, String> e : props.entrySet()) {
                if (!first) {
                    sb.append(',');
                }
                first = false;
                sb.append(e.getKey()).append('=').append(e.getValue());
            }
            sb.append(']');
        }
        return sb.toString();
    }

    public static int stateOf(BlockData d) {
        int state = Natives.stateFromName(d.getAsString());
        if (state < 0) {
            throw new IllegalArgumentException("Unknown block state " + d.getAsString());
        }
        return state;
    }

    private static String snake(String camel) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < camel.length(); i++) {
            char c = camel.charAt(i);
            if (Character.isUpperCase(c)) {
                if (i > 0) {
                    sb.append('_');
                }
                sb.append(Character.toLowerCase(c));
            } else {
                sb.append(c);
            }
        }
        return sb.toString();
    }

    @Override
    @SuppressWarnings({"unchecked", "rawtypes"})
    public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
        String name = method.getName();
        switch (name) {
            case "getMaterial":
                return material;
            case "getAsString":
                return asString(args != null && args.length == 1 && Boolean.TRUE.equals(args[0]));
            case "clone": {
                BlockData copy = parse(asString(false));
                return copy;
            }
            case "matches": {
                BlockData o = (BlockData) args[0];
                if (o == null || o.getMaterial() != material) {
                    return false;
                }
                BlockDataProxy other = (BlockDataProxy) Proxy.getInvocationHandler(o);
                for (Map.Entry<String, String> e : other.props.entrySet()) {
                    if (!e.getValue().equals(props.get(e.getKey()))) {
                        return false;
                    }
                }
                return true;
            }
            case "merge": {
                BlockData o = (BlockData) args[0];
                if (o.getMaterial() != material) {
                    throw new IllegalArgumentException("Cannot merge data of different material");
                }
                BlockData copy = parse(asString(false));
                ((BlockDataProxy) Proxy.getInvocationHandler(copy)).props.putAll(((BlockDataProxy) Proxy.getInvocationHandler(o)).props);
                return copy;
            }
            case "copyTo": {
                BlockDataProxy other = (BlockDataProxy) Proxy.getInvocationHandler(args[0]);
                other.material = material;
                other.props.clear();
                other.props.putAll(props);
                return null;
            }
            case "getPlacementMaterial":
                return material;
            case "createBlockState":
                return new RzmcBlockState(null, stateOf((BlockData) proxy));
            case "isRandomlyTicked":
            case "isReplaceable":
            case "isOccluding":
            case "requiresCorrectToolForDrops":
                throw new UnsupportedOperationException("Rzmc does not implement BlockData#" + name + " yet");
            case "toString":
                return "RzmcBlockData{" + asString(false) + "}";
            case "hashCode":
                return asString(false).hashCode();
            case "equals":
                return args[0] != null && Proxy.isProxyClass(args[0].getClass()) && Proxy.getInvocationHandler(args[0]) instanceof BlockDataProxy o && o.material == material && o.props.equals(props);
            default:
                break;
        }
        if (name.length() > 2 && (name.startsWith("get") || name.startsWith("is") || name.startsWith("has") || name.startsWith("set"))) {
            int prefix = name.startsWith("is") ? 2 : 3;
            String prop = snake(name.substring(prefix));
            boolean setter = name.startsWith("set");
            if (setter && args != null && args.length == 1) {
                Object v = args[0];
                String text = v instanceof Enum<?> e ? e.name().toLowerCase(Locale.ROOT) : String.valueOf(v);
                if (!props.containsKey(prop)) {
                    throw new IllegalArgumentException("Block " + material + " has no property " + prop);
                }
                props.put(prop, text);
                return null;
            }
            if (!setter && (args == null || args.length == 0) && props.containsKey(prop)) {
                String v = props.get(prop);
                Class<?> rt = method.getReturnType();
                if (rt == boolean.class) {
                    return Boolean.parseBoolean(v);
                }
                if (rt == int.class) {
                    return Integer.parseInt(v);
                }
                if (rt == String.class) {
                    return v;
                }
                if (rt.isEnum()) {
                    return Enum.valueOf((Class<? extends Enum>) rt, v.toUpperCase(Locale.ROOT));
                }
            }
        }
        throw new UnsupportedOperationException("Rzmc does not implement BlockData#" + name + " yet");
    }
}
