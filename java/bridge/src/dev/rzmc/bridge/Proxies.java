package dev.rzmc.bridge;

import com.destroystokyo.paper.profile.PlayerProfile;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.util.HashSet;
import java.util.UUID;
import org.bukkit.damage.DamageSource;
import org.bukkit.damage.DamageType;
import org.bukkit.entity.Entity;

public final class Proxies {
    private Proxies() {
    }

    @SuppressWarnings("unchecked")
    private static <T> T make(Class<T> type, InvocationHandler handler) {
        return (T) Proxy.newProxyInstance(Proxies.class.getClassLoader(), new Class<?>[] {type}, handler);
    }

    public static DamageSource.Builder damageSourceBuilder(DamageType type) {
        Entity[] holder = new Entity[2];
        org.bukkit.Location[] where = new org.bukkit.Location[1];
        boolean[] indirect = new boolean[1];
        return make(DamageSource.Builder.class, (proxy, method, args) -> {
            switch (method.getName()) {
                case "withCausingEntity":
                    holder[0] = (Entity) args[0];
                    return proxy;
                case "withDirectEntity":
                    holder[1] = (Entity) args[0];
                    return proxy;
                case "withDamageLocation":
                    where[0] = (org.bukkit.Location) args[0];
                    return proxy;
                case "build":
                    return damageSource(type, holder[0], holder[1], where[0]);
                case "toString":
                    return "DamageSource.Builder{" + type + "}";
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == args[0];
                default:
                    throw new UnsupportedOperationException("Rzmc does not implement DamageSource.Builder#" + method.getName() + " yet");
            }
        });
    }

    public static DamageSource damageSource(DamageType type, Entity causing, Entity direct, org.bukkit.Location where) {
        return make(DamageSource.class, (proxy, method, args) -> {
            switch (method.getName()) {
                case "getDamageType":
                    return type;
                case "getCausingEntity":
                    return causing;
                case "getDirectEntity":
                    return direct != null ? direct : causing;
                case "getDamageLocation":
                    return where;
                case "getSourceLocation":
                    return where;
                case "isIndirect":
                    return causing != direct && direct != null;
                case "toString":
                    return "DamageSource{" + type + "}";
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == args[0];
                default:
                    throw new UnsupportedOperationException("Rzmc does not implement DamageSource#" + method.getName() + " yet");
            }
        });
    }

    public static PlayerProfile profile(UUID id, String name) {
        return new RzmcProfile(id, name);
    }
}
