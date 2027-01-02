package dev.rzmc.bridge;

import com.google.common.collect.Multimap;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.kyori.adventure.text.Component;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.attribute.Attribute;
import org.bukkit.attribute.AttributeModifier;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.EquipmentSlotGroup;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.ItemRarity;
import org.bukkit.inventory.ItemStack;
import org.bukkit.Registry;

public final class ItemCodec {
    private static final Map<ItemFlag, String> HIDDEN = Map.ofEntries(
        Map.entry(ItemFlag.HIDE_ENCHANTS, "minecraft:enchantments"),
        Map.entry(ItemFlag.HIDE_ATTRIBUTES, "minecraft:attribute_modifiers"),
        Map.entry(ItemFlag.HIDE_UNBREAKABLE, "minecraft:unbreakable"),
        Map.entry(ItemFlag.HIDE_DESTROYS, "minecraft:can_break"),
        Map.entry(ItemFlag.HIDE_PLACED_ON, "minecraft:can_place_on"),
        Map.entry(ItemFlag.HIDE_ADDITIONAL_TOOLTIP, "minecraft:potion_contents"),
        Map.entry(ItemFlag.HIDE_DYE, "minecraft:dyed_color"),
        Map.entry(ItemFlag.HIDE_ARMOR_TRIM, "minecraft:trim"));

    private ItemCodec() {
    }

    public static String componentsJson(RzmcItemMeta m) {
        return components(m).toString();
    }

    public static JsonObject components(RzmcItemMeta m) {
        JsonObject o = new JsonObject();
        for (Map.Entry<String, String> e : m.raw.entrySet()) {
            if (!e.getKey().equals("minecraft:custom_data")) {
                o.add(e.getKey(), JsonParser.parseString(e.getValue()));
            }
        }
        if (m.customName != null) {
            o.add("minecraft:custom_name", JsonParser.parseString(RzmcItemMeta.GSON.serialize(m.customName)));
        }
        if (m.itemName != null) {
            o.add("minecraft:item_name", JsonParser.parseString(RzmcItemMeta.GSON.serialize(m.itemName)));
        }
        if (m.lore != null) {
            JsonArray a = new JsonArray();
            for (Component c : m.lore) {
                a.add(JsonParser.parseString(RzmcItemMeta.GSON.serialize(c)));
            }
            o.add("minecraft:lore", a);
        }
        if (!m.enchants.isEmpty()) {
            JsonObject e = new JsonObject();
            for (Map.Entry<Enchantment, Integer> en : m.enchants.entrySet()) {
                e.addProperty(en.getKey().getKey().toString(), en.getValue());
            }
            o.add("minecraft:enchantments", e);
        }
        Object stored = m.bag.get("storedenchant");
        if (stored instanceof Map<?, ?> sm && !sm.isEmpty()) {
            JsonObject e = new JsonObject();
            for (Map.Entry<?, ?> en : sm.entrySet()) {
                e.addProperty(((Enchantment) en.getKey()).getKey().toString(), (Integer) en.getValue());
            }
            o.add("minecraft:stored_enchantments", e);
        }
        if (m.customModelData != null) {
            JsonObject c = new JsonObject();
            JsonArray f = new JsonArray();
            f.add(m.customModelData.floatValue());
            c.add("floats", f);
            o.add("minecraft:custom_model_data", c);
        }
        ItemComponents.encode(m.bag, o);
        if (m.unbreakable) {
            o.add("minecraft:unbreakable", new JsonObject());
        }
        if (m.damage != null) {
            o.addProperty("minecraft:damage", m.damage);
        }
        if (m.maxDamage != null) {
            o.addProperty("minecraft:max_damage", m.maxDamage);
        }
        if (m.repairCost != null) {
            o.addProperty("minecraft:repair_cost", m.repairCost);
        }
        if (m.enchantable != null) {
            JsonObject c = new JsonObject();
            c.addProperty("value", m.enchantable);
            o.add("minecraft:enchantable", c);
        }
        if (m.maxStack != null) {
            o.addProperty("minecraft:max_stack_size", m.maxStack);
        }
        if (m.glint != null) {
            o.addProperty("minecraft:enchantment_glint_override", m.glint);
        }
        if (m.rarity != null) {
            o.addProperty("minecraft:rarity", m.rarity.name().toLowerCase(Locale.ROOT));
        }
        if (m.itemModel != null) {
            o.addProperty("minecraft:item_model", m.itemModel.toString());
        }
        if (m.tooltipStyle != null) {
            o.addProperty("minecraft:tooltip_style", m.tooltipStyle.toString());
        }
        if (m.glider) {
            o.add("minecraft:glider", new JsonObject());
        }
        if (m.hideTooltip || !m.flags.isEmpty()) {
            JsonObject t = new JsonObject();
            t.addProperty("hide_tooltip", m.hideTooltip);
            JsonArray h = new JsonArray();
            for (ItemFlag f : m.flags) {
                String id = HIDDEN.get(f);
                if (id != null) {
                    h.add(id);
                }
            }
            t.add("hidden_components", h);
            o.add("minecraft:tooltip_display", t);
        }
        if (m.attributes != null && !m.attributes.isEmpty()) {
            JsonArray a = new JsonArray();
            for (Map.Entry<Attribute, AttributeModifier> e : m.attributes.entries()) {
                JsonObject x = new JsonObject();
                x.addProperty("type", e.getKey().getKey().toString());
                x.addProperty("id", e.getValue().getKey().toString());
                x.addProperty("amount", e.getValue().getAmount());
                x.addProperty("operation", switch (e.getValue().getOperation()) {
                    case ADD_NUMBER -> "add_value";
                    case ADD_SCALAR -> "add_multiplied_base";
                    case MULTIPLY_SCALAR_1 -> "add_multiplied_total";
                });
                x.addProperty("slot", e.getValue().getSlotGroup().toString());
                a.add(x);
            }
            JsonObject am = new JsonObject();
            am.add("modifiers", a);
            o.add("minecraft:attribute_modifiers", am);
        }
        Object color = m.bag.get("color");
        if (color instanceof org.bukkit.Color c && m.type.name().startsWith("LEATHER_")) {
            JsonObject d = new JsonObject();
            d.addProperty("rgb", c.asRGB());
            o.add("minecraft:dyed_color", d);
        }
        potionEncode(m, o);
        Map<String, Object> cd = Snbt.compound(m.raw.get("minecraft:custom_data"));
        if (!m.pdc.isEmpty()) {
            cd.put("PublicBukkitValues", m.pdc.tags());
        }
        if (!cd.isEmpty()) {
            o.addProperty("minecraft:custom_data", Snbt.write(cd));
        }
        return o;
    }

    public static RzmcItemMeta metaFrom(Material type, JsonObject comps) {
        RzmcItemMeta m = Metas.forMaterial(type);
        if (comps == null) {
            return m;
        }
        for (Map.Entry<String, JsonElement> e : comps.entrySet()) {
            String k = e.getKey();
            JsonElement v = e.getValue();
            switch (k) {
                case "minecraft:custom_name" -> m.customName = RzmcItemMeta.GSON.deserialize(v.toString());
                case "minecraft:item_name" -> m.itemName = RzmcItemMeta.GSON.deserialize(v.toString());
                case "minecraft:lore" -> {
                    m.lore = new ArrayList<>();
                    for (JsonElement x : v.getAsJsonArray()) {
                        m.lore.add(RzmcItemMeta.GSON.deserialize(x.toString()));
                    }
                }
                case "minecraft:enchantments" -> {
                    for (Map.Entry<String, JsonElement> en : v.getAsJsonObject().entrySet()) {
                        Enchantment ench = Registry.ENCHANTMENT.get(NamespacedKey.fromString(en.getKey()));
                        if (ench != null) {
                            m.enchants.put(ench, en.getValue().getAsInt());
                        }
                    }
                }
                case "minecraft:stored_enchantments" -> {
                    Map<Object, Object> sm = new java.util.LinkedHashMap<>();
                    for (Map.Entry<String, JsonElement> en : v.getAsJsonObject().entrySet()) {
                        Enchantment ench = Registry.ENCHANTMENT.get(NamespacedKey.fromString(en.getKey()));
                        if (ench != null) {
                            sm.put(ench, en.getValue().getAsInt());
                        }
                    }
                    m.bag.put("storedenchant", sm);
                }
                case "minecraft:custom_model_data" -> {
                    if (!ItemComponents.decode(k, v, m)) {
                        m.raw.put(k, v.toString());
                    }
                }
                case "minecraft:unbreakable" -> m.unbreakable = true;
                case "minecraft:damage" -> m.damage = v.getAsInt();
                case "minecraft:max_damage" -> m.maxDamage = v.getAsInt();
                case "minecraft:repair_cost" -> m.repairCost = v.getAsInt();
                case "minecraft:enchantable" -> m.enchantable = v.getAsJsonObject().get("value").getAsInt();
                case "minecraft:max_stack_size" -> m.maxStack = v.getAsInt();
                case "minecraft:enchantment_glint_override" -> m.glint = v.getAsBoolean();
                case "minecraft:rarity" -> m.rarity = ItemRarity.valueOf(v.getAsString().toUpperCase(Locale.ROOT));
                case "minecraft:item_model" -> m.itemModel = NamespacedKey.fromString(v.getAsString());
                case "minecraft:tooltip_style" -> m.tooltipStyle = NamespacedKey.fromString(v.getAsString());
                case "minecraft:glider" -> m.glider = true;
                case "minecraft:tooltip_display" -> {
                    JsonObject t = v.getAsJsonObject();
                    m.hideTooltip = t.has("hide_tooltip") && t.get("hide_tooltip").getAsBoolean();
                    if (t.has("hidden_components")) {
                        for (JsonElement h : t.getAsJsonArray("hidden_components")) {
                            for (Map.Entry<ItemFlag, String> f : HIDDEN.entrySet()) {
                                if (f.getValue().equals(h.getAsString())) {
                                    m.flags.add(f.getKey());
                                }
                            }
                        }
                    }
                }
                case "minecraft:dyed_color" -> {
                    int rgb = v.isJsonObject() ? v.getAsJsonObject().get("rgb").getAsInt() : v.getAsInt();
                    m.bag.put("color", org.bukkit.Color.fromRGB(rgb & 0xFFFFFF));
                }
                case "minecraft:potion_contents" -> potionDecode(v, m);
                case "minecraft:custom_data" -> {
                    String snbt = v.isJsonPrimitive() ? v.getAsString() : "{}";
                    Map<String, Object> cd = Snbt.compound(snbt);
                    Object pbv = cd.remove("PublicBukkitValues");
                    if (pbv instanceof Map<?, ?>) {
                        @SuppressWarnings("unchecked")
                        Map<String, Object> pm = (Map<String, Object>) pbv;
                        m.pdc = new RzmcPdc(pm, null);
                    }
                    if (!cd.isEmpty()) {
                        m.raw.put(k, Snbt.write(cd));
                    }
                }
                default -> {
                    if (!ItemComponents.decode(k, v, m)) {
                        m.raw.put(k, v.toString());
                    }
                }
            }
        }
        return m;
    }

    public static String itemJson(ItemStack s) {
        JsonObject o = new JsonObject();
        o.addProperty("id", Materials.toKey(s.getType()));
        o.addProperty("count", s.getAmount());
        if (s.hasItemMeta() && s.getItemMeta() instanceof RzmcItemMeta m) {
            JsonObject c = components(m);
            if (!c.isEmpty()) {
                o.add("components", c);
            }
        }
        return o.toString();
    }

    private static boolean isPotionItem(Material t) {
        return t == Material.POTION || t == Material.SPLASH_POTION || t == Material.LINGERING_POTION || t == Material.TIPPED_ARROW;
    }

    @SuppressWarnings("deprecation")
    private static void potionEncode(RzmcItemMeta m, JsonObject out) {
        if (!isPotionItem(m.type)) {
            return;
        }
        JsonObject pc = new JsonObject();
        Object base = m.bag.get("basepotiontype");
        if (base instanceof org.bukkit.potion.PotionType t) {
            pc.addProperty("potion", t.getKey().toString());
        }
        if (m.bag.get("color") instanceof org.bukkit.Color c) {
            pc.addProperty("custom_color", c.asRGB());
        }
        if (m.bag.get("custompotionname") instanceof String n && !n.isEmpty()) {
            pc.addProperty("custom_name", n);
        }
        if (m.bag.get("customeffect") instanceof List<?> l && !l.isEmpty()) {
            JsonArray a = new JsonArray();
            for (Object x : l) {
                org.bukkit.potion.PotionEffect e = (org.bukkit.potion.PotionEffect) x;
                JsonObject eo = new JsonObject();
                eo.addProperty("id", e.getType().getKey().toString());
                eo.addProperty("amplifier", e.getAmplifier());
                eo.addProperty("duration", e.getDuration());
                eo.addProperty("ambient", e.isAmbient());
                eo.addProperty("show_particles", e.hasParticles());
                eo.addProperty("show_icon", e.hasIcon());
                a.add(eo);
            }
            pc.add("custom_effects", a);
        }
        if (!pc.isEmpty()) {
            out.add("minecraft:potion_contents", pc);
        }
    }

    @SuppressWarnings("deprecation")
    private static void potionDecode(JsonElement v, RzmcItemMeta m) {
        if (v.isJsonPrimitive()) {
            org.bukkit.potion.PotionType t = Registry.POTION.get(NamespacedKey.fromString(v.getAsString()));
            if (t != null) {
                m.bag.put("basepotiontype", t);
            }
            return;
        }
        JsonObject pc = v.getAsJsonObject();
        if (pc.has("potion")) {
            org.bukkit.potion.PotionType t = Registry.POTION.get(NamespacedKey.fromString(pc.get("potion").getAsString()));
            if (t != null) {
                m.bag.put("basepotiontype", t);
            }
        }
        if (pc.has("custom_color")) {
            m.bag.put("color", org.bukkit.Color.fromRGB(pc.get("custom_color").getAsInt() & 0xFFFFFF));
        }
        if (pc.has("custom_name")) {
            m.bag.put("custompotionname", pc.get("custom_name").getAsString());
        }
        if (pc.has("custom_effects")) {
            List<Object> l = new ArrayList<>();
            for (JsonElement x : pc.getAsJsonArray("custom_effects")) {
                JsonObject eo = x.getAsJsonObject();
                org.bukkit.potion.PotionEffectType t = Registry.EFFECT.get(NamespacedKey.fromString(eo.get("id").getAsString()));
                if (t == null) {
                    continue;
                }
                boolean particles = !eo.has("show_particles") || eo.get("show_particles").getAsBoolean();
                boolean icon = eo.has("show_icon") ? eo.get("show_icon").getAsBoolean() : particles;
                l.add(new org.bukkit.potion.PotionEffect(t, eo.has("duration") ? eo.get("duration").getAsInt() : 600, eo.has("amplifier") ? eo.get("amplifier").getAsInt() : 0, eo.has("ambient") && eo.get("ambient").getAsBoolean(), particles, icon));
            }
            m.bag.put("customeffect", l);
        }
    }

    public static ItemStack fromJson(String json) {
        if (json == null || json.isEmpty()) {
            return null;
        }
        JsonObject o = JsonParser.parseString(json).getAsJsonObject();
        String id = o.get("id").getAsString();
        if (id.equals("minecraft:air")) {
            return new ItemStack(Material.AIR);
        }
        Material mat = Materials.fromKey(id);
        int count = o.has("count") ? o.get("count").getAsInt() : 1;
        RzmcItemStack s = new RzmcItemStack(mat, count);
        if (o.has("components")) {
            RzmcItemMeta m = metaFrom(mat, o.getAsJsonObject("components"));
            if (!m.isEmptyMeta()) {
                s.setMetaDirect(m);
            }
        }
        return s;
    }

    public static List<ItemStack> listFromJson(String json) {
        List<ItemStack> out = new ArrayList<>();
        if (json == null || json.isEmpty()) {
            return out;
        }
        for (JsonElement e : JsonParser.parseString(json).getAsJsonArray()) {
            out.add(e.isJsonNull() ? null : fromJson(e.toString()));
        }
        return out;
    }

    public static String listJson(ItemStack[] items) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < items.length; i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(items[i] == null || items[i].getType().isAir() ? "null" : itemJson(items[i]));
        }
        return sb.append(']').toString();
    }


}
