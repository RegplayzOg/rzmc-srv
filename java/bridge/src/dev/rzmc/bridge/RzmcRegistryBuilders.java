package dev.rzmc.bridge;

import io.papermc.paper.dialog.Dialog;
import io.papermc.paper.registry.RegistryBuilder;
import io.papermc.paper.registry.RegistryBuilderFactory;
import io.papermc.paper.registry.RegistryElement;
import io.papermc.paper.registry.RegistryKey;
import io.papermc.paper.registry.TypedKey;
import io.papermc.paper.registry.data.RegistryBuilderProvider;
import io.papermc.paper.registry.data.dialog.DialogRegistryEntry;
import io.papermc.paper.registry.holder.RegistryHolder;
import java.util.function.Consumer;
import org.bukkit.Keyed;

public final class RzmcRegistryBuilders implements RegistryBuilderProvider {
    @Override
    @SuppressWarnings("unchecked")
    public <T extends RegistryElement.Inlineable<T, ?, B> & Keyed, B extends RegistryBuilder<T>> T create(RegistryKey<T> key, Consumer<RegistryBuilderFactory<T, ? extends B>> consumer) {
        if (!key.key().asString().equals("minecraft:dialog")) {
            throw new UnsupportedOperationException("Rzmc cannot build inline entries of " + key.key().asString() + " yet");
        }
        return (T) RzmcDialogs.create((Consumer<RegistryBuilderFactory<Dialog, ? extends DialogRegistryEntry.Builder>>) (Consumer<?>) consumer);
    }

    @Override
    public <T extends RegistryElement.Buildable<T, E, ?>, E> RegistryHolder.Reference<T, E> createTransientReferenceHolder(TypedKey<T> key) {
        throw new UnsupportedOperationException("Rzmc does not implement transient registry holders yet");
    }
}
