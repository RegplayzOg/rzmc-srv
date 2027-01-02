package dev.rzmc.bridge;

import io.papermc.paper.plugin.lifecycle.event.LifecycleEvent;
import io.papermc.paper.plugin.lifecycle.event.LifecycleEventManager;
import io.papermc.paper.plugin.lifecycle.event.handler.LifecycleEventHandler;
import io.papermc.paper.plugin.lifecycle.event.handler.configuration.LifecycleEventHandlerConfiguration;
import io.papermc.paper.plugin.lifecycle.event.types.RzmcLifecycleProvider;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BooleanSupplier;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.java.JavaPlugin;

public final class RzmcLifecycleManager implements LifecycleEventManager<Plugin> {
    private final JavaPlugin plugin;
    private final BooleanSupplier registrationAllowed;
    private final List<RzmcLifecycleProvider.Config<?>> configs = new ArrayList<>();
    private boolean commandsFired;

    RzmcLifecycleManager(JavaPlugin plugin, BooleanSupplier registrationAllowed) {
        this.plugin = plugin;
        this.registrationAllowed = registrationAllowed;
    }

    @Override
    public void registerEventHandler(LifecycleEventHandlerConfiguration<? super Plugin> configuration) {
        if (!registrationAllowed.getAsBoolean()) {
            throw new IllegalStateException("Cannot register lifecycle event handlers at this time");
        }
        if (configuration instanceof RzmcLifecycleProvider.Config<?> c) {
            synchronized (configs) {
                configs.add(c);
            }
            Rzmc.lifecycleManagers().add(this);
        }
    }

    JavaPlugin plugin() {
        return plugin;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    void fire(String type, LifecycleEvent event) {
        List<RzmcLifecycleProvider.Config<?>> copy;
        synchronized (configs) {
            copy = new ArrayList<>(configs);
        }
        copy.sort((a, b) -> Integer.compare(a.priority, b.priority));
        for (RzmcLifecycleProvider.Config<?> c : copy) {
            if (c.type.equals(type)) {
                try {
                    ((LifecycleEventHandler) c.handler).run(event);
                } catch (Throwable t) {
                    plugin.getLogger().log(java.util.logging.Level.SEVERE, "Could not run lifecycle handler " + type, t);
                }
            }
        }
    }

    boolean takeCommandsFire() {
        if (commandsFired) {
            return false;
        }
        commandsFired = true;
        return true;
    }
}
