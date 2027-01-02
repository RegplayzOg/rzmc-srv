package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.bukkit.configuration.serialization.ConfigurationSerializable;
import org.bukkit.enchantments.Enchantment;

public final class Bag {
    private Bag() {
    }

    static Object copyValue(Object v) {
        if (v instanceof List<?> l) {
            return new ArrayList<>(l);
        }
        if (v instanceof Map<?, ?> m) {
            return new LinkedHashMap<>(m);
        }
        if (v instanceof Set<?> s) {
            return new LinkedHashSet<>(s);
        }
        if (v instanceof byte[] a) {
            return a.clone();
        }
        return v;
    }

    static String key(String name) {
        int cut = 0;
        for (String p : new String[] {"get", "set", "has", "add", "remove", "clear", "is", "can", "reset", "number"}) {
            if (name.startsWith(p) && name.length() > p.length() && Character.isUpperCase(name.charAt(p.length()))) {
                cut = p.length();
                break;
            }
        }
        String rest = name.substring(cut);
        if (cut > 0 && rest.startsWith("Can") && rest.length() > 3 && Character.isUpperCase(rest.charAt(3))) {
            rest = rest.substring(3);
        }
        String k = Character.toLowerCase(rest.charAt(0)) + rest.substring(1);
        if (k.endsWith("s") && !k.endsWith("ss") && k.length() > 3) {
            k = k.substring(0, k.length() - 1);
        }
        return k.toLowerCase(Locale.ROOT);
    }

    @SuppressWarnings("unchecked")
    private static List<Object> list(Map<String, Object> bag, String k) {
        return (List<Object>) bag.computeIfAbsent(k, x -> new ArrayList<>());
    }

    @SuppressWarnings("unchecked")
    private static Map<Object, Object> map(Map<String, Object> bag, String k) {
        return (Map<Object, Object>) bag.computeIfAbsent(k, x -> new LinkedHashMap<>());
    }

    public static Object call(RzmcItemMeta m, String name, Object[] args, Class<?> rt) {
        return call(m.bag(), name, args, rt);
    }

    public static Object call(Map<String, Object> bag, String name, Object[] args, Class<?> rt) {
        switch (name) {
            case "addStoredEnchant": {
                Enchantment e = (Enchantment) args[0];
                int level = (Integer) args[1];
                boolean ignore = (Boolean) args[2];
                if (!ignore && (level < e.getStartLevel() || level > e.getMaxLevel())) {
                    return false;
                }
                Object old = map(bag, "storedenchant").put(e, level);
                return old == null || !old.equals(level);
            }
            case "getStoredEnchants":
                return new LinkedHashMap<>(map(bag, "storedenchant"));
            case "hasStoredEnchants":
                return !map(bag, "storedenchant").isEmpty();
            case "hasStoredEnchant":
                return map(bag, "storedenchant").containsKey(args[0]);
            case "getStoredEnchantLevel": {
                Object v = map(bag, "storedenchant").get(args[0]);
                return v == null ? 0 : v;
            }
            case "removeStoredEnchant":
                return map(bag, "storedenchant").remove(args[0]) != null;
            case "hasConflictingStoredEnchant": {
                for (Object o : map(bag, "storedenchant").keySet()) {
                    if (((Enchantment) o).conflictsWith((Enchantment) args[0])) {
                        return true;
                    }
                }
                return false;
            }
            case "addCustomEffect": {
                List<Object> l = list(bag, "customeffect");
                boolean overwrite = (Boolean) args[1];
                org.bukkit.potion.PotionEffect pe = (org.bukkit.potion.PotionEffect) args[0];
                for (int i = 0; i < l.size(); i++) {
                    org.bukkit.potion.PotionEffect x = (org.bukkit.potion.PotionEffect) l.get(i);
                    if (x.getType().equals(pe.getType())) {
                        if (!overwrite) {
                            return false;
                        }
                        l.set(i, pe);
                        return true;
                    }
                }
                l.add(pe);
                return true;
            }
            case "getCustomEffects":
                return new ArrayList<>(list(bag, "customeffect"));
            case "hasCustomEffects":
                return !list(bag, "customeffect").isEmpty();
            case "hasCustomEffect": {
                for (Object o : list(bag, "customeffect")) {
                    if (((org.bukkit.potion.PotionEffect) o).getType().equals(args[0])) {
                        return true;
                    }
                }
                return false;
            }
            case "removeCustomEffect":
                return list(bag, "customeffect").removeIf(o -> ((org.bukkit.potion.PotionEffect) o).getType().equals(args[0]));
            case "clearCustomEffects":
                return list(bag, "customeffect").isEmpty() ? (Object) false : clear(list(bag, "customeffect"));
            case "addPage": {
                List<Object> l = list(bag, "page");
                for (Object o : args) {
                    if (o instanceof Object[] arr) {
                        l.addAll(java.util.Arrays.asList(arr));
                    } else {
                        l.add(o);
                    }
                }
                return null;
            }
            case "getPages":
                return new ArrayList<>(list(bag, "page"));
            case "setPages": {
                List<Object> l = list(bag, "page");
                l.clear();
                if (args[0] instanceof Collection<?> c) {
                    l.addAll(c);
                } else if (args[0] instanceof Object[] a) {
                    l.addAll(java.util.Arrays.asList(a));
                }
                return null;
            }
            case "getPage": {
                int p = (Integer) args[0];
                List<Object> l = list(bag, "page");
                if (p < 1 || p > l.size()) {
                    throw new IllegalArgumentException("Invalid page number");
                }
                return l.get(p - 1);
            }
            case "setPage": {
                int p = (Integer) args[0];
                List<Object> l = list(bag, "page");
                if (p < 1 || p > l.size()) {
                    throw new IllegalArgumentException("Invalid page number " + p + "/" + l.size());
                }
                l.set(p - 1, args[1]);
                return null;
            }
            case "getPageCount":
                return list(bag, "page").size();
            case "hasPages":
                return !list(bag, "page").isEmpty();
            case "numberOfPatterns":
                return list(bag, "pattern").size();
            case "getPattern":
                return list(bag, "pattern").get((Integer) args[0]);
            case "setPattern":
                list(bag, "pattern").set((Integer) args[0], args[1]);
                return null;
            case "removePattern":
                return list(bag, "pattern").remove(((Integer) args[0]).intValue());
            case "setPatterns": {
                List<Object> l = list(bag, "pattern");
                l.clear();
                l.addAll((Collection<?>) args[0]);
                return null;
            }
            case "getPatterns":
                return new ArrayList<>(list(bag, "pattern"));
            case "addEffect":
            case "addEffects": {
                List<Object> l = list(bag, "effect");
                if (args[0] instanceof Object[] a) {
                    l.addAll(java.util.Arrays.asList(a));
                } else if (args[0] instanceof Collection<?> c) {
                    l.addAll(c);
                } else {
                    l.add(args[0]);
                }
                return null;
            }
            case "getEffects":
                return new ArrayList<>(list(bag, "effect"));
            case "getEffectsSize":
                return list(bag, "effect").size();
            case "hasEffects":
                return !list(bag, "effect").isEmpty();
            case "removeEffect":
                list(bag, "effect").remove(((Integer) args[0]).intValue());
                return null;
            case "clearEffects":
                list(bag, "effect").clear();
                return null;
            case "setPower":
                bag.put("power", args[0]);
                return null;
            case "getPower":
                return bag.getOrDefault("power", 1);
            default:
                break;
        }
        String k = key(name);
        if (name.startsWith("set") || name.startsWith("reset") && args.length == 0) {
            if (args.length == 0 || args[0] == null) {
                bag.remove(k);
            } else {
                bag.put(k, args[0]);
            }
            return null;
        }
        if (name.startsWith("add")) {
            list(bag, k).add(args.length == 1 ? args[0] : List.of(args));
            return true;
        }
        if (name.startsWith("remove")) {
            Object cur = bag.get(k);
            if (cur instanceof Collection<?> c && args.length > 0) {
                return c.remove(args[0]);
            }
            return bag.remove(k) != null;
        }
        if (name.startsWith("clear")) {
            return bag.remove(k) != null;
        }
        if (name.startsWith("has")) {
            Object v = bag.get(k);
            return v != null && !(v instanceof Collection<?> c && c.isEmpty()) && !(v instanceof Map<?, ?> mm && mm.isEmpty());
        }
        if (name.startsWith("number")) {
            Object v = bag.get(k);
            return v instanceof Collection<?> c ? c.size() : 0;
        }
        Object v = bag.get(k);
        if (v instanceof List<?> l && List.class.isAssignableFrom(rt)) {
            return new ArrayList<>(l);
        }
        if (v == null) {
            return defaultFor(rt);
        }
        return v;
    }

    private static Object clear(List<Object> l) {
        l.clear();
        return true;
    }

    static Object defaultFor(Class<?> rt) {
        if (rt == void.class) {
            return null;
        }
        if (rt == boolean.class) {
            return false;
        }
        if (rt == int.class) {
            return 0;
        }
        if (rt == long.class) {
            return 0L;
        }
        if (rt == double.class) {
            return 0.0;
        }
        if (rt == float.class) {
            return 0f;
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
        if (rt == List.class || rt == Collection.class) {
            return new ArrayList<>();
        }
        if (rt == Set.class) {
            return new LinkedHashSet<>();
        }
        if (rt == Map.class) {
            return new LinkedHashMap<>();
        }
        return null;
    }

    public static boolean asBool(Object o) {
        return o instanceof Boolean b ? b : o instanceof Number n && n.intValue() != 0;
    }

    public static int asInt(Object o) {
        return o instanceof Number n ? n.intValue() : o instanceof Boolean b && b ? 1 : 0;
    }

    public static long asLong(Object o) {
        return o instanceof Number n ? n.longValue() : 0L;
    }

    public static double asDouble(Object o) {
        return o instanceof Number n ? n.doubleValue() : 0.0;
    }

    public static float asFloat(Object o) {
        return o instanceof Number n ? n.floatValue() : 0f;
    }

    public static short asShort(Object o) {
        return o instanceof Number n ? n.shortValue() : 0;
    }

    public static byte asByte(Object o) {
        return o instanceof Number n ? n.byteValue() : 0;
    }

    public static char asChar(Object o) {
        return o instanceof Character c ? c : (char) 0;
    }

    static boolean serializable(Object o) {
        return o instanceof ConfigurationSerializable;
    }
}
