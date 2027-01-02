package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenLivingEntity;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Location;
import org.bukkit.Server;
import org.bukkit.World;
import org.bukkit.entity.EntityType;

public class RzmcLivingEntity extends GenLivingEntity {

    @Override
    protected String rzmcOwner() {
        return "entity|" + id;
    }
    protected final UUID id;

    RzmcLivingEntity(UUID id) {
        this.id = id;
    }

    @Override
    public UUID getUniqueId() {
        return id;
    }

    @Override
    public int getEntityId() {
        return EntityOps.numericId(id);
    }

    @Override
    public EntityType getType() {
        return EntityOps.type(id);
    }

    @Override
    public Location getLocation() {
        return EntityOps.location(id);
    }

    @Override
    public World getWorld() {
        return EntityOps.world(id);
    }

    @Override
    public double getWidth() {
        return EntitySizes.of(getType())[0];
    }

    @Override
    public double getHeight() {
        return EntitySizes.of(getType())[1];
    }

    @Override
    public org.bukkit.util.BoundingBox getBoundingBox() {
        return EntitySizes.box(getLocation(), getWidth(), getHeight());
    }

    @Override
    public double getEyeHeight() {
        return EntitySizes.of(getType())[2];
    }

    @Override
    public double getEyeHeight(boolean ignorePose) {
        return getEyeHeight();
    }

    @Override
    public Location getEyeLocation() {
        Location at = getLocation();
        return at == null ? null : at.add(0, getEyeHeight(), 0);
    }

    @Override
    public boolean isValid() {
        return EntityOps.valid(id);
    }

    @Override
    public boolean isDead() {
        return !EntityOps.valid(id);
    }

    @Override
    public io.papermc.paper.threadedregions.scheduler.EntityScheduler getScheduler() {
        return Rzmc.scheduler().entity();
    }

    @Override
    public net.kyori.adventure.sound.Sound.Source soundSource() {
        return net.kyori.adventure.sound.Sound.Source.NEUTRAL;
    }

    @Override
    public Server getServer() {
        return Rzmc.server();
    }

    @Override
    public String getName() {
        return getType().name();
    }

    @Override
    public Component name() {
        return Component.text(getName());
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof org.bukkit.entity.Entity e && e.getUniqueId().equals(id);
    }

    @Override
    public int hashCode() {
        return id.hashCode();
    }

    @Override
    public String toString() {
        return "CraftLivingEntity{id=" + id + "}";
    }

    @Override
    public void setMetadata(String key, org.bukkit.metadata.MetadataValue value) {
        Extras.setMetadata(rzmcOwner(), key, value);
    }

    @Override
    public java.util.List<org.bukkit.metadata.MetadataValue> getMetadata(String key) {
        return Extras.getMetadata(rzmcOwner(), key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Extras.hasMetadata(rzmcOwner(), key);
    }

    @Override
    public void removeMetadata(String key, org.bukkit.plugin.Plugin plugin) {
        Extras.removeMetadata(rzmcOwner(), key, plugin);
    }

    @Override
    public org.bukkit.persistence.PersistentDataContainer getPersistentDataContainer() {
        return RzmcPdc.holder("entity", getUniqueId().toString());
    }

    @Override
    public boolean addPotionEffect(org.bukkit.potion.PotionEffect effect) {
        return LivingOps.addEffect(getUniqueId(), effect, true);
    }

    @Override
    public boolean addPotionEffect(org.bukkit.potion.PotionEffect effect, boolean force) {
        return LivingOps.addEffect(getUniqueId(), effect, force);
    }

    @Override
    public boolean addPotionEffects(java.util.Collection<org.bukkit.potion.PotionEffect> effects) {
        return LivingOps.addEffects(getUniqueId(), effects);
    }

    @Override
    public boolean hasPotionEffect(org.bukkit.potion.PotionEffectType type) {
        return LivingOps.effect(getUniqueId(), type) != null;
    }

    @Override
    public org.bukkit.potion.PotionEffect getPotionEffect(org.bukkit.potion.PotionEffectType type) {
        return LivingOps.effect(getUniqueId(), type);
    }

    @Override
    public void removePotionEffect(org.bukkit.potion.PotionEffectType type) {
        LivingOps.removeEffect(getUniqueId(), type);
    }

    @Override
    public java.util.Collection<org.bukkit.potion.PotionEffect> getActivePotionEffects() {
        return LivingOps.effects(getUniqueId());
    }

    @Override
    public boolean clearActivePotionEffects() {
        boolean any = !LivingOps.effects(getUniqueId()).isEmpty();
        LivingOps.clearEffects(getUniqueId());
        return any;
    }

    @Override
    public org.bukkit.attribute.AttributeInstance getAttribute(org.bukkit.attribute.Attribute attribute) {
        return LivingOps.attribute(getUniqueId(), attribute);
    }

    @Override
    public org.bukkit.inventory.EntityEquipment getEquipment() {
        return Equipment35.of(this);
    }

    @Override
    public java.util.concurrent.CompletableFuture<Boolean> teleportAsync(Location location, org.bukkit.event.player.PlayerTeleportEvent.TeleportCause cause, io.papermc.paper.entity.TeleportFlag... flags) {
        return java.util.concurrent.CompletableFuture.completedFuture(teleport(location, cause, flags));
    }

    @Override
    public boolean spawnAt(Location location, org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason reason) {
        return World36.spawnAtReal(this, location, reason);
    }

    @Override
    public void addAdditionalAlliedRule(net.kyori.adventure.key.Key a0, java.util.function.Predicate<org.bukkit.entity.Entity> a1) {
        Ops36.addRule(getUniqueId(), a0, a1);
    }

    @Override
    public java.util.Map<net.kyori.adventure.key.Key, java.util.function.Predicate<org.bukkit.entity.Entity>> getAdditionalAlliedRules() {
        return Ops36.rules(getUniqueId());
    }

    @Override
    public void removeAdditionalAlliedRule(net.kyori.adventure.key.Key a0) {
        Ops36.removeRule(getUniqueId(), a0);
    }

    @Override
    public void removeAdditionalAlliedRule(net.kyori.adventure.key.Namespaced a0) {
        Ops36.removeRule(getUniqueId(), a0);
    }

    @Override
    public boolean isAlliedTo(org.bukkit.entity.Entity a0) {
        return Ops36.allied(getUniqueId(), a0, Bag.asBool(Props.forward(rzmcOwner(), "isAlliedTo", "Entity#isAlliedTo(Entity)", new Object[] {a0}, boolean.class, null)));
    }

    @Override
    public org.bukkit.event.entity.EntityDamageEvent getLastDamageCause() {
        return Ops36.lastDamage(this);
    }

    @Override
    public void setLastDamageCause(org.bukkit.event.entity.EntityDamageEvent a0) {
        Ops36.setLastDamage(this, a0);
    }

    @Override
    public boolean isInvulnerableTo(org.bukkit.damage.DamageSource a0) {
        return Ops36.invulnerableTo(this, a0);
    }

    @Override
    public org.bukkit.entity.EntitySnapshot createSnapshot() {
        return Ops36.snapshot(this);
    }

    @Override
    public <T> T getData(io.papermc.paper.datacomponent.DataComponentType.Valued<T> a0) {
        return Ops36.componentValue(this, a0);
    }

    @Override
    public <T> T getDataOrDefault(io.papermc.paper.datacomponent.DataComponentType.Valued<? extends T> a0, T a1) {
        T v = Ops36.componentValue(this, a0);
        return v != null ? v : a1;
    }

    @Override
    public boolean hasData(io.papermc.paper.datacomponent.DataComponentType a0) {
        return Ops36.hasComponent(this, a0);
    }

    @Override
    public io.papermc.paper.world.damagesource.CombatTracker getCombatTracker() {
        return Ops36.combatTracker(this);
    }

    @Override
    public <T> T getMemory(org.bukkit.entity.memory.MemoryKey<T> a0) {
        return Ops36.getMemory(this, a0);
    }

    @Override
    public <T> void setMemory(org.bukkit.entity.memory.MemoryKey<T> a0, T a1) {
        Ops36.setMemory(this, a0, a1);
    }
}
