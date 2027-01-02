package dev.rzmc.bridge;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.LivingEntity;

public final class Ents {
    private static final Map<Class<?>, Map<String, Method>> LOOKUP = new ConcurrentHashMap<>();

    private Ents() {
    }

    public static Entity of(UUID id) {
        EntityType type = EntityOps.type(id);
        Class<? extends Entity> iface = type == EntityType.UNKNOWN ? null : type.getEntityClass();
        boolean living = iface != null && LivingEntity.class.isAssignableFrom(iface);
        Entity base = living || iface == null ? new RzmcLivingEntity(id) : new RzmcEntity(id);
        if (iface == null || iface == Entity.class || iface == LivingEntity.class) {
            return base;
        }
        return (Entity) Proxy.newProxyInstance(Ents.class.getClassLoader(), new Class<?>[] {iface}, new Handler(id, base));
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
        private final UUID id;
        private final Entity base;

        Handler(UUID id, Entity base) {
            this.id = id;
            this.base = base;
        }

        @Override
        public Object invoke(Object proxy, Method m, Object[] args) throws Throwable {
            if (m.getDeclaringClass() == Object.class) {
                return switch (m.getName()) {
                    case "hashCode" -> id.hashCode();
                    case "equals" -> args[0] instanceof Entity e && e.getUniqueId().equals(id);
                    default -> "CraftEntity{id=" + id + "}";
                };
            }
            Method target = find(base.getClass(), m);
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
            if (rt == com.destroystokyo.paper.entity.Pathfinder.class) {
                return Proxy.newProxyInstance(Ents.class.getClassLoader(), new Class<?>[] {rt}, (pp, pm, pa) -> switch (pm.getName()) {
                    case "getMob" -> proxy;
                    case "hashCode" -> id.hashCode();
                    case "equals" -> pa[0] == pp;
                    case "toString" -> "RzmcPathfinder{" + id + "}";
                    default -> Bag.defaultFor(pm.getReturnType());
                });
            }
            Object typed = TypedProps.handle((Entity) proxy, m, args);
            if (!TypedProps.isNone(typed)) {
                return typed;
            }
            String sig = m.getDeclaringClass().getSimpleName() + "#" + m.getName() + "(" + paramNames(m) + ")";
            Object r = Props.forward("entity|" + id, m.getName(), sig, args == null ? new Object[0] : args, rt, elem);
            if (rt.isPrimitive() && r == null) {
                return Bag.defaultFor(rt);
            }
            return r;
        }

        private static String paramNames(Method m) {
            StringBuilder sb = new StringBuilder();
            for (Class<?> p : m.getParameterTypes()) {
                sb.append(sb.length() == 0 ? "" : ",").append(p.getSimpleName());
            }
            return sb.toString();
        }
    }
}
