use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

use pumpkin_data::recipes::RecipeCategoryTypes;
use pumpkin_protocol::codec::recipe::{
    DynamicRecipe, OwnedCookingRecipe, OwnedCookingRecipeType, OwnedCraftingRecipe, OwnedRecipeIngredient, OwnedRecipeResult, OwnedSmithingTransformRecipe, OwnedStonecutterRecipe,
};
use serde_json::Value;

use super::Table;
use crate::codec::*;

static ADDED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

fn ingredient(v: &Value) -> Option<OwnedRecipeIngredient> {
    let ids: Vec<String> = if let Some(a) = v.get("items").and_then(Value::as_array) {
        a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
    } else if let Some(a) = v.get("exact").and_then(Value::as_array) {
        a.iter().filter_map(|x| x.get("id").and_then(Value::as_str).map(str::to_string)).collect()
    } else {
        return None;
    };
    match ids.len() {
        0 => None,
        1 => Some(OwnedRecipeIngredient::Simple(ids[0].clone())),
        _ => Some(OwnedRecipeIngredient::OneOf(ids)),
    }
}

fn result(v: &Value) -> Option<OwnedRecipeResult> {
    Some(OwnedRecipeResult { item_id: v.get("id")?.as_str()?.to_string(), count: v.get("count").and_then(Value::as_u64).unwrap_or(1).clamp(1, 99) as u8 })
}

fn category(v: &Value) -> RecipeCategoryTypes {
    match v.get("category").and_then(Value::as_str).unwrap_or("misc") {
        "equipment" => RecipeCategoryTypes::Equipment,
        "building" => RecipeCategoryTypes::Building,
        "redstone" => RecipeCategoryTypes::Restone,
        "food" => RecipeCategoryTypes::Food,
        "blocks" => RecipeCategoryTypes::Blocks,
        _ => RecipeCategoryTypes::Misc,
    }
}

fn group(v: &Value) -> Option<String> {
    v.get("group").and_then(Value::as_str).filter(|g| !g.is_empty()).map(str::to_string)
}

fn build(id: &str, v: &Value) -> Option<DynamicRecipe> {
    let kind = v.get("type")?.as_str()?;
    let cooking = |make: fn(OwnedCookingRecipe) -> OwnedCookingRecipeType| {
        Some(DynamicRecipe::Cooking(make(OwnedCookingRecipe {
            recipe_id: id.to_string(),
            category: category(v),
            group: group(v),
            ingredient: ingredient(v.get("ingredient")?)?,
            cooking_time: v.get("cookingtime").and_then(Value::as_i64).unwrap_or(200) as i32,
            experience: v.get("experience").and_then(Value::as_f64).unwrap_or(0.0) as f32,
            result: result(v.get("result")?)?,
        })))
    };
    match kind {
        "minecraft:crafting_shaped" => {
            let pattern: Vec<String> = v.get("pattern")?.as_array()?.iter().filter_map(|r| r.as_str().map(str::to_string)).collect();
            let mut key = Vec::new();
            for (k, ing) in v.get("key")?.as_object()? {
                key.push((k.chars().next()?, ingredient(ing)?));
            }
            Some(DynamicRecipe::Crafting(OwnedCraftingRecipe::Shaped { recipe_id: Some(id.to_string()), category: category(v), group: group(v), show_notification: true, key, pattern, result: result(v.get("result")?)? }))
        }
        "minecraft:crafting_shapeless" => {
            let ingredients: Option<Vec<OwnedRecipeIngredient>> = v.get("ingredients")?.as_array()?.iter().map(ingredient).collect();
            Some(DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless { recipe_id: Some(id.to_string()), category: category(v), group: group(v), ingredients: ingredients?, result: result(v.get("result")?)? }))
        }
        "minecraft:smelting" => cooking(OwnedCookingRecipeType::Smelting),
        "minecraft:blasting" => cooking(OwnedCookingRecipeType::Blasting),
        "minecraft:smoking" => cooking(OwnedCookingRecipeType::Smoking),
        "minecraft:campfire_cooking" => cooking(OwnedCookingRecipeType::CampfireCooking),
        "minecraft:stonecutting" => Some(DynamicRecipe::Stonecutting(OwnedStonecutterRecipe { recipe_id: id.to_string(), group: group(v), ingredient: ingredient(v.get("ingredient")?)?, result: result(v.get("result")?)? })),
        "minecraft:smithing_transform" => Some(DynamicRecipe::SmithingTransform(OwnedSmithingTransformRecipe {
            recipe_id: id.to_string(),
            template: ingredient(v.get("template")?)?,
            base: ingredient(v.get("base")?)?,
            addition: ingredient(v.get("addition")?)?,
            result: result(v.get("result")?)?,
        })),
        _ => None,
    }
}

fn without(f: &crate::facade::PumpkinFacade, drop: impl Fn(&str) -> bool) -> bool {
    let all = f.server.recipe_manager.get_dynamic_recipes_internal();
    let before = all.len();
    let kept: Vec<DynamicRecipe> = all.into_iter().filter(|r| !r.recipe_id().is_some_and(&drop)).collect();
    let removed = kept.len() != before;
    f.server.recipe_manager.set_recipes(kept);
    removed
}

pub fn register(t: &mut Table) {
    t.named("recipe.add", |f, a| {
        let id = a.first()?.clone();
        let v: Value = serde_json::from_str(a.get(1)?).ok()?;
        let Some(recipe) = build(&id, &v) else { return Some("false".to_string()) };
        f.server.recipe_manager.add_recipe(recipe);
        ADDED.lock().ok()?.insert(id);
        Some("true".to_string())
    });
    t.named("recipe.remove", |f, a| {
        let id = a.first()?.clone();
        ADDED.lock().ok()?.remove(&id);
        Some(without(f, |r| r == id).to_string())
    });
    t.named("recipe.has", |f, a| {
        let id = a.first()?;
        Some(f.server.recipe_manager.get_dynamic_recipes_internal().iter().any(|r| r.recipe_id() == Some(id.as_str())).to_string())
    });
    t.named("recipe.clear", |f, _| {
        f.server.recipe_manager.clear();
        ADDED.lock().ok()?.clear();
        ret_unit()
    });
    t.named("recipe.reset", |f, _| {
        let added = std::mem::take(&mut *ADDED.lock().ok()?);
        without(f, |r| added.contains(r));
        ret_unit()
    });
    t.named("recipe.update", |_, _| ret_unit());
}
