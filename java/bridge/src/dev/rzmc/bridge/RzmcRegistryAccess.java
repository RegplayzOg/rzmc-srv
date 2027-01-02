package dev.rzmc.bridge;

import io.papermc.paper.registry.RegistryAccess;
import io.papermc.paper.registry.RegistryKey;
import org.bukkit.Keyed;
import org.bukkit.Registry;

public final class RzmcRegistryAccess implements RegistryAccess {
    @Override
    public <T extends Keyed> Registry<T> getRegistry(Class<T> type) {
        return Registries.of(type);
    }

    @Override
    public <T extends Keyed> Registry<T> getRegistry(RegistryKey<T> key) {
        return Registries.of(key);
    }
}
