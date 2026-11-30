use std::cell::RefCell;
use std::collections::HashSet;

use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::random::{RandomImpl, xoroshiro128::Xoroshiro};
use serde_json::Value;

use super::{
    EntityBase, LootContextParameters, attacker_enchantment_level, predicates,
    tool_enchantment_level,
};

const MAX_DEPTH: usize = 64;

thread_local! {
    static ACTIVE_REFERENCES: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

struct ReferenceGuard(String);

impl Drop for ReferenceGuard {
    fn drop(&mut self) {
        ACTIVE_REFERENCES.with(|set| {
            set.borrow_mut().remove(&self.0);
        });
    }
}

pub(super) fn strip_namespace(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

pub(super) fn full_id(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

pub(super) fn kind_of(value: &Value) -> &str {
    value
        .get("type")
        .or_else(|| value.get("condition"))
        .or_else(|| value.get("function"))
        .and_then(Value::as_str)
        .map_or("", strip_namespace)
}

pub(super) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        _ => None,
    }
}

pub(super) fn boolean(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => number.as_f64().map(|value| value != 0.0),
        _ => None,
    }
}

pub(super) fn target_entity<'a>(
    name: &str,
    ctx: &LootContextParameters<'a>,
) -> Option<&'a dyn EntityBase> {
    match strip_namespace(name) {
        "this" => ctx.this_entity,
        "attacker" | "attacking_entity" | "killer" => ctx.killer_entity,
        "direct_attacker" | "direct_attacking_entity" | "direct_killer" => {
            ctx.direct_killer_entity
        }
        "attacking_player" | "killer_player" => ctx
            .attacking_player
            .or_else(|| ctx.killer_entity.filter(|entity| entity.get_player().is_some())),
        "target_entity" => ctx.target_entity,
        "interacting_entity" => ctx.interacting_entity,
        _ => None,
    }
}

pub fn level_based_value(value: &Value, level: i32) -> Option<f32> {
    if let Some(constant) = number(value) {
        return Some(constant as f32);
    }
    let object = value.as_object()?;
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .map_or("", strip_namespace);
    let float = |key: &str| object.get(key).and_then(number).map(|value| value as f32);
    match kind {
        "linear" => {
            Some(float("base")? + float("per_level_above_first")? * (level - 1) as f32)
        }
        "constant" => float("value"),
        "levels_squared" => Some(float("added")? + (level * level) as f32),
        "fraction" => {
            let numerator = level_based_value(object.get("numerator")?, level)?;
            let denominator = level_based_value(object.get("denominator")?, level)?;
            if denominator == 0.0 {
                Some(0.0)
            } else {
                Some(numerator / denominator)
            }
        }
        "exponent" => {
            let base = level_based_value(object.get("base")?, level)?;
            let power = level_based_value(object.get("power")?, level)?;
            Some(base.powf(power))
        }
        "clamped" => {
            let inner = level_based_value(object.get("value")?, level)?;
            let min = float("min")?;
            let max = float("max")?;
            Some(inner.clamp(min, max))
        }
        "lookup" => {
            let values = object.get("values")?.as_array()?;
            let index = usize::try_from(level - 1).ok();
            index
                .and_then(|index| values.get(index))
                .and_then(|entry| level_based_value(entry, level))
                .or_else(|| {
                    object
                        .get("fallback")
                        .and_then(|fallback| level_based_value(fallback, level))
                })
        }
        _ => None,
    }
}

fn scoreboard_name(
    provider: &Value,
    ctx: &LootContextParameters<'_>,
) -> Option<String> {
    if let Some(name) = provider.as_str() {
        return target_entity(name, ctx)
            .map(EntityBase::get_scoreboard_name)
            .or_else(|| Some(name.to_owned()));
    }
    let object = provider.as_object()?;
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .map_or("", strip_namespace);
    match kind {
        "fixed" => object.get("name").and_then(Value::as_str).map(str::to_owned),
        "context" | "" => {
            let target = object.get("target").and_then(Value::as_str)?;
            target_entity(target, ctx).map(EntityBase::get_scoreboard_name)
        }
        _ => None,
    }
}

fn world_of<'c>(
    ctx: &'c LootContextParameters<'_>,
) -> Option<&'c crate::world::World> {
    ctx.world
}

fn read_score(
    holder: &str,
    objective: &str,
    ctx: &LootContextParameters<'_>,
) -> Option<i32> {
    let world = world_of(ctx)?;
    let scoreboard = world
        .scoreboard
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    scoreboard.get_score_value(holder, objective)
}

fn nbt_number(tag: &NbtTag) -> Option<f64> {
    match tag {
        NbtTag::Byte(value) => Some(f64::from(*value)),
        NbtTag::Short(value) => Some(f64::from(*value)),
        NbtTag::Int(value) => Some(f64::from(*value)),
        NbtTag::Long(value) => Some(*value as f64),
        NbtTag::Float(value) => Some(f64::from(*value)),
        NbtTag::Double(value) => Some(*value),
        _ => None,
    }
}

fn read_storage_number(
    storage: &str,
    path: &str,
    ctx: &LootContextParameters<'_>,
) -> Option<f64> {
    let world = world_of(ctx)?;
    let server = world.server.upgrade()?;
    let data = server
        .command_storage
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&full_id(storage))
        .cloned()?;
    let mut reader = crate::command::string_reader::StringReader::new(path);
    let parsed = <crate::command::argument_types::nbt_path::NbtPathArgumentType as crate::command::argument_types::argument_type::ArgumentType<crate::command::CommandSource>>::parse(
        &crate::command::argument_types::nbt_path::NbtPathArgumentType,
        &mut reader,
    )
    .ok()?;
    let found = parsed.get(&NbtTag::Compound(data)).ok()?;
    found.first().and_then(nbt_number)
}

pub fn eval_float(
    value: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> Option<f64> {
    if let Some(constant) = number(value) {
        return Some(constant);
    }
    let object = value.as_object()?;
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .map_or("uniform", strip_namespace);
    match kind {
        "constant" => object.get("value").and_then(number),
        "uniform" => {
            let min = eval_float(object.get("min")?, ctx, rng)? as f32;
            let max = eval_float(object.get("max")?, ctx, rng)? as f32;
            if min >= max {
                Some(f64::from(min))
            } else {
                Some(f64::from(min + rng.next_f32() * (max - min)))
            }
        }
        "binomial" => eval_int(value, ctx, rng).map(f64::from),
        "score" => {
            let holder = scoreboard_name(object.get("target")?, ctx)?;
            let objective = object.get("score").and_then(Value::as_str)?;
            let scale = object.get("scale").and_then(number).unwrap_or(1.0);
            Some(f64::from(read_score(&holder, objective, ctx)?) * scale)
        }
        "storage" => {
            let storage = object.get("storage").and_then(Value::as_str)?;
            let path = object.get("path").and_then(Value::as_str)?;
            read_storage_number(storage, path, ctx)
        }
        "enchantment_level" => {
            let level = ctx.enchantment_level.unwrap_or(0);
            level_based_value(object.get("amount")?, level).map(f64::from)
        }
        "sum" => {
            let mut total = 0.0;
            for summand in object.get("summands")?.as_array()? {
                total += eval_float(summand, ctx, rng)?;
            }
            Some(total)
        }
        _ => None,
    }
}

pub fn eval_int(
    value: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> Option<i32> {
    if let Some(constant) = number(value) {
        return Some(constant.round() as i32);
    }
    let object = value.as_object()?;
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .map_or("uniform", strip_namespace);
    match kind {
        "constant" => object
            .get("value")
            .and_then(number)
            .map(|value| value.round() as i32),
        "uniform" => {
            let min = eval_int(object.get("min")?, ctx, rng)?;
            let max = eval_int(object.get("max")?, ctx, rng)?;
            if min >= max {
                Some(min)
            } else {
                Some(min + rng.next_bounded_i32(max - min + 1))
            }
        }
        "binomial" => {
            let trials = eval_int(object.get("n")?, ctx, rng)?;
            let probability = eval_float(object.get("p")?, ctx, rng)? as f32;
            let mut successes = 0;
            for _ in 0..trials.max(0) {
                if rng.next_f32() < probability {
                    successes += 1;
                }
            }
            Some(successes)
        }
        "enchantment_level" => {
            let level = ctx.enchantment_level.unwrap_or(0);
            level_based_value(object.get("amount")?, level).map(|value| value as i32)
        }
        _ => eval_float(value, ctx, rng).map(|value| value as i32),
    }
}

pub fn int_range_test(
    range: &Value,
    value: i64,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> bool {
    if let Some(exact) = number(range) {
        return value == exact.round() as i64;
    }
    let Some(object) = range.as_object() else {
        return false;
    };
    if let Some(exact) = object.get("exact").and_then(number) {
        return value == exact.round() as i64;
    }
    if object.get("type").is_some() && object.get("min").is_none() && object.get("max").is_none()
    {
        return eval_int(range, ctx, rng).is_some_and(|exact| i64::from(exact) == value);
    }
    let min_ok = object.get("min").is_none_or(|bound| {
        eval_int(bound, ctx, rng).is_some_and(|bound| value >= i64::from(bound))
    });
    let max_ok = object.get("max").is_none_or(|bound| {
        eval_int(bound, ctx, rng).is_some_and(|bound| value <= i64::from(bound))
    });
    min_ok && max_ok
}

pub(super) fn lookup_predicate(name: &str, ctx: &LootContextParameters<'_>) -> Option<Value> {
    let full = full_id(name);
    if let Some(lookup) = ctx.predicate_lookup
        && let Some(found) = lookup(&full).or_else(|| lookup(name))
    {
        return Some(found);
    }
    if let Some(world) = ctx.world
        && let Some(server) = world.server.upgrade()
        && let Some(found) = server
            .datapack_manager
            .get_predicate(&full)
            .or_else(|| server.datapack_manager.get_predicate(name))
    {
        return Some(found);
    }
    pumpkin_data::loot_table::get_loot_predicate(&full)
        .or_else(|| pumpkin_data::loot_table::get_loot_predicate(name))
        .cloned()
}

pub fn evaluate_reference(
    name: &str,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> bool {
    let key = full_id(name);
    let inserted = ACTIVE_REFERENCES.with(|set| set.borrow_mut().insert(key.clone()));
    if !inserted {
        tracing::warn!("Recursive predicate reference detected for '{key}'");
        return false;
    }
    let _guard = ReferenceGuard(key);
    lookup_predicate(name, ctx).is_some_and(|value| test_predicate(&value, ctx, rng))
}

pub fn test_predicate(
    value: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> bool {
    test_at_depth(value, ctx, rng, 0)
}

fn test_all(
    terms: &[Value],
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> bool {
    terms.iter().all(|term| test_at_depth(term, ctx, rng, depth))
}

fn test_at_depth(
    value: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    let depth = depth + 1;
    if let Some(terms) = value.as_array() {
        return test_all(terms, ctx, rng, depth);
    }
    let Some(object) = value.as_object() else {
        return false;
    };
    let kind = kind_of(value);
    if kind.is_empty() {
        return ctx
            .this_entity
            .is_some_and(|entity| predicates::entity_matches(entity, value, ctx));
    }
    match kind {
        "all_of" => object
            .get("terms")
            .and_then(Value::as_array)
            .is_some_and(|terms| test_all(terms, ctx, rng, depth)),
        "any_of" | "alternative" => object
            .get("terms")
            .and_then(Value::as_array)
            .is_some_and(|terms| {
                terms
                    .iter()
                    .any(|term| test_at_depth(term, ctx, rng, depth))
            }),
        "inverted" => object
            .get("term")
            .is_some_and(|term| !test_at_depth(term, ctx, rng, depth)),
        "random_chance" => {
            let Some(chance) = object.get("chance").and_then(|chance| {
                eval_float(chance, ctx, rng)
            }) else {
                return false;
            };
            rng.next_f32() < chance as f32
        }
        "random_chance_with_enchanted_bonus" => {
            let Some(name) = object.get("enchantment").and_then(Value::as_str) else {
                return false;
            };
            let level = attacker_enchantment_level(ctx, name);
            let chance = if level > 0 {
                object
                    .get("enchanted_chance")
                    .and_then(|chance| level_based_value(chance, level))
            } else {
                object
                    .get("unenchanted_chance")
                    .and_then(|chance| eval_float(chance, ctx, rng))
                    .map(|chance| chance as f32)
            };
            chance.is_some_and(|chance| rng.next_f32() < chance)
        }
        "random_chance_with_looting" => {
            let base = object.get("chance").and_then(number).unwrap_or(0.0) as f32;
            let multiplier = object
                .get("looting_multiplier")
                .and_then(number)
                .unwrap_or(0.0) as f32;
            let level = attacker_enchantment_level(ctx, "minecraft:looting");
            rng.next_f32() < base + level as f32 * multiplier
        }
        "killed_by_player" => ctx.killed_by_player.unwrap_or(false),
        "survives_explosion" => ctx
            .explosion_radius
            .is_none_or(|radius| rng.next_f32() <= 1.0 / radius),
        "table_bonus" => {
            let Some(name) = object.get("enchantment").and_then(Value::as_str) else {
                return false;
            };
            let Some(chances) = object.get("chances").and_then(Value::as_array) else {
                return false;
            };
            if chances.is_empty() {
                return false;
            }
            let level = tool_enchantment_level(ctx, name).max(0) as usize;
            let index = level.min(chances.len() - 1);
            chances[index]
                .as_f64()
                .is_some_and(|chance| rng.next_f32() < chance as f32)
        }
        "weather_check" => {
            let raining = object.get("raining").and_then(boolean);
            let thundering = object.get("thundering").and_then(boolean);
            super::weather_matches(ctx, raining, thundering)
        }
        "time_check" => {
            let Some(range) = object.get("value") else {
                return false;
            };
            let period = object
                .get("period")
                .and_then(number)
                .map(|period| period as i64)
                .filter(|period| *period > 0);
            let time = ctx.world_time as i64;
            let time = period.map_or(time, |period| time % period);
            int_range_test(range, time, ctx, rng)
        }
        "value_check" => {
            let Some(provider) = object.get("value") else {
                return false;
            };
            let Some(range) = object.get("range") else {
                return false;
            };
            let Some(actual) = eval_int(provider, ctx, rng) else {
                return false;
            };
            int_range_test(range, i64::from(actual), ctx, rng)
        }
        "enchantment_active_check" => object
            .get("active")
            .and_then(boolean)
            .is_some_and(|active| ctx.enchantment_active == Some(active)),
        "block_state_property" => predicates::matches_block(value, ctx),
        "match_tool" => object
            .get("predicate")
            .is_some_and(|predicate| predicates::matches_tool(predicate, ctx)),
        "damage_source_properties" => object
            .get("predicate")
            .is_some_and(|predicate| predicates::matches_damage_source(predicate, ctx)),
        "location_check" => {
            let Some(predicate) = object.get("predicate") else {
                return false;
            };
            let offset = |key: &str| {
                object
                    .get(key)
                    .and_then(number)
                    .map_or(0, |value| value as i32)
            };
            predicates::matches_location(
                [offset("offsetX"), offset("offsetY"), offset("offsetZ")],
                predicate,
                ctx,
            )
        }
        "entity_properties" => {
            let target = object
                .get("entity")
                .and_then(Value::as_str)
                .unwrap_or("this");
            let predicate = object.get("predicate").cloned().unwrap_or(Value::Null);
            let Some(entity) = target_entity(target, ctx) else {
                return false;
            };
            if predicate.is_null() {
                return true;
            }
            predicates::entity_matches(entity, &predicate, ctx)
        }
        "entity_scores" => {
            let Some(entity) = object
                .get("entity")
                .and_then(Value::as_str)
                .and_then(|target| target_entity(target, ctx))
            else {
                return false;
            };
            let Some(scores) = object.get("scores").and_then(Value::as_object) else {
                return false;
            };
            let holder = entity.get_scoreboard_name();
            scores.iter().all(|(objective, range)| {
                read_score(&holder, objective, ctx)
                    .is_some_and(|score| int_range_test(range, i64::from(score), ctx, rng))
            })
        }
        "reference" => object
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| evaluate_reference(name, ctx, rng)),
        _ => false,
    }
}

pub fn test_conditions(
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> bool {
    match function.get("conditions") {
        None => true,
        Some(conditions) => conditions
            .as_array()
            .is_none_or(|terms| test_all(terms, ctx, rng, 0)),
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::item::Item;
    use pumpkin_data::item_stack::ItemStack;
    use serde_json::json;

    use super::*;

    fn rng() -> Xoroshiro {
        Xoroshiro::from_seed(12345)
    }

    fn check(value: &Value, ctx: &LootContextParameters<'_>) -> bool {
        test_predicate(value, ctx, &mut rng())
    }

    #[test]
    fn composite_conditions() {
        let ctx = LootContextParameters::default();
        assert!(check(&json!({"condition": "minecraft:all_of", "terms": []}), &ctx));
        assert!(!check(&json!({"condition": "minecraft:any_of", "terms": []}), &ctx));
        assert!(check(
            &json!({"condition": "minecraft:inverted", "term": {"condition": "minecraft:killed_by_player"}}),
            &ctx
        ));
        assert!(check(
            &json!({"condition": "minecraft:any_of", "terms": [
                {"condition": "minecraft:killed_by_player"},
                {"condition": "minecraft:inverted", "term": {"condition": "minecraft:killed_by_player"}}
            ]}),
            &ctx
        ));
        assert!(check(
            &json!([{"condition": "minecraft:inverted", "term": {"condition": "minecraft:killed_by_player"}}]),
            &ctx
        ));
    }

    #[test]
    fn killed_by_player_reads_context() {
        let mut ctx = LootContextParameters::default();
        let predicate = json!({"condition": "minecraft:killed_by_player"});
        assert!(!check(&predicate, &ctx));
        ctx.killed_by_player = Some(true);
        assert!(check(&predicate, &ctx));
    }

    #[test]
    fn random_chance_bounds() {
        let ctx = LootContextParameters::default();
        assert!(check(&json!({"condition": "minecraft:random_chance", "chance": 1.0}), &ctx));
        assert!(!check(&json!({"condition": "minecraft:random_chance", "chance": 0.0}), &ctx));
        assert!(check(
            &json!({"condition": "minecraft:random_chance", "chance": {"type": "minecraft:constant", "value": 1}}),
            &ctx
        ));
    }

    #[test]
    fn value_check_and_providers() {
        let ctx = LootContextParameters::default();
        assert!(check(
            &json!({"condition": "minecraft:value_check", "value": 5, "range": {"min": 3, "max": 7}}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:value_check", "value": 9, "range": {"min": 3, "max": 7}}),
            &ctx
        ));
        assert!(check(
            &json!({"condition": "minecraft:value_check", "value": {"type": "minecraft:uniform", "min": 2, "max": 4}, "range": {"min": 2, "max": 4}}),
            &ctx
        ));
        assert!(check(
            &json!({"condition": "minecraft:value_check", "value": 4, "range": 4}),
            &ctx
        ));
        assert!(check(
            &json!({"condition": "minecraft:value_check", "value": {"type": "minecraft:binomial", "n": 5, "p": 1.0}, "range": 5}),
            &ctx
        ));
    }

    #[test]
    fn time_check_uses_period() {
        let ctx = LootContextParameters {
            world_time: 24_100,
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:time_check", "value": {"min": 50, "max": 150}, "period": 24000}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:time_check", "value": {"min": 50, "max": 150}}),
            &ctx
        ));
    }

    #[test]
    fn weather_check_reads_flags() {
        let ctx = LootContextParameters {
            is_raining: Some(true),
            is_thundering: Some(false),
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:weather_check", "raining": true, "thundering": false}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:weather_check", "raining": false}),
            &ctx
        ));
    }

    #[test]
    fn match_tool_with_components() {
        let ctx = LootContextParameters {
            tool: Some(ItemStack::new(1, &Item::DIAMOND_PICKAXE)),
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:match_tool", "predicate": {"items": "minecraft:diamond_pickaxe"}}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:match_tool", "predicate": {"items": "minecraft:stick"}}),
            &ctx
        ));
        assert!(check(
            &json!({"condition": "minecraft:match_tool", "predicate": {"items": ["minecraft:stick", "minecraft:diamond_pickaxe"], "count": {"min": 1}}}),
            &ctx
        ));
    }

    #[test]
    fn table_bonus_picks_chance_by_level() {
        let mut tool = ItemStack::new(1, &Item::DIAMOND_PICKAXE);
        tool.enchant(&pumpkin_data::Enchantment::FORTUNE, 2);
        let ctx = LootContextParameters {
            tool: Some(tool),
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:table_bonus", "enchantment": "minecraft:fortune", "chances": [0.0, 0.0, 1.0]}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:table_bonus", "enchantment": "minecraft:fortune", "chances": [1.0, 1.0, 0.0]}),
            &ctx
        ));
    }

    #[test]
    fn survives_explosion_without_radius() {
        let ctx = LootContextParameters::default();
        assert!(check(&json!({"condition": "minecraft:survives_explosion"}), &ctx));
        let ctx = LootContextParameters {
            explosion_radius: Some(1.0),
            ..Default::default()
        };
        assert!(check(&json!({"condition": "minecraft:survives_explosion"}), &ctx));
    }

    #[test]
    fn enchantment_active_check_reads_context() {
        let ctx = LootContextParameters {
            enchantment_active: Some(true),
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:enchantment_active_check", "active": true}),
            &ctx
        ));
        assert!(!check(
            &json!({"condition": "minecraft:enchantment_active_check", "active": false}),
            &ctx
        ));
    }

    #[test]
    fn random_chance_enchantment_level_provider() {
        let ctx = LootContextParameters {
            enchantment_level: Some(3),
            ..Default::default()
        };
        assert!(check(
            &json!({"condition": "minecraft:random_chance", "chance": {"type": "minecraft:enchantment_level", "amount": {"type": "minecraft:linear", "base": 0.5, "per_level_above_first": 0.25}}}),
            &ctx
        ));
    }

    #[test]
    fn reference_resolves_and_blocks_cycles() {
        let lookup = |name: &str| -> Option<Value> {
            match name {
                "test:yes" => Some(json!({"condition": "minecraft:all_of", "terms": []})),
                "test:loop_a" => Some(json!({"condition": "minecraft:reference", "name": "test:loop_b"})),
                "test:loop_b" => Some(json!({"condition": "minecraft:reference", "name": "test:loop_a"})),
                "test:not_loop" => Some(json!({"condition": "minecraft:inverted", "term": {"condition": "minecraft:reference", "name": "test:loop_a"}})),
                _ => None,
            }
        };
        let ctx = LootContextParameters {
            predicate_lookup: Some(&lookup),
            ..Default::default()
        };
        assert!(check(&json!({"condition": "minecraft:reference", "name": "test:yes"}), &ctx));
        assert!(!check(&json!({"condition": "minecraft:reference", "name": "test:loop_a"}), &ctx));
        assert!(!check(&json!({"condition": "minecraft:reference", "name": "test:missing"}), &ctx));
        assert!(check(&json!({"condition": "minecraft:reference", "name": "test:not_loop"}), &ctx));
    }

    #[test]
    fn level_based_values() {
        assert_eq!(level_based_value(&json!(2), 5), Some(2.0));
        assert_eq!(
            level_based_value(&json!({"type": "linear", "base": 1.0, "per_level_above_first": 0.5}), 3),
            Some(2.0)
        );
        assert_eq!(
            level_based_value(&json!({"type": "fraction", "numerator": 1, "denominator": 4}), 1),
            Some(0.25)
        );
        assert_eq!(
            level_based_value(&json!({"type": "levels_squared", "added": 1}), 3),
            Some(10.0)
        );
        assert_eq!(
            level_based_value(&json!({"type": "lookup", "values": [1, 2, 3], "fallback": 9}), 4),
            Some(9.0)
        );
        assert_eq!(
            level_based_value(&json!({"type": "clamped", "value": 10, "min": 0, "max": 4}), 1),
            Some(4.0)
        );
    }
}
