package dev.rzmc.bridge;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.util.LinkedHashMap;
import java.util.Map;
import org.bukkit.configuration.serialization.ConfigurationSerializable;

public final class Components {
    private Components() {
    }

    @SuppressWarnings("unchecked")
    public static <T> T make(Class<T> type) {
        Map<String, Object> props = new LinkedHashMap<>();
        InvocationHandler h = (proxy, m, a) -> {
            switch (m.getName()) {
                case "toString":
                    return type.getSimpleName() + props;
                case "hashCode":
                    return props.hashCode();
                case "equals":
                    return a[0] != null && Proxy.isProxyClass(a[0].getClass()) && a[0].toString().equals(proxy.toString());
                case "serialize":
                    return new LinkedHashMap<>(props);
                case "addRule": {
                    if (type == org.bukkit.inventory.meta.components.ToolComponent.class && a != null && a.length == 3) {
                        org.bukkit.inventory.meta.components.ToolComponent.ToolRule rule = make(org.bukkit.inventory.meta.components.ToolComponent.ToolRule.class);
                        rule.setBlocks(a[0] instanceof org.bukkit.Material mat ? java.util.List.of(mat) : a[0] instanceof org.bukkit.Tag<?> tag ? new java.util.ArrayList<>((java.util.Collection<org.bukkit.Material>) tag.getValues()) : (java.util.Collection<org.bukkit.Material>) a[0]);
                        rule.setSpeed((Float) a[1]);
                        rule.setCorrectForDrops((Boolean) a[2]);
                        ((java.util.List<Object>) props.computeIfAbsent("rule", x -> new java.util.ArrayList<>())).add(rule);
                        return rule;
                    }
                    return Bag.call(props, m.getName(), a == null ? new Object[0] : a, m.getReturnType());
                }
                case "setBlocks": {
                    Object arg = a != null && a.length == 1 ? a[0] : null;
                    if (arg instanceof org.bukkit.Material mat) {
                        props.put("block", new java.util.ArrayList<>(java.util.List.of(mat)));
                        return null;
                    }
                    if (arg instanceof org.bukkit.Tag<?> tag) {
                        props.put("block", new java.util.ArrayList<>(tag.getValues()));
                        return null;
                    }
                    return Bag.call(props, m.getName(), a == null ? new Object[0] : a, m.getReturnType());
                }
                default:
                    return Bag.call(props, m.getName(), a == null ? new Object[0] : a, m.getReturnType());
            }
        };
        return (T) Proxy.newProxyInstance(Components.class.getClassLoader(), new Class<?>[] {type, ConfigurationSerializable.class}, h);
    }
}
