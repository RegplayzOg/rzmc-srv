package io.papermc.paper.plugin.lifecycle.event.types;

import io.papermc.paper.plugin.bootstrap.BootstrapContext;
import io.papermc.paper.plugin.lifecycle.event.LifecycleEvent;
import io.papermc.paper.plugin.lifecycle.event.LifecycleEventOwner;
import io.papermc.paper.plugin.lifecycle.event.handler.LifecycleEventHandler;
import io.papermc.paper.plugin.lifecycle.event.handler.configuration.LifecycleEventHandlerConfiguration;
import io.papermc.paper.plugin.lifecycle.event.handler.configuration.PrioritizedLifecycleEventHandlerConfiguration;
import io.papermc.paper.plugin.lifecycle.event.registrar.ReloadableRegistrarEvent;
import io.papermc.paper.registry.RegistryKey;

public final class RzmcLifecycleProvider implements LifecycleEventTypeProvider {
    public static final class Config<O extends LifecycleEventOwner> implements PrioritizedLifecycleEventHandlerConfiguration<O> {
        public final String type;
        public final LifecycleEventHandler<? extends LifecycleEvent> handler;
        public int priority;
        public boolean monitor;

        Config(String type, LifecycleEventHandler<? extends LifecycleEvent> handler) {
            this.type = type;
            this.handler = handler;
        }

        @Override
        public PrioritizedLifecycleEventHandlerConfiguration<O> priority(int priority) {
            this.priority = priority;
            return this;
        }

        @Override
        public PrioritizedLifecycleEventHandlerConfiguration<O> monitor() {
            this.monitor = true;
            return this;
        }
    }

    static final class RzmcType<O extends LifecycleEventOwner, E extends LifecycleEvent> implements LifecycleEventType.Prioritizable<O, E> {
        private final String name;

        RzmcType(String name) {
            this.name = name;
        }

        @Override
        public String name() {
            return name;
        }

        @Override
        public PrioritizedLifecycleEventHandlerConfiguration<O> newHandler(LifecycleEventHandler<? super E> handler) {
            return new Config<>(name, handler);
        }
    }

    @Override
    public <O extends LifecycleEventOwner, E extends LifecycleEvent> LifecycleEventType.Monitorable<O, E> monitor(String name, Class<? extends O> owner) {
        throw new UnsupportedOperationException("Rzmc does not implement LifecycleEventTypeProvider#monitor yet");
    }

    @Override
    public <O extends LifecycleEventOwner, E extends LifecycleEvent> LifecycleEventType.Prioritizable<O, E> prioritized(String name, Class<? extends O> owner) {
        return new RzmcType<>(name);
    }

    @Override
    public TagEventTypeProvider tagProvider() {
        return new TagEventTypeProvider() {
            @Override
            public <T> LifecycleEventType.Prioritizable<BootstrapContext, ReloadableRegistrarEvent<io.papermc.paper.tag.PreFlattenTagRegistrar<T>>> preFlatten(RegistryKey<T> key) {
                return new RzmcType<>("pre_flatten_" + key.key().asString());
            }

            @Override
            public <T> LifecycleEventType.Prioritizable<BootstrapContext, ReloadableRegistrarEvent<io.papermc.paper.tag.PostFlattenTagRegistrar<T>>> postFlatten(RegistryKey<T> key) {
                return new RzmcType<>("post_flatten_" + key.key().asString());
            }
        };
    }

    public static String typeName(LifecycleEventHandlerConfiguration<?> config) {
        return config instanceof Config<?> c ? c.type : null;
    }
}
