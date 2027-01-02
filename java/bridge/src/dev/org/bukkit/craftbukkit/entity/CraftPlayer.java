package org.bukkit.craftbukkit.entity;

import com.destroystokyo.paper.profile.ProfileProperty;
import com.google.common.collect.ImmutableMultimap;
import com.google.common.collect.Multimap;
import com.mojang.authlib.GameProfile;
import com.mojang.authlib.properties.Property;
import com.mojang.authlib.properties.PropertyMap;
import dev.rzmc.bridge.NmsBridge;
import net.minecraft.server.level.ServerPlayer;

public abstract class CraftPlayer extends CraftHumanEntity {
    public abstract void addChannel(String channel);

    public abstract void removeChannel(String channel);

    public ServerPlayer getHandle() {
        return NmsBridge.handle(getUniqueId());
    }

    public void refreshPlayer() {
        dev.rzmc.bridge.Ops.call("player.refresh_profile", getUniqueId().toString());
    }

    public GameProfile getProfile() {
        com.destroystokyo.paper.profile.PlayerProfile pp = getPlayerProfile();
        Multimap<String, Property> props = ImmutableMultimap.of();
        if (pp.getProperties() != null && !pp.getProperties().isEmpty()) {
            com.google.common.collect.ImmutableMultimap.Builder<String, Property> b = ImmutableMultimap.builder();
            for (ProfileProperty p : pp.getProperties()) {
                b.put(p.getName(), new Property(p.getName(), p.getValue(), p.getSignature()));
            }
            props = b.build();
        }
        return new GameProfile(getUniqueId(), getName(), new PropertyMap(props));
    }
}
