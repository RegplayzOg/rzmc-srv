package dev.rzmc.bridge;

import java.util.Locale;
import org.bukkit.NamespacedKey;

public final class RegData {
    private RegData() {
    }

    public static Object call(String registry, NamespacedKey key, String method, Object[] args, Class<?> rt, Class<?> elem) {
        String[] all = new String[args.length + 3];
        all[0] = registry.toLowerCase(Locale.ROOT);
        all[1] = key.asString();
        all[2] = method;
        String[] enc = Wire.encodeAll(args);
        System.arraycopy(enc, 0, all, 3, enc.length);
        String r = Natives.op("registry.get", all);
        if (r != null) {
            return Wire.decode(r, rt, elem);
        }
        if (registry.equals("GameRule")) {
            Object d = RegDefaults.value(registry, key, method);
            if (d != null) {
                return d;
            }
        }
        switch (method) {
            case "getName":
                return key.getKey().toUpperCase(Locale.ROOT);
            case "getMaxLevel":
            case "getStartLevel":
                return 1;
            case "translationKey":
                return (registry.equals("PotionEffectType") ? "effect." : registry.equals("Enchantment") ? "enchantment." : "structure.") + key.getNamespace() + "." + key.getKey();
            case "getId":
                return Math.abs(key.hashCode() % 1000);
            default:
                Missing.hit(registry + "#" + method);
                return Bag.defaultFor(rt);
        }
    }
}
