package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenInternalAPIBridge;
import io.papermc.paper.command.brigadier.CommandSourceStack;
import io.papermc.paper.plugin.lifecycle.event.LifecycleEventManager;
import java.util.function.BooleanSupplier;
import java.util.function.Predicate;
import net.kyori.adventure.text.flattener.ComponentFlattener;
import org.bukkit.inventory.ItemStack;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.java.JavaPlugin;

public final class RzmcApiBridge extends GenInternalAPIBridge {
    @Override
    public LifecycleEventManager<Plugin> createPluginLifecycleEventManager(JavaPlugin plugin, BooleanSupplier registrationCheck) {
        return new RzmcLifecycleManager(plugin, registrationCheck);
    }

    @Override
    public Predicate<CommandSourceStack> restricted(Predicate<CommandSourceStack> predicate, boolean restricted) {
        return predicate;
    }

    @Override
    public org.bukkit.damage.DamageSource.Builder createDamageSourceBuilder(org.bukkit.damage.DamageType type) {
        return Proxies.damageSourceBuilder(type);
    }

    @Override
    public ItemStack createEmptyStack() {
        ItemStack s = new ItemStack(org.bukkit.Material.STONE, 1);
        s.setType(org.bukkit.Material.AIR);
        return s;
    }

    @Override
    public org.bukkit.block.Biome constructLegacyCustomBiome() {
        return (org.bukkit.block.Biome) java.lang.reflect.Proxy.newProxyInstance(RzmcApiBridge.class.getClassLoader(), new Class<?>[] {org.bukkit.block.Biome.class}, (proxy, m, a) -> {
            switch (m.getName()) {
                case "name":
                case "toString":
                    return "CUSTOM";
                case "ordinal":
                    return -1;
                case "hashCode":
                    return System.identityHashCode(proxy);
                case "equals":
                    return proxy == a[0];
                case "compareTo":
                    return 0;
                case "key":
                case "getKey":
                case "getKeyOrThrow":
                    return new org.bukkit.NamespacedKey("minecraft", "custom");
                case "getKeyOrNull":
                    return null;
                default:
                    return null;
            }
        });
    }

    @Override
    @SuppressWarnings({"unchecked", "rawtypes"})
    public <MODERN, LEGACY> org.bukkit.GameRule<LEGACY> legacyGameRuleBridge(org.bukkit.GameRule<MODERN> rule, java.util.function.Function<LEGACY, MODERN> fromLegacy, java.util.function.Function<MODERN, LEGACY> toLegacy, Class<LEGACY> legacyType) {
        return new LegacyRule<>(rule, fromLegacy, toLegacy, legacyType);
    }

    @Override
    public ComponentFlattener componentFlattener() {
        return ComponentFlattener.basic();
    }

    @Override
    public io.papermc.paper.entity.poi.PoiType.Occupancy createOccupancy(String name) {
        return (io.papermc.paper.entity.poi.PoiType.Occupancy) java.lang.reflect.Proxy.newProxyInstance(RzmcApiBridge.class.getClassLoader(), new Class<?>[] {io.papermc.paper.entity.poi.PoiType.Occupancy.class}, (proxy, m, a) -> switch (m.getName()) {
            case "toString", "name" -> name;
            case "hashCode" -> name.hashCode();
            case "equals" -> proxy == a[0];
            default -> World36.dflt(m.getReturnType());
        });
    }

    static final class LegacyRule<MODERN, LEGACY> extends org.bukkit.GameRule<LEGACY> {
        final org.bukkit.GameRule<MODERN> modern;
        final java.util.function.Function<LEGACY, MODERN> fromLegacy;
        final java.util.function.Function<MODERN, LEGACY> toLegacy;
        private final Class<LEGACY> legacyType;

        LegacyRule(org.bukkit.GameRule<MODERN> modern, java.util.function.Function<LEGACY, MODERN> fromLegacy, java.util.function.Function<MODERN, LEGACY> toLegacy, Class<LEGACY> legacyType) {
            this.modern = modern;
            this.fromLegacy = fromLegacy;
            this.toLegacy = toLegacy;
            this.legacyType = legacyType;
        }

        @Override
        public String getName() {
            return modern.getName();
        }

        @Override
        public Class<LEGACY> getType() {
            return legacyType;
        }

        @Override
        public LEGACY getDefaultValue() {
            return toLegacy.apply(modern.getDefaultValue());
        }

        @Override
        public String translationKey() {
            return modern.translationKey();
        }

        @Override
        public org.bukkit.NamespacedKey getKey() {
            return modern.getKey();
        }

        @Override
        public boolean is(net.kyori.adventure.key.Key other) {
            return modern.getKey().equals(other);
        }

        @Override
        public boolean is(io.papermc.paper.registry.TypedKey<org.bukkit.GameRule<LEGACY>> other) {
            return modern.getKey().equals(other.key());
        }

        @Override
        public boolean is(io.papermc.paper.registry.tag.TagKey<org.bukkit.GameRule<LEGACY>> tag) {
            return false;
        }

        @Override
        public String toString() {
            return "GameRule{" + modern.getKey() + "}";
        }
    }
}
