package dev.rzmc.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Tag;
import org.bukkit.entity.EntityType;
import org.bukkit.inventory.EquipmentSlot;
import org.bukkit.inventory.meta.components.CustomModelDataComponent;
import org.bukkit.inventory.meta.components.EquippableComponent;
import org.bukkit.inventory.meta.components.FoodComponent;
import org.bukkit.inventory.meta.components.JukeboxPlayableComponent;
import org.bukkit.inventory.meta.components.ToolComponent;
import org.bukkit.inventory.meta.components.UseCooldownComponent;

final class ItemComponents {
    private ItemComponents() {
    }

    static String slotName(EquipmentSlot s) {
        return switch (s) {
            case HAND -> "mainhand";
            case OFF_HAND -> "offhand";
            case FEET -> "feet";
            case LEGS -> "legs";
            case CHEST -> "chest";
            case HEAD -> "head";
            case BODY -> "body";
            case SADDLE -> "saddle";
        };
    }

    static EquipmentSlot slotFrom(String s) {
        return switch (s) {
            case "mainhand" -> EquipmentSlot.HAND;
            case "offhand" -> EquipmentSlot.OFF_HAND;
            case "feet" -> EquipmentSlot.FEET;
            case "legs" -> EquipmentSlot.LEGS;
            case "chest" -> EquipmentSlot.CHEST;
            case "head" -> EquipmentSlot.HEAD;
            case "body" -> EquipmentSlot.BODY;
            case "saddle" -> EquipmentSlot.SADDLE;
            default -> EquipmentSlot.HAND;
        };
    }

    private static String keyOf(Object o) {
        if (o instanceof NamespacedKey k) {
            return k.toString();
        }
        if (o instanceof net.kyori.adventure.key.Keyed k) {
            return k.key().asString();
        }
        if (o instanceof org.bukkit.Keyed k) {
            return k.getKey().toString();
        }
        return String.valueOf(o);
    }

    private static JsonElement blocks(Object o) {
        if (o instanceof Material m) {
            return new com.google.gson.JsonPrimitive(Materials.toKey(m));
        }
        if (o instanceof Tag<?> t) {
            return new com.google.gson.JsonPrimitive("#" + t.getKey());
        }
        JsonArray a = new JsonArray();
        if (o instanceof Collection<?> c) {
            for (Object x : c) {
                if (x instanceof Material m) {
                    a.add(Materials.toKey(m));
                }
            }
        }
        return a;
    }

    static void encode(Map<String, Object> bag, JsonObject out) {
        Object food = bag.get("comp:food");
        if (food instanceof FoodComponent f) {
            JsonObject o = new JsonObject();
            o.addProperty("nutrition", f.getNutrition());
            o.addProperty("saturation", f.getSaturation());
            o.addProperty("can_always_eat", f.canAlwaysEat());
            out.add("minecraft:food", o);
        }
        Object tool = bag.get("comp:tool");
        if (tool instanceof ToolComponent t) {
            JsonObject o = new JsonObject();
            o.addProperty("default_mining_speed", t.getDefaultMiningSpeed());
            o.addProperty("damage_per_block", t.getDamagePerBlock());
            JsonArray rules = new JsonArray();
            for (ToolComponent.ToolRule tr : t.getRules()) {
                JsonObject ro = new JsonObject();
                ro.add("blocks", blocks(tr.getBlocks()));
                if (tr.getSpeed() != null) {
                    ro.addProperty("speed", tr.getSpeed());
                }
                if (tr.isCorrectForDrops() != null) {
                    ro.addProperty("correct_for_drops", tr.isCorrectForDrops());
                }
                rules.add(ro);
            }
            o.add("rules", rules);
            out.add("minecraft:tool", o);
        }
        Object eq = bag.get("comp:equippable");
        if (eq instanceof EquippableComponent e) {
            JsonObject o = new JsonObject();
            EquipmentSlot slot = e.getSlot();
            o.addProperty("slot", slot == null ? "head" : slotName(slot));
            if (e.getEquipSound() != null) {
                o.addProperty("equip_sound", keyOf(e.getEquipSound()));
            }
            if (e.getModel() != null) {
                o.addProperty("asset_id", e.getModel().toString());
            }
            if (e.getCameraOverlay() != null) {
                o.addProperty("camera_overlay", e.getCameraOverlay().toString());
            }
            Collection<EntityType> allowed = e.getAllowedEntities();
            if (allowed != null && !allowed.isEmpty()) {
                JsonArray a = new JsonArray();
                for (EntityType t : allowed) {
                    a.add(t.getKey().toString());
                }
                o.add("allowed_entities", a);
            }
            o.addProperty("dispensable", e.isDispensable());
            o.addProperty("swappable", e.isSwappable());
            o.addProperty("damage_on_hurt", e.isDamageOnHurt());
            o.addProperty("equip_on_interact", e.isEquipOnInteract());
            o.addProperty("can_be_sheared", e.canBeSheared());
            if (e.getShearingSound() != null) {
                o.addProperty("shearing_sound", keyOf(e.getShearingSound()));
            }
            out.add("minecraft:equippable", o);
        }
        Object uc = bag.get("comp:usecooldown");
        if (uc instanceof UseCooldownComponent c) {
            JsonObject o = new JsonObject();
            o.addProperty("seconds", c.getCooldownSeconds());
            if (c.getCooldownGroup() != null) {
                o.addProperty("cooldown_group", c.getCooldownGroup().toString());
            }
            out.add("minecraft:use_cooldown", o);
        }
        Object jb = bag.get("comp:jukebox");
        if (jb instanceof JukeboxPlayableComponent c && c.getSongKey() != null) {
            JsonObject o = new JsonObject();
            o.addProperty("song", c.getSongKey().toString());
            out.add("minecraft:jukebox_playable", o);
        }
        Object cmd = bag.get("comp:cmd");
        if (cmd instanceof CustomModelDataComponent c) {
            JsonObject o = new JsonObject();
            JsonArray f = new JsonArray();
            for (Float x : c.getFloats()) {
                f.add(x);
            }
            o.add("floats", f);
            JsonArray fl = new JsonArray();
            for (Boolean x : c.getFlags()) {
                fl.add(x);
            }
            o.add("flags", fl);
            JsonArray st = new JsonArray();
            for (String x : c.getStrings()) {
                st.add(x);
            }
            o.add("strings", st);
            JsonArray co = new JsonArray();
            for (org.bukkit.Color x : c.getColors()) {
                co.add(x.asRGB());
            }
            o.add("colors", co);
            out.add("minecraft:custom_model_data", o);
        }
        Object ur = bag.get("comp:useremainder");
        if (ur instanceof org.bukkit.inventory.ItemStack s && !s.getType().isAir()) {
            out.add("minecraft:use_remainder", com.google.gson.JsonParser.parseString(ItemCodec.itemJson(s)));
        }
    }

    private static NamespacedKey nk(JsonElement e) {
        return NamespacedKey.fromString(e.getAsString());
    }

    @SuppressWarnings("deprecation")
    static boolean decode(String k, JsonElement v, RzmcItemMeta m) {
        switch (k) {
            case "minecraft:food": {
                JsonObject o = v.getAsJsonObject();
                FoodComponent f = Components.make(FoodComponent.class);
                f.setNutrition(o.has("nutrition") ? o.get("nutrition").getAsInt() : 0);
                f.setSaturation(o.has("saturation") ? o.get("saturation").getAsFloat() : 0f);
                f.setCanAlwaysEat(o.has("can_always_eat") && o.get("can_always_eat").getAsBoolean());
                m.bag.put("comp:food", f);
                return true;
            }
            case "minecraft:tool": {
                JsonObject o = v.getAsJsonObject();
                ToolComponent t = Components.make(ToolComponent.class);
                t.setDefaultMiningSpeed(o.has("default_mining_speed") ? o.get("default_mining_speed").getAsFloat() : 1f);
                t.setDamagePerBlock(o.has("damage_per_block") ? o.get("damage_per_block").getAsInt() : 1);
                if (o.has("rules")) {
                    for (JsonElement r : o.getAsJsonArray("rules")) {
                        JsonObject ro = r.getAsJsonObject();
                        Float speed = ro.has("speed") ? ro.get("speed").getAsFloat() : null;
                        Boolean correct = ro.has("correct_for_drops") ? ro.get("correct_for_drops").getAsBoolean() : null;
                        JsonElement b = ro.get("blocks");
                        if (b.isJsonPrimitive() && b.getAsString().startsWith("#")) {
                            Tag<Material> tag = org.bukkit.Bukkit.getTag("blocks", NamespacedKey.fromString(b.getAsString().substring(1)), Material.class);
                            if (tag != null) {
                                t.addRule(tag, speed, correct);
                            }
                        } else {
                            List<Material> mats = new ArrayList<>();
                            if (b.isJsonArray()) {
                                for (JsonElement x : b.getAsJsonArray()) {
                                    mats.add(Materials.fromKey(x.getAsString()));
                                }
                            } else {
                                mats.add(Materials.fromKey(b.getAsString()));
                            }
                            t.addRule(mats, speed, correct);
                        }
                    }
                }
                m.bag.put("comp:tool", t);
                return true;
            }
            case "minecraft:equippable": {
                JsonObject o = v.getAsJsonObject();
                EquippableComponent e = Components.make(EquippableComponent.class);
                e.setSlot(slotFrom(o.has("slot") ? o.get("slot").getAsString() : "head"));
                if (o.has("asset_id")) {
                    e.setModel(nk(o.get("asset_id")));
                }
                if (o.has("camera_overlay")) {
                    e.setCameraOverlay(nk(o.get("camera_overlay")));
                }
                e.setDispensable(!o.has("dispensable") || o.get("dispensable").getAsBoolean());
                e.setSwappable(!o.has("swappable") || o.get("swappable").getAsBoolean());
                e.setDamageOnHurt(!o.has("damage_on_hurt") || o.get("damage_on_hurt").getAsBoolean());
                e.setEquipOnInteract(o.has("equip_on_interact") && o.get("equip_on_interact").getAsBoolean());
                e.setCanBeSheared(o.has("can_be_sheared") && o.get("can_be_sheared").getAsBoolean());
                m.bag.put("comp:equippable", e);
                return true;
            }
            case "minecraft:use_cooldown": {
                JsonObject o = v.getAsJsonObject();
                UseCooldownComponent c = Components.make(UseCooldownComponent.class);
                c.setCooldownSeconds(o.has("seconds") ? o.get("seconds").getAsFloat() : 0f);
                if (o.has("cooldown_group")) {
                    c.setCooldownGroup(nk(o.get("cooldown_group")));
                }
                m.bag.put("comp:usecooldown", c);
                return true;
            }
            case "minecraft:jukebox_playable": {
                JukeboxPlayableComponent c = Components.make(JukeboxPlayableComponent.class);
                JsonElement s = v.isJsonObject() ? v.getAsJsonObject().get("song") : v;
                if (s != null && s.isJsonPrimitive()) {
                    c.setSongKey(nk(s));
                }
                m.bag.put("comp:jukebox", c);
                return true;
            }
            case "minecraft:custom_model_data": {
                JsonObject o = v.getAsJsonObject();
                CustomModelDataComponent c = Components.make(CustomModelDataComponent.class);
                List<Float> floats = new ArrayList<>();
                if (o.has("floats")) {
                    for (JsonElement x : o.getAsJsonArray("floats")) {
                        floats.add(x.getAsFloat());
                    }
                }
                c.setFloats(floats);
                List<Boolean> flags = new ArrayList<>();
                if (o.has("flags")) {
                    for (JsonElement x : o.getAsJsonArray("flags")) {
                        flags.add(x.getAsBoolean());
                    }
                }
                c.setFlags(flags);
                List<String> strings = new ArrayList<>();
                if (o.has("strings")) {
                    for (JsonElement x : o.getAsJsonArray("strings")) {
                        strings.add(x.getAsString());
                    }
                }
                c.setStrings(strings);
                List<org.bukkit.Color> colors = new ArrayList<>();
                if (o.has("colors")) {
                    for (JsonElement x : o.getAsJsonArray("colors")) {
                        colors.add(org.bukkit.Color.fromRGB(x.getAsInt() & 0xFFFFFF));
                    }
                }
                c.setColors(colors);
                m.bag.put("comp:cmd", c);
                if (!floats.isEmpty()) {
                    m.customModelData = (int) floats.get(0).floatValue();
                }
                return true;
            }
            case "minecraft:use_remainder": {
                org.bukkit.inventory.ItemStack s = ItemCodec.fromJson(v.toString());
                if (s != null) {
                    m.bag.put("comp:useremainder", s);
                }
                return true;
            }
            default:
                return false;
        }
    }
}
