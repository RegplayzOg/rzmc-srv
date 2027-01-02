package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenRegistry;
import io.papermc.paper.registry.RegistryKey;
import java.lang.reflect.Field;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Proxy;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.stream.Stream;
import org.bukkit.Keyed;
import org.bukkit.NamespacedKey;
import org.bukkit.Registry;

public final class Registries {
    private static final Map<Class<?>, Registry<?>> CACHE = new ConcurrentHashMap<>();
    private static final Map<String, Class<?>> KEY_TYPES = new ConcurrentHashMap<>();

    private Registries() {
    }

    @SuppressWarnings("unchecked")
    public static <T extends Keyed> Registry<T> of(Class<T> type) {
        Registry<?> r = CACHE.get(type);
        if (r == null) {
            Registry<?> made = new Impl<>(type);
            Registry<?> prev = CACHE.putIfAbsent(type, made);
            r = prev != null ? prev : made;
        }
        return (Registry<T>) r;
    }

    @SuppressWarnings("unchecked")
    public static <T extends Keyed> Registry<T> of(RegistryKey<T> key) {
        String id = key.key().asString();
        Class<?> type = KEY_TYPES.get(id);
        if (type == null) {
            for (Field f : RegistryKey.class.getFields()) {
                try {
                    if (f.get(null) instanceof RegistryKey<?> rk && f.getGenericType() instanceof ParameterizedType pt) {
                        Type arg = pt.getActualTypeArguments()[0];
                        Class<?> c = arg instanceof Class<?> cc ? cc : arg instanceof ParameterizedType p2 ? (Class<?>) p2.getRawType() : null;
                        if (c != null) {
                            KEY_TYPES.put(rk.key().asString(), c);
                        }
                    }
                } catch (ReflectiveOperationException ignored) {
                }
            }
            type = KEY_TYPES.get(id);
        }
        if (type == null) {
            throw new UnsupportedOperationException("Rzmc does not implement the registry " + id + " yet");
        }
        return (Registry<T>) of((Class<T>) type);
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static Object byKey(Class<?> type, NamespacedKey key) {
        if (!Keyed.class.isAssignableFrom(type)) {
            return null;
        }
        return of((Class<Keyed>) type).get(key);
    }

    public static final class Impl<T extends Keyed> extends GenRegistry<T> {
        private final Class<T> type;
        private final Map<NamespacedKey, T> entries = new ConcurrentHashMap<>();
        private final String registryName;

        Impl(Class<T> type) {
            this.type = type;
            String n = type.getSimpleName().replaceAll("([a-z])([A-Z])", "$1_$2").toLowerCase();
            this.registryName = n;
        }

        @SuppressWarnings("unchecked")
        private T make(NamespacedKey key) {
            if (type.isEnum()) {
                for (T c : type.getEnumConstants()) {
                    boolean same;
                    try {
                        same = c.getKey().equals(key);
                    } catch (RuntimeException e) {
                        same = false;
                    }
                    if (same || ((Enum<?>) c).name().equalsIgnoreCase(key.getKey())) {
                        return c;
                    }
                }
                return null;
            }
            if (!type.isInterface()) {
                try {
                    Class<?> c = Class.forName("dev.rzmc.bridge.reg.Reg" + type.getSimpleName());
                    return (T) c.getConstructor(NamespacedKey.class).newInstance(key);
                } catch (ReflectiveOperationException e) {
                    return null;
                }
            }
            if (type.getSimpleName().equals("BlockType") && Natives.defaultState(key.asString()) < 0) {
                return null;
            }
            java.util.List<Class<?>> ifaces = new java.util.ArrayList<>();
            ifaces.add(type);
            for (Class<?> nested : type.getDeclaredClasses()) {
                if (nested.isInterface() && type.isAssignableFrom(nested) && !nested.getSimpleName().startsWith("NonTyped")) {
                    ifaces.add(nested);
                }
            }
            return (T) Proxy.newProxyInstance(type.getClassLoader(), ifaces.toArray(new Class<?>[0]), (proxy, method, args) -> {
                switch (method.getName()) {
                    case "key":
                    case "getKey":
                    case "getKeyOrThrow":
                        return key;
                    case "asMaterial":
                        return Materials.fromKey(key.asString());
                    case "createItemStack":
                        return new RzmcItemStack(Materials.fromKey(key.asString()), args != null && args.length == 1 ? (Integer) args[0] : 1);
                    case "createBlockData":
                        return BlockDataProxy.create(Materials.fromKey(key.asString()));
                    case "toString":
                        return type.getSimpleName() + "{" + key + "}";
                    case "hashCode":
                        return key.hashCode();
                    case "equals":
                        return args[0] != null && Proxy.isProxyClass(args[0].getClass()) && args[0].toString().equals(proxy.toString());
                    default: {
                        String r = Natives.op("registry.get", new String[] {registryName, key.asString(), method.getName()});
                        if (r != null) {
                            return Wire.decode(r, method.getReturnType(), null);
                        }
                        Object dflt = RegDefaults.value(type.getSimpleName(), key, method.getName());
                        if (dflt != null) {
                            return RegDefaults.coerce(dflt, method.getReturnType());
                        }
                        return Props.soft(type.getSimpleName() + "#" + method.getName(), method.getReturnType());
                    }
                }
            });
        }

        @Override
        public T get(NamespacedKey key) {
            T v = entries.get(key);
            if (v == null) {
                v = make(key);
                if (v != null) {
                    entries.put(key, v);
                }
            }
            return v;
        }

        private List<T> all() {
            List<T> out = new ArrayList<>();
            if (type.isEnum()) {
                for (T c : type.getEnumConstants()) {
                    try {
                        c.getKey();
                        out.add(c);
                    } catch (RuntimeException ignored) {
                    }
                }
                return out;
            }
            String[] keys = Natives.registryKeys(registryName);
            if (keys != null) {
                for (String k : keys) {
                    T v = get(NamespacedKey.fromString(k.contains(":") ? k : "minecraft:" + k));
                    if (v != null) {
                        out.add(v);
                    }
                }
            }
            return out;
        }

        @Override
        public Iterator<T> iterator() {
            return all().iterator();
        }

        @Override
        public Stream<T> stream() {
            return all().stream();
        }

        @Override
        public int size() {
            return all().size();
        }

        @Override
        public NamespacedKey getKey(T value) {
            return value.getKey();
        }

        @Override
        public Stream<NamespacedKey> keyStream() {
            return all().stream().map(Keyed::getKey);
        }
    }
}
