package dev.rzmc.bridge;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.rzmc.bridge.gen.GenAttributeInstance;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import org.bukkit.NamespacedKey;
import org.bukkit.Registry;
import org.bukkit.attribute.Attribute;
import org.bukkit.attribute.AttributeInstance;
import org.bukkit.attribute.AttributeModifier;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;

public final class LivingOps {
    private static final Map<String, RzmcAttribute> ATTRS = new LinkedHashMap<>();

    private LivingOps() {
    }

    public static List<PotionEffect> effects(UUID id) {
        List<PotionEffect> out = new ArrayList<>();
        String r = Ops.call("entity.effects", id.toString());
        if (r == null || r.isEmpty()) {
            return out;
        }
        try {
            for (JsonElement e : JsonParser.parseString(r).getAsJsonArray()) {
                JsonObject o = e.getAsJsonObject();
                PotionEffectType t = Registry.EFFECT.get(NamespacedKey.fromString(o.get("type").getAsString()));
                if (t != null) {
                    out.add(new PotionEffect(t, o.get("duration").getAsInt(), o.get("amplifier").getAsInt(), o.has("ambient") && o.get("ambient").getAsBoolean(), !o.has("particles") || o.get("particles").getAsBoolean(), !o.has("icon") || o.get("icon").getAsBoolean()));
                }
            }
        } catch (RuntimeException ignored) {
        }
        return out;
    }

    public static boolean addEffect(UUID id, PotionEffect e, boolean force) {
        JsonObject o = new JsonObject();
        o.addProperty("type", e.getType().getKey().toString());
        o.addProperty("duration", e.getDuration());
        o.addProperty("amplifier", e.getAmplifier());
        o.addProperty("ambient", e.isAmbient());
        o.addProperty("particles", e.hasParticles());
        o.addProperty("icon", e.hasIcon());
        String r = Ops.call("entity.effect.add", id.toString(), o.toString(), Boolean.toString(force));
        return r == null || !r.equals("false");
    }

    public static boolean addEffects(UUID id, Collection<PotionEffect> es) {
        boolean all = true;
        for (PotionEffect e : es) {
            all &= addEffect(id, e, true);
        }
        return all;
    }

    public static PotionEffect effect(UUID id, PotionEffectType type) {
        for (PotionEffect e : effects(id)) {
            if (e.getType().equals(type)) {
                return e;
            }
        }
        return null;
    }

    public static void removeEffect(UUID id, PotionEffectType type) {
        Ops.call("entity.effect.remove", id.toString(), type.getKey().toString());
    }

    public static void clearEffects(UUID id) {
        for (PotionEffect e : effects(id)) {
            removeEffect(id, e.getType());
        }
    }

    public static AttributeInstance attribute(UUID id, Attribute a) {
        if (a == null) {
            throw new NullPointerException("attribute");
        }
        return ATTRS.computeIfAbsent(id + "|" + a.getKey(), k -> new RzmcAttribute(id, a));
    }

    static void forget(UUID id) {
        ATTRS.keySet().removeIf(k -> k.startsWith(id.toString()));
    }

    static final class RzmcAttribute extends GenAttributeInstance {
        private final UUID id;
        private final Attribute attribute;
        private final Map<NamespacedKey, AttributeModifier> modifiers = new LinkedHashMap<>();
        private double base = Double.NaN;

        RzmcAttribute(UUID id, Attribute attribute) {
            this.id = id;
            this.attribute = attribute;
        }

        private String key() {
            return attribute.getKey().toString();
        }

        @Override
        public Attribute getAttribute() {
            return attribute;
        }

        @Override
        public double getBaseValue() {
            double v = Ops.number("entity.attribute.get", Double.NaN, id.toString(), key(), "base");
            if (!Double.isNaN(v)) {
                base = v;
            }
            return Double.isNaN(base) ? getDefaultValue() : base;
        }

        @Override
        public void setBaseValue(double value) {
            base = value;
            Ops.call("entity.attribute.set", id.toString(), key(), "base", Double.toString(value));
        }

        @Override
        public Collection<AttributeModifier> getModifiers() {
            return new ArrayList<>(modifiers.values());
        }

        @Override
        public void addModifier(AttributeModifier m) {
            if (modifiers.containsKey(m.getKey())) {
                throw new IllegalArgumentException("Modifier is already applied on this attribute!");
            }
            modifiers.put(m.getKey(), m);
            Ops.call("entity.attribute.modifier", id.toString(), key(), m.getKey().toString(), Double.toString(m.getAmount()), m.getOperation().name(), m.getSlotGroup().toString(), "add");
        }

        @Override
        public void addTransientModifier(AttributeModifier m) {
            addModifier(m);
        }

        @Override
        public AttributeModifier getModifier(net.kyori.adventure.key.Key key) {
            for (AttributeModifier m : modifiers.values()) {
                if (m.getKey().asString().equals(key.asString())) {
                    return m;
                }
            }
            return null;
        }

        @Override
        public void removeModifier(net.kyori.adventure.key.Key key) {
            AttributeModifier m = getModifier(key);
            if (m != null) {
                removeModifier(m);
            }
        }

        @Override
        @SuppressWarnings("deprecation")
        public AttributeModifier getModifier(UUID uuid) {
            for (AttributeModifier m : modifiers.values()) {
                if (uuid.equals(m.getUniqueId())) {
                    return m;
                }
            }
            return null;
        }

        @Override
        public void removeModifier(UUID uuid) {
            AttributeModifier m = getModifier(uuid);
            if (m != null) {
                removeModifier(m);
            }
        }

        @Override
        public void removeModifier(AttributeModifier m) {
            if (modifiers.remove(m.getKey()) != null) {
                Ops.call("entity.attribute.modifier", id.toString(), key(), m.getKey().toString(), "0", m.getOperation().name(), "any", "remove");
            }
        }

        @Override
        public double getValue() {
            double v = Ops.number("entity.attribute.get", Double.NaN, id.toString(), key(), "value");
            if (!Double.isNaN(v)) {
                return v;
            }
            double value = getBaseValue();
            double add = 0;
            double mulBase = 0;
            double mulTotal = 1;
            for (AttributeModifier m : modifiers.values()) {
                switch (m.getOperation()) {
                    case ADD_NUMBER -> add += m.getAmount();
                    case ADD_SCALAR -> mulBase += m.getAmount();
                    case MULTIPLY_SCALAR_1 -> mulTotal *= 1 + m.getAmount();
                }
            }
            value += add;
            value += getBaseValue() * mulBase;
            value *= mulTotal;
            return value;
        }

        @Override
        public double getDefaultValue() {
            return Ops.number("attribute.default", defaultOf(attribute.getKey().getKey()), key());
        }

        static double defaultOf(String k) {
            return switch (k) {
                case "max_health" -> 20.0;
                case "movement_speed" -> 0.1;
                case "attack_damage" -> 1.0;
                case "attack_speed" -> 4.0;
                case "armor", "armor_toughness", "knockback_resistance", "luck", "attack_knockback" -> 0.0;
                case "follow_range" -> 32.0;
                case "flying_speed" -> 0.4;
                case "scale", "gravity" -> k.equals("gravity") ? 0.08 : 1.0;
                case "step_height" -> 0.6;
                case "jump_strength" -> 0.42;
                case "block_interaction_range" -> 4.5;
                case "entity_interaction_range" -> 3.0;
                default -> 0.0;
            };
        }
    }
}
