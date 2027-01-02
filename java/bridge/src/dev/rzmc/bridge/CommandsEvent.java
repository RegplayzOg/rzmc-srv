package dev.rzmc.bridge;

import io.papermc.paper.command.brigadier.Commands;
import io.papermc.paper.plugin.lifecycle.event.registrar.ReloadableRegistrarEvent;

public final class CommandsEvent implements ReloadableRegistrarEvent<Commands> {
    private final Commands registrar;

    CommandsEvent(String plugin) {
        this.registrar = new RzmcBrigadier.Registrar(plugin);
    }

    @Override
    public Commands registrar() {
        return registrar;
    }

    @Override
    public ReloadableRegistrarEvent.Cause cause() {
        return ReloadableRegistrarEvent.Cause.INITIAL;
    }
}
