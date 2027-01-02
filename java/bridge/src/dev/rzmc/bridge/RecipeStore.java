package dev.rzmc.bridge;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Keyed;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.inventory.BlastingRecipe;
import org.bukkit.inventory.CampfireRecipe;
import org.bukkit.inventory.CookingRecipe;
import org.bukkit.inventory.FurnaceRecipe;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.Recipe;
import org.bukkit.inventory.RecipeChoice;
import org.bukkit.inventory.ShapedRecipe;
import org.bukkit.inventory.ShapelessRecipe;
import org.bukkit.inventory.SmithingTransformRecipe;
import org.bukkit.inventory.SmithingTrimRecipe;
import org.bukkit.inventory.SmokingRecipe;
import org.bukkit.inventory.StonecuttingRecipe;

public final class RecipeStore {
    private static final Map<NamespacedKey, Recipe> RECIPES = new ConcurrentHashMap<>();

    private RecipeStore() {
    }

    static JsonObject ingredient(RecipeChoice c) {
        JsonObject o = new JsonObject();
        if (c instanceof RecipeChoice.MaterialChoice mc) {
            JsonArray a = new JsonArray();
            for (Material m : mc.getChoices()) {
                a.add(Materials.toKey(m));
            }
            o.add("items", a);
        } else if (c instanceof RecipeChoice.ExactChoice ec) {
            JsonArray a = new JsonArray();
            for (ItemStack s : ec.getChoices()) {
                a.add(com.google.gson.JsonParser.parseString(ItemCodec.itemJson(s)));
            }
            o.add("exact", a);
        }
        return o;
    }

    static JsonObject result(ItemStack s) {
        return com.google.gson.JsonParser.parseString(ItemCodec.itemJson(s)).getAsJsonObject();
    }

    public static String toJson(Recipe r) {
        JsonObject o = new JsonObject();
        if (r instanceof ShapedRecipe s) {
            o.addProperty("type", "minecraft:crafting_shaped");
            o.addProperty("group", s.getGroup());
            o.addProperty("category", s.getCategory().name().toLowerCase());
            JsonArray p = new JsonArray();
            for (String row : s.getShape()) {
                p.add(row);
            }
            o.add("pattern", p);
            JsonObject k = new JsonObject();
            for (Map.Entry<Character, RecipeChoice> e : s.getChoiceMap().entrySet()) {
                if (e.getValue() != null) {
                    k.add(String.valueOf(e.getKey()), ingredient(e.getValue()));
                }
            }
            o.add("key", k);
            o.add("result", result(s.getResult()));
        } else if (r instanceof ShapelessRecipe s) {
            o.addProperty("type", "minecraft:crafting_shapeless");
            o.addProperty("group", s.getGroup());
            o.addProperty("category", s.getCategory().name().toLowerCase());
            JsonArray a = new JsonArray();
            for (RecipeChoice c : s.getChoiceList()) {
                a.add(ingredient(c));
            }
            o.add("ingredients", a);
            o.add("result", result(s.getResult()));
        } else if (r instanceof CookingRecipe<?> c) {
            String type = r instanceof BlastingRecipe ? "minecraft:blasting" : r instanceof SmokingRecipe ? "minecraft:smoking" : r instanceof CampfireRecipe ? "minecraft:campfire_cooking" : "minecraft:smelting";
            o.addProperty("type", type);
            o.addProperty("group", c.getGroup());
            o.addProperty("category", c.getCategory().name().toLowerCase());
            o.add("ingredient", ingredient(c.getInputChoice()));
            o.add("result", result(c.getResult()));
            o.addProperty("experience", c.getExperience());
            o.addProperty("cookingtime", c.getCookingTime());
        } else if (r instanceof StonecuttingRecipe s) {
            o.addProperty("type", "minecraft:stonecutting");
            o.addProperty("group", s.getGroup());
            o.add("ingredient", ingredient(s.getInputChoice()));
            o.add("result", result(s.getResult()));
        } else if (r instanceof SmithingTransformRecipe s) {
            o.addProperty("type", "minecraft:smithing_transform");
            o.add("template", ingredient(s.getTemplate()));
            o.add("base", ingredient(s.getBase()));
            o.add("addition", ingredient(s.getAddition()));
            o.add("result", result(s.getResult()));
        } else if (r instanceof SmithingTrimRecipe s) {
            o.addProperty("type", "minecraft:smithing_trim");
            o.add("template", ingredient(s.getTemplate()));
            o.add("base", ingredient(s.getBase()));
            o.add("addition", ingredient(s.getAddition()));
        } else {
            o.addProperty("type", "rzmc:unsupported");
        }
        return o.toString();
    }

    public static boolean add(Recipe r) {
        if (!(r instanceof Keyed k)) {
            return false;
        }
        if (RECIPES.containsKey(k.getKey())) {
            return false;
        }
        RECIPES.put(k.getKey(), r);
        Ops.call("recipe.add", k.getKey().toString(), toJson(r));
        return true;
    }

    public static Recipe get(NamespacedKey key) {
        return RECIPES.get(key);
    }

    public static boolean has(NamespacedKey key) {
        return RECIPES.containsKey(key) || Ops.flag("recipe.has", key.toString());
    }

    public static boolean remove(NamespacedKey key) {
        boolean had = RECIPES.remove(key) != null;
        String r = Ops.call("recipe.remove", key.toString());
        return had || "true".equals(r);
    }

    public static void clear() {
        RECIPES.clear();
        Ops.call("recipe.clear");
    }

    public static void reset() {
        RECIPES.clear();
        Ops.call("recipe.reset");
    }

    public static List<Recipe> forResult(ItemStack result) {
        List<Recipe> out = new ArrayList<>();
        for (Recipe r : RECIPES.values()) {
            if (r.getResult().isSimilar(result)) {
                out.add(r);
            }
        }
        return out;
    }

    public static Iterator<Recipe> iterator() {
        return new ArrayList<>(RECIPES.values()).iterator();
    }

    public static Map<NamespacedKey, Recipe> all() {
        return new LinkedHashMap<>(RECIPES);
    }

}
