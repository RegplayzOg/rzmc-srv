package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenPersistentDataContainer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.kyori.adventure.key.Key;
import org.bukkit.NamespacedKey;
import org.bukkit.persistence.ListPersistentDataType;
import org.bukkit.persistence.PersistentDataAdapterContext;
import org.bukkit.persistence.PersistentDataContainer;
import org.bukkit.persistence.PersistentDataType;

public final class RzmcPdc extends GenPersistentDataContainer {
    private static final PersistentDataAdapterContext CONTEXT = () -> new RzmcPdc(new LinkedHashMap<>(), null);
    private Map<String, Object> tags;
    private final Runnable dirty;

    public RzmcPdc(Map<String, Object> tags, Runnable dirty) {
        this.tags = tags;
        this.dirty = dirty;
    }

    public static RzmcPdc empty() {
        return new RzmcPdc(new LinkedHashMap<>(), null);
    }

    public static RzmcPdc holder(String scope, String key) {
        Map<String, Object> root = Snbt.compound(Ops.call("pdc.get", scope, key));
        Map<String, Object>[] box = new Map[] {root};
        RzmcPdc[] self = new RzmcPdc[1];
        self[0] = new RzmcPdc(root, () -> Ops.call("pdc.set", scope, key, Snbt.write(self[0].tags)));
        return self[0];
    }

    public Map<String, Object> tags() {
        return tags;
    }

    public RzmcPdc copy() {
        return new RzmcPdc(deepCopy(tags), null);
    }

    @SuppressWarnings("unchecked")
    static Map<String, Object> deepCopy(Map<String, Object> m) {
        Map<String, Object> out = new LinkedHashMap<>();
        for (Map.Entry<String, Object> e : m.entrySet()) {
            out.put(e.getKey(), copyTag(e.getValue()));
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    static Object copyTag(Object v) {
        if (v instanceof Map<?, ?> m) {
            return deepCopy((Map<String, Object>) m);
        }
        if (v instanceof List<?> l) {
            List<Object> out = new ArrayList<>();
            for (Object o : l) {
                out.add(copyTag(o));
            }
            return out;
        }
        if (v instanceof byte[] a) {
            return a.clone();
        }
        if (v instanceof int[] a) {
            return a.clone();
        }
        if (v instanceof long[] a) {
            return a.clone();
        }
        return v;
    }

    private void touch() {
        if (dirty != null) {
            dirty.run();
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Object toTag(PersistentDataType type, Object complex, PersistentDataAdapterContext ctx) {
        Object prim = type.toPrimitive(complex, ctx);
        return primToTag(type, prim);
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Object primToTag(PersistentDataType type, Object prim) {
        if (prim instanceof PersistentDataContainer c) {
            return c instanceof RzmcPdc w ? deepCopy(w.tags) : new LinkedHashMap<String, Object>();
        }
        if (prim instanceof PersistentDataContainer[] arr) {
            List<Object> out = new ArrayList<>();
            for (PersistentDataContainer c : arr) {
                out.add(c instanceof RzmcPdc w ? deepCopy(w.tags) : new LinkedHashMap<String, Object>());
            }
            return out;
        }
        if (type instanceof ListPersistentDataType lt && prim instanceof List<?> l) {
            PersistentDataType elem = lt.elementType();
            List<Object> out = new ArrayList<>();
            for (Object o : l) {
                out.add(primToTag(elem, elem.toPrimitive(o, CONTEXT)));
            }
            return out;
        }
        return prim;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Object fromTag(PersistentDataType type, Object tag, PersistentDataAdapterContext ctx) {
        Class<?> prim = type.getPrimitiveType();
        Object value;
        if (prim == PersistentDataContainer.class) {
            if (!(tag instanceof Map)) {
                throw new IllegalArgumentException("The found tag instance cannot store " + prim.getSimpleName());
            }
            value = new RzmcPdc(deepCopy((Map<String, Object>) tag), null);
        } else if (prim == PersistentDataContainer[].class) {
            if (!(tag instanceof List<?> l)) {
                throw new IllegalArgumentException("The found tag instance cannot store " + prim.getSimpleName());
            }
            PersistentDataContainer[] arr = new PersistentDataContainer[l.size()];
            for (int i = 0; i < arr.length; i++) {
                arr[i] = new RzmcPdc(deepCopy((Map<String, Object>) l.get(i)), null);
            }
            value = arr;
        } else if (type instanceof ListPersistentDataType lt) {
            if (!(tag instanceof List<?> l)) {
                throw new IllegalArgumentException("The found tag instance cannot store " + prim.getSimpleName());
            }
            PersistentDataType elem = lt.elementType();
            List<Object> out = new ArrayList<>();
            for (Object o : l) {
                out.add(elem.fromPrimitive(fromTag(elem, o, ctx), ctx));
            }
            value = out;
        } else if (prim.isInstance(tag)) {
            value = tag;
        } else {
            throw new IllegalArgumentException("The found tag instance (" + tag.getClass().getSimpleName() + ") cannot store " + prim.getSimpleName());
        }
        return type.fromPrimitive(value, ctx);
    }

    @Override
    public <P, C> void set(NamespacedKey key, PersistentDataType<P, C> type, C value) {
        java.util.Objects.requireNonNull(key, "The provided key for the custom value was null");
        java.util.Objects.requireNonNull(type, "The provided type for the custom value was null");
        java.util.Objects.requireNonNull(value, "The provided value for the custom value was null");
        tags.put(key.toString(), toTag(type, value, CONTEXT));
        touch();
    }

    @Override
    public <P, C> boolean has(NamespacedKey key, PersistentDataType<P, C> type) {
        Object t = tags.get(key.toString());
        if (t == null) {
            return false;
        }
        try {
            fromTag(type, t, CONTEXT);
            return true;
        } catch (IllegalArgumentException | ClassCastException e) {
            return false;
        }
    }

    @Override
    public boolean has(NamespacedKey key) {
        return tags.containsKey(key.toString());
    }

    @Override
    @SuppressWarnings("unchecked")
    public <P, C> C get(NamespacedKey key, PersistentDataType<P, C> type) {
        Object t = tags.get(key.toString());
        return t == null ? null : (C) fromTag(type, t, CONTEXT);
    }

    @Override
    public <P, C> C getOrDefault(NamespacedKey key, PersistentDataType<P, C> type, C def) {
        C c = get(key, type);
        return c != null ? c : def;
    }

    @Override
    public PersistentDataType<?, ?> getPrimitiveStorageType(Key key) {
        Object t = tags.get(key.asString());
        if (t == null) {
            return null;
        }
        if (t instanceof Byte) {
            return PersistentDataType.BYTE;
        }
        if (t instanceof Short) {
            return PersistentDataType.SHORT;
        }
        if (t instanceof Integer) {
            return PersistentDataType.INTEGER;
        }
        if (t instanceof Long) {
            return PersistentDataType.LONG;
        }
        if (t instanceof Float) {
            return PersistentDataType.FLOAT;
        }
        if (t instanceof Double) {
            return PersistentDataType.DOUBLE;
        }
        if (t instanceof String) {
            return PersistentDataType.STRING;
        }
        if (t instanceof byte[]) {
            return PersistentDataType.BYTE_ARRAY;
        }
        if (t instanceof int[]) {
            return PersistentDataType.INTEGER_ARRAY;
        }
        if (t instanceof long[]) {
            return PersistentDataType.LONG_ARRAY;
        }
        if (t instanceof Map) {
            return PersistentDataType.TAG_CONTAINER;
        }
        return PersistentDataType.TAG_CONTAINER_ARRAY;
    }

    @Override
    public Set<NamespacedKey> getKeys() {
        Set<NamespacedKey> out = new LinkedHashSet<>();
        for (String k : tags.keySet()) {
            NamespacedKey nk = NamespacedKey.fromString(k);
            if (nk != null) {
                out.add(nk);
            }
        }
        return out;
    }

    @Override
    public boolean isEmpty() {
        return tags.isEmpty();
    }

    @Override
    public int getSize() {
        return tags.size();
    }

    @Override
    public void copyTo(PersistentDataContainer other, boolean replace) {
        RzmcPdc o = (RzmcPdc) other;
        for (Map.Entry<String, Object> e : tags.entrySet()) {
            if (replace || !o.tags.containsKey(e.getKey())) {
                o.tags.put(e.getKey(), copyTag(e.getValue()));
            }
        }
        o.touch();
    }

    @Override
    public PersistentDataAdapterContext getAdapterContext() {
        return CONTEXT;
    }

    @Override
    public void remove(NamespacedKey key) {
        if (tags.remove(key.toString()) != null) {
            touch();
        }
    }

    @Override
    public byte[] serializeToBytes() {
        return Snbt.write(tags).getBytes(StandardCharsets.UTF_8);
    }

    @Override
    public void readFromBytes(byte[] bytes, boolean clear) {
        Map<String, Object> in = Snbt.compound(new String(bytes, StandardCharsets.UTF_8));
        if (clear) {
            tags.clear();
        }
        tags.putAll(in);
        touch();
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RzmcPdc w && Snbt.write(tags).equals(Snbt.write(w.tags));
    }

    @Override
    public int hashCode() {
        return Snbt.write(tags).hashCode();
    }

    void replaceTags(Map<String, Object> next) {
        this.tags = next;
    }
}
