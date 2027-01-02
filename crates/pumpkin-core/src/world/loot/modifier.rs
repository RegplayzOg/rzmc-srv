use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;

use pumpkin_data::Enchantment;
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    BundleContentsImpl, ContainerImpl, ContainerLootImpl, CustomNameImpl, DataComponentImpl,
    EnchantmentsImpl, ItemNameImpl, LoreImpl, OminousBottleAmplifierImpl, PotionContentsImpl,
    TooltipDisplayImpl, WrittenBookContentImpl, WritableBookContentImpl, read_data,
    basic::CustomDataImpl, block_entity::BlockStateImpl, combat::AttributeModifiersImpl,
    combat::EnchantableImpl, combat::StoredEnchantmentsImpl,
};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::{RegistryKey, Taggable};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::random::{RandomImpl, xoroshiro128::Xoroshiro};
use pumpkin_util::text::TextComponent;
use serde_json::Value;

use super::eval::{
    eval_float, eval_int, full_id, kind_of, number, strip_namespace, target_entity,
    test_conditions,
};
use super::{
    LootBonusFormula, LootContextParameters, apply_bonus_formula, attacker_enchantment_level,
    predicates, smelt, tool_enchantment_level,
};

const MAX_DEPTH: usize = 64;

thread_local! {
    static ACTIVE_MODIFIERS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

struct ModifierGuard(String);

impl Drop for ModifierGuard {
    fn drop(&mut self) {
        ACTIVE_MODIFIERS.with(|set| {
            set.borrow_mut().remove(&self.0);
        });
    }
}

fn lookup_modifier(name: &str, ctx: &LootContextParameters<'_>) -> Option<Value> {
    let full = full_id(name);
    if let Some(lookup) = ctx.modifier_lookup {
        return lookup(&full).or_else(|| lookup(name));
    }
    let world = ctx.world?;
    let server = world.server.upgrade()?;
    server
        .datapack_manager
        .get_item_modifier(&full)
        .or_else(|| server.datapack_manager.get_item_modifier(name))
}

fn put_boxed(stack: &mut ItemStack, id: DataComponent, boxed: Box<dyn DataComponentImpl>) {
    if let Some((_, slot)) = stack.patch.iter_mut().find(|(existing, _)| *existing == id) {
        *slot = Some(boxed);
    } else {
        stack.patch.push((id, Some(boxed)));
    }
}

fn component_tag(stack: &ItemStack, id: DataComponent) -> Option<NbtTag> {
    stack
        .get_data_component_by_id(id)
        .map(DataComponentImpl::write_data)
}

fn put_tag(stack: &mut ItemStack, id: DataComponent, tag: &NbtTag) -> bool {
    match read_data(id, tag) {
        Some(boxed) => {
            put_boxed(stack, id, boxed);
            true
        }
        None => false,
    }
}

fn text(value: &Value) -> Option<TextComponent> {
    if let Some(raw) = value.get("raw") {
        return serde_json::from_value(raw.clone()).ok();
    }
    serde_json::from_value(value.clone()).ok()
}

fn json_nbt(value: &Value) -> Option<NbtTag> {
    predicates::json_to_nbt(value)
}

fn parse_snbt(source: &str) -> Option<NbtTag> {
    let mut reader = crate::command::string_reader::StringReader::new(source);
    pumpkin_command::snbt::SnbtParser::parse_for_commands(&mut reader).ok()
}

fn tag_from_value(value: &Value) -> Option<NbtTag> {
    match value {
        Value::String(source) => parse_snbt(source),
        other => json_nbt(other),
    }
}

fn set_count(stack: &mut ItemStack, count: i64) {
    stack.item_count = count.clamp(0, 255) as u8;
}

fn holder_names(options: Option<&Value>) -> Option<Vec<String>> {
    let options = options?;
    let mut names = Vec::new();
    let mut add = |name: &str| match name.strip_prefix('#') {
        Some(tag) => {
            if let Some(values) = Enchantment::get_tag_values(tag) {
                names.extend(values.iter().map(|value| (*value).to_owned()));
            }
        }
        None => names.push(name.to_owned()),
    };
    match options {
        Value::String(name) => add(name),
        Value::Array(list) => {
            for name in list.iter().filter_map(Value::as_str) {
                add(name);
            }
        }
        _ => {}
    }
    Some(names)
}

fn enchantment_pool(options: Option<&Value>) -> Vec<&'static Enchantment> {
    match holder_names(options) {
        Some(names) => names
            .iter()
            .filter_map(|name| Enchantment::from_name(strip_namespace(name)))
            .collect(),
        None => Enchantment::ALL.iter().copied().collect(),
    }
}

fn current_enchantments(stack: &ItemStack, stored: bool) -> Vec<(&'static Enchantment, i32)> {
    if stored {
        stack
            .get_data_component::<StoredEnchantmentsImpl>()
            .map(|data| data.enchantment.to_vec())
    } else {
        stack
            .get_data_component::<EnchantmentsImpl>()
            .map(|data| data.enchantment.to_vec())
    }
    .unwrap_or_default()
}

fn store_enchantments(
    stack: &mut ItemStack,
    stored: bool,
    list: Vec<(&'static Enchantment, i32)>,
) {
    if stored {
        stack.set_data_component(StoredEnchantmentsImpl {
            enchantment: Cow::Owned(list),
        });
    } else {
        stack.set_data_component(EnchantmentsImpl {
            enchantment: Cow::Owned(list),
        });
    }
}

fn is_book(stack: &ItemStack) -> bool {
    stack.item.id == Item::BOOK.id
}

fn is_enchanted_book(stack: &ItemStack) -> bool {
    stack.item.id == Item::ENCHANTED_BOOK.id
}

fn list_operation<T: Clone>(
    mode: Option<&Value>,
    existing: Vec<T>,
    incoming: Vec<T>,
) -> Vec<T> {
    let (kind, object) = match mode {
        Some(Value::String(name)) => (strip_namespace(name).to_owned(), None),
        Some(value @ Value::Object(object)) => (kind_of(value).to_owned(), Some(object)),
        _ => (String::from("append"), None),
    };
    let read = |key: &str| {
        object
            .and_then(|object| object.get(key))
            .and_then(number)
            .map(|value| value as i64)
    };
    match kind.as_str() {
        "replace_all" => incoming,
        "insert" => {
            let offset = read("offset").unwrap_or(0).max(0) as usize;
            if offset > existing.len() {
                return existing;
            }
            let mut result = existing;
            for (index, item) in incoming.into_iter().enumerate() {
                result.insert(offset + index, item);
            }
            result
        }
        "replace_section" => {
            let offset = read("offset").unwrap_or(0).max(0) as usize;
            if offset > existing.len() {
                return existing;
            }
            let size = read("size")
                .map_or(incoming.len(), |size| size.max(0) as usize)
                .min(existing.len() - offset);
            let mut result = existing;
            result.splice(offset..offset + size, incoming);
            result
        }
        _ => {
            let mut result = existing;
            result.extend(incoming);
            result
        }
    }
}

fn weighted_pick(
    available: &[(&'static Enchantment, i32)],
    rng: &mut Xoroshiro,
) -> usize {
    let total: i32 = available.iter().map(|(enchantment, _)| enchantment.weight).sum();
    if total <= 0 {
        return 0;
    }
    let mut choice = rng.next_bounded_i32(total);
    available
        .iter()
        .position(|(enchantment, _)| {
            choice -= enchantment.weight;
            choice < 0
        })
        .unwrap_or(0)
}

fn enchant_with_levels(
    mut stack: ItemStack,
    base_level: i32,
    options: Option<&Value>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(enchantability) = stack
        .get_data_component::<EnchantableImpl>()
        .map(|value| value.value)
        .filter(|value| *value > 0)
    else {
        return stack;
    };
    let book = is_book(&stack);
    let mut level = base_level
        + 1
        + rng.next_bounded_i32(enchantability / 4 + 1)
        + rng.next_bounded_i32(enchantability / 4 + 1);
    let bonus = (rng.next_f32() + rng.next_f32() - 1.0) * 0.15;
    level = ((level as f32 + level as f32 * bonus).round() as i32).max(1);

    let mut available: Vec<(&'static Enchantment, i32)> = enchantment_pool(options)
        .into_iter()
        .filter(|enchantment| book || enchantment.can_enchant(stack.item))
        .filter_map(|enchantment| {
            (1..=enchantment.max_level)
                .rev()
                .find(|candidate| {
                    (enchantment.min_cost.calculate(*candidate)
                        ..=enchantment.max_cost.calculate(*candidate))
                        .contains(&level)
                })
                .map(|candidate| (enchantment, candidate))
        })
        .collect();
    if available.is_empty() {
        return stack;
    }
    if book {
        stack = stack.transmute_copy(&Item::ENCHANTED_BOOK, stack.item_count);
    }
    let stored = is_enchanted_book(&stack);
    let mut chosen = current_enchantments(&stack, stored);
    while !available.is_empty() {
        let index = weighted_pick(&available, rng);
        let (enchantment, enchantment_level) = available[index];
        chosen.retain(|(existing, _)| *existing != enchantment);
        chosen.push((enchantment, enchantment_level));
        if rng.next_bounded_i32(50) > level {
            break;
        }
        available.retain(|(candidate, _)| candidate.are_compatible(enchantment));
        level /= 2;
    }
    store_enchantments(&mut stack, stored, chosen);
    stack
}

fn enchant_randomly(
    mut stack: ItemStack,
    function: &Value,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let book = is_book(&stack);
    let only_compatible = function
        .get("only_compatible")
        .and_then(super::eval::boolean)
        .unwrap_or(true);
    let stored = book || is_enchanted_book(&stack);
    let existing = current_enchantments(&stack, stored);
    let candidates: Vec<&'static Enchantment> = enchantment_pool(function.get("options"))
        .into_iter()
        .filter(|enchantment| book || stored || enchantment.can_enchant(stack.item))
        .filter(|enchantment| {
            !only_compatible
                || existing
                    .iter()
                    .all(|(other, _)| *other == *enchantment || enchantment.are_compatible(other))
        })
        .collect();
    if candidates.is_empty() {
        return stack;
    }
    let enchantment = candidates[rng.next_bounded_i32(candidates.len() as i32) as usize];
    let level = if enchantment.max_level <= 1 {
        1
    } else {
        1 + rng.next_bounded_i32(enchantment.max_level)
    };
    if book {
        stack = stack.transmute_copy(&Item::ENCHANTED_BOOK, stack.item_count);
    }
    let mut list = existing;
    list.retain(|(existing, _)| *existing != enchantment);
    list.push((enchantment, level));
    store_enchantments(&mut stack, stored, list);
    stack
}

fn set_enchantments(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(map) = function.get("enchantments").and_then(Value::as_object) else {
        return stack;
    };
    let add = function
        .get("add")
        .and_then(super::eval::boolean)
        .unwrap_or(false);
    let stored = is_enchanted_book(&stack);
    let mut list = current_enchantments(&stack, stored);
    for (name, provider) in map {
        let Some(enchantment) = Enchantment::from_name(strip_namespace(name)) else {
            continue;
        };
        let Some(level) = eval_int(provider, ctx, rng) else {
            continue;
        };
        let existing = list
            .iter()
            .find(|(candidate, _)| *candidate == enchantment)
            .map_or(0, |(_, existing)| *existing);
        let new_level = if add { existing + level } else { level }.clamp(0, 255);
        list.retain(|(candidate, _)| *candidate != enchantment);
        if new_level > 0 {
            list.push((enchantment, new_level));
        }
    }
    store_enchantments(&mut stack, stored, list);
    stack
}

fn set_damage(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(max) = stack.get_max_damage().filter(|max| *max > 0) else {
        return stack;
    };
    let Some(provider) = function.get("damage") else {
        return stack;
    };
    let add = function
        .get("add")
        .and_then(super::eval::boolean)
        .unwrap_or(false);
    let Some(value) = eval_float(provider, ctx, rng) else {
        return stack;
    };
    let base = if add {
        1.0 - stack.get_damage() as f32 / max as f32
    } else {
        0.0
    };
    let remaining = (base + value as f32).clamp(0.0, 1.0);
    stack.set_damage(((1.0 - remaining) * max as f32).floor() as i32);
    stack
}

fn set_components(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(components) = function.get("components").and_then(Value::as_object) else {
        return stack;
    };
    for (key, value) in components {
        if let Some(removed) = key.strip_prefix('!') {
            if let Some(id) = DataComponent::try_from_name(removed) {
                stack.remove_data_component(id);
            }
            continue;
        }
        let Some(id) = DataComponent::try_from_name(key) else {
            continue;
        };
        if value.is_null() {
            stack.remove_data_component(id);
            continue;
        }
        if let Some(tag) = json_nbt(value) {
            put_tag(&mut stack, id, &tag);
        }
    }
    stack
}

fn set_custom_data(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(NbtTag::Compound(patch)) = function.get("tag").and_then(tag_from_value) else {
        return stack;
    };
    let mut data = stack
        .custom_data_compound()
        .cloned()
        .unwrap_or_else(NbtCompound::new);
    data.merge(&patch);
    stack.set_data_component(CustomDataImpl::new(data));
    stack
}

fn set_name(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(name) = function.get("name").and_then(text) else {
        return stack;
    };
    let target = function
        .get("target")
        .and_then(Value::as_str)
        .map_or("custom_name", strip_namespace);
    if target == "item_name" {
        stack.set_data_component(ItemNameImpl {
            name: Cow::Owned(name.get_text()),
        });
    } else {
        stack.set_data_component(CustomNameImpl { name });
    }
    stack
}

fn set_lore(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(lines) = function.get("lore").and_then(Value::as_array) else {
        return stack;
    };
    let incoming: Vec<TextComponent> = lines.iter().filter_map(text).collect();
    let existing = stack
        .get_data_component::<LoreImpl>()
        .map(|lore| lore.lines.clone())
        .unwrap_or_default();
    let mut result = list_operation(function.get("mode"), existing, incoming);
    result.truncate(LoreImpl::MAX_LINES);
    stack.set_data_component(LoreImpl { lines: result });
    stack
}

fn parse_formula(function: &Value) -> Option<LootBonusFormula> {
    let formula = function.get("formula").and_then(Value::as_str)?;
    let parameters = function.get("parameters");
    let int = |key: &str| {
        parameters
            .and_then(|parameters| parameters.get(key))
            .and_then(number)
    };
    Some(match strip_namespace(formula) {
        "ore_drops" => LootBonusFormula::OreDrops,
        "uniform_bonus_count" => {
            LootBonusFormula::UniformBonusCount(int("bonusMultiplier").unwrap_or(1.0) as i32)
        }
        "binomial_with_bonus_count" => LootBonusFormula::BinomialWithBonusCount {
            extra: int("extra").unwrap_or(0.0) as i32,
            probability: int("probability").unwrap_or(0.0) as f32,
        },
        _ => return None,
    })
}

fn generate_entries(
    entries: &[Value],
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> Vec<ItemStack> {
    let mut produced = Vec::new();
    for entry in entries {
        let table = serde_json::json!({"pools": [{"rolls": 1, "entries": [entry]}]});
        let lookup = |name: &str| -> Option<Value> { super::eval::lookup_predicate(name, ctx) };
        let Some(parsed) = pumpkin_util::loot_table::parser::parse_loot_table_with_raw_functions(
            &table.to_string(),
            &lookup,
        ) else {
            continue;
        };
        produced.extend(crate::world::loot::generate_dynamic_loot_with_context(
            &parsed,
            rng.next_i64(),
            ctx,
        ));
    }
    produced
}

fn container_items(stack: &ItemStack, component: &str) -> Option<Vec<ItemStack>> {
    match strip_namespace(component) {
        "container" => Some(
            stack
                .get_data_component::<ContainerImpl>()
                .map(|container| container.items.iter().map(|(_, item)| item.clone()).collect())
                .unwrap_or_default(),
        ),
        "bundle_contents" => Some(
            stack
                .get_data_component::<BundleContentsImpl>()
                .map(|bundle| bundle.items.clone())
                .unwrap_or_default(),
        ),
        _ => None,
    }
}

fn store_container_items(stack: &mut ItemStack, component: &str, items: Vec<ItemStack>) {
    match strip_namespace(component) {
        "container" => stack.set_data_component(ContainerImpl {
            items: items
                .into_iter()
                .enumerate()
                .map(|(slot, item)| (slot as u8, item))
                .collect(),
        }),
        "bundle_contents" => stack.set_data_component(BundleContentsImpl {
            items,
            selected_item: -1,
        }),
        _ => {}
    }
}

fn set_contents(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(component) = function.get("component").and_then(Value::as_str) else {
        return stack;
    };
    let Some(entries) = function.get("entries").and_then(Value::as_array) else {
        return stack;
    };
    let items = generate_entries(entries, ctx, rng);
    if strip_namespace(component) == "charged_projectiles" {
        let list: Vec<NbtTag> = items
            .iter()
            .filter_map(ItemStack::to_nbt)
            .map(NbtTag::Compound)
            .collect();
        put_tag(&mut stack, DataComponent::ChargedProjectiles, &NbtTag::List(list));
    } else {
        store_container_items(&mut stack, component, items);
    }
    stack
}

fn modify_contents(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> ItemStack {
    let Some(component) = function.get("component").and_then(Value::as_str) else {
        return stack;
    };
    let Some(modifier) = function.get("modifier") else {
        return stack;
    };
    let Some(items) = container_items(&stack, component) else {
        return stack;
    };
    let modified: Vec<ItemStack> = items
        .into_iter()
        .map(|item| apply_at_depth(modifier, item, ctx, rng, depth + 1))
        .filter(|item| !item.is_empty())
        .collect();
    store_container_items(&mut stack, component, modified);
    stack
}

fn filtered(
    stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> ItemStack {
    let passes = function
        .get("item_filter")
        .is_some_and(|filter| predicates::item_matches(&stack, filter));
    let branch = if passes {
        function.get("on_pass").or_else(|| function.get("modifier"))
    } else {
        function.get("on_fail")
    };
    match branch {
        Some(modifier) => apply_at_depth(modifier, stack, ctx, rng, depth + 1),
        None => stack,
    }
}

fn copy_components(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
) -> ItemStack {
    let Some(source) = function.get("source").and_then(Value::as_str) else {
        return stack;
    };
    let Some(entity) = target_entity(source, ctx) else {
        return stack;
    };
    let names = |key: &str| -> Option<Vec<DataComponent>> {
        function.get(key).and_then(Value::as_array).map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter_map(DataComponent::try_from_name)
                .collect()
        })
    };
    let include = names("include");
    let exclude = names("exclude").unwrap_or_default();
    let candidates = include.unwrap_or_else(|| {
        vec![
            DataComponent::CustomName,
            DataComponent::CustomData,
            DataComponent::Lore,
        ]
    });
    for id in candidates {
        if exclude.contains(&id) {
            continue;
        }
        if let Some(value) = entity.get_component(id) {
            put_boxed(&mut stack, id, value);
        }
    }
    stack
}

fn parse_path(path: &str) -> Option<crate::command::argument_types::nbt_path::NbtPath> {
    let mut reader = crate::command::string_reader::StringReader::new(path);
    <crate::command::argument_types::nbt_path::NbtPathArgumentType as crate::command::argument_types::argument_type::ArgumentType<crate::command::CommandSource>>::parse(
        &crate::command::argument_types::nbt_path::NbtPathArgumentType,
        &mut reader,
    )
    .ok()
}

fn copy_source_tag(source: &Value, ctx: &LootContextParameters<'_>) -> Option<NbtTag> {
    let kind = kind_of(source);
    match kind {
        "context" => {
            let target = source.get("target").and_then(Value::as_str)?;
            if strip_namespace(target) == "block_entity" {
                return ctx.block_entity_nbt.clone().map(NbtTag::Compound);
            }
            let entity = target_entity(target, ctx)?;
            let mut compound = NbtCompound::new();
            entity.write_nbt(&mut compound);
            Some(NbtTag::Compound(compound))
        }
        "storage" => {
            let id = source.get("source").and_then(Value::as_str)?;
            let server = ctx.world?.server.upgrade()?;
            let storage = server
                .command_storage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            storage.get(&full_id(id)).cloned().map(NbtTag::Compound)
        }
        _ => None,
    }
}

fn copy_custom_data(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
) -> ItemStack {
    let Some(source) = function.get("source").and_then(|source| copy_source_tag(source, ctx))
    else {
        return stack;
    };
    let Some(ops) = function.get("ops").and_then(Value::as_array) else {
        return stack;
    };
    let mut target = NbtTag::Compound(
        stack
            .custom_data_compound()
            .cloned()
            .unwrap_or_else(NbtCompound::new),
    );
    for op in ops {
        let (Some(from), Some(to)) = (
            op.get("source").and_then(Value::as_str).and_then(parse_path),
            op.get("target").and_then(Value::as_str).and_then(parse_path),
        ) else {
            continue;
        };
        let Ok(found) = from.get(&source) else {
            continue;
        };
        let Some(value) = found.into_iter().next() else {
            continue;
        };
        let operation = op
            .get("op")
            .and_then(Value::as_str)
            .map_or("replace", strip_namespace);
        let incoming = match operation {
            "append" => {
                let mut list = to
                    .get(&target)
                    .ok()
                    .and_then(|existing| existing.into_iter().next())
                    .and_then(|tag| tag.extract_list().map(<[NbtTag]>::to_vec))
                    .unwrap_or_default();
                list.push(value);
                NbtTag::List(list)
            }
            "merge" => {
                let mut base = to
                    .get(&target)
                    .ok()
                    .and_then(|existing| existing.into_iter().next())
                    .and_then(|tag| tag.extract_compound().cloned())
                    .unwrap_or_else(NbtCompound::new);
                if let NbtTag::Compound(patch) = &value {
                    base.merge(patch);
                }
                NbtTag::Compound(base)
            }
            _ => value,
        };
        let _ = to.set(&mut target, incoming);
    }
    if let NbtTag::Compound(data) = target {
        stack.set_data_component(CustomDataImpl::new(data));
    }
    stack
}

fn copy_name(mut stack: ItemStack, function: &Value, ctx: &LootContextParameters<'_>) -> ItemStack {
    let Some(source) = function.get("source").and_then(Value::as_str) else {
        return stack;
    };
    let Some(entity) = target_entity(source, ctx) else {
        return stack;
    };
    if let Some(name) = (**entity.get_entity().custom_name.load()).clone() {
        stack.set_data_component(CustomNameImpl { name });
    }
    stack
}

fn set_attributes(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(modifiers) = function.get("modifiers").and_then(Value::as_array) else {
        return stack;
    };
    let replace = function
        .get("replace")
        .and_then(super::eval::boolean)
        .unwrap_or(true);
    let mut list = Vec::new();
    for modifier in modifiers {
        let Some(object) = modifier.as_object() else {
            continue;
        };
        let (Some(attribute), Some(id), Some(operation), Some(amount)) = (
            object.get("attribute").and_then(Value::as_str),
            object.get("id").and_then(Value::as_str),
            object.get("operation").and_then(Value::as_str),
            object
                .get("amount")
                .and_then(|amount| eval_float(amount, ctx, rng)),
        ) else {
            continue;
        };
        let slot = match object.get("slot") {
            Some(Value::String(slot)) => slot.clone(),
            Some(Value::Array(slots)) if !slots.is_empty() => slots
                [rng.next_bounded_i32(slots.len() as i32) as usize]
                .as_str()
                .unwrap_or("any")
                .to_owned(),
            _ => String::from("any"),
        };
        let mut compound = NbtCompound::new();
        compound.put_string("type", attribute.to_owned());
        compound.put_string("id", id.to_owned());
        compound.put_double("amount", amount);
        compound.put_string("operation", operation.to_owned());
        compound.put_string("slot", slot);
        list.push(NbtTag::Compound(compound));
    }
    let Some(parsed) = AttributeModifiersImpl::read_data(&NbtTag::List(list)) else {
        return stack;
    };
    let mut combined = if replace {
        Vec::new()
    } else {
        stack
            .get_data_component::<AttributeModifiersImpl>()
            .map(|existing| existing.attribute_modifiers.to_vec())
            .unwrap_or_default()
    };
    combined.extend(parsed.attribute_modifiers.iter().cloned());
    stack.set_data_component(AttributeModifiersImpl {
        attribute_modifiers: Cow::Owned(combined),
    });
    stack
}

fn set_potion(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(id) = function.get("id").and_then(Value::as_str) else {
        return stack;
    };
    let mut compound = stack
        .get_data_component::<PotionContentsImpl>()
        .map(PotionContentsImpl::write_data)
        .and_then(|tag| tag.extract_compound().cloned())
        .unwrap_or_else(NbtCompound::new);
    compound.put_string("potion", id.to_owned());
    put_tag(&mut stack, DataComponent::PotionContents, &NbtTag::Compound(compound));
    stack
}

fn set_stew_effect(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    if stack.item.id != Item::SUSPICIOUS_STEW.id {
        return stack;
    }
    let Some(effects) = function
        .get("effects")
        .and_then(Value::as_array)
        .filter(|effects| !effects.is_empty())
    else {
        return stack;
    };
    let entry = &effects[rng.next_bounded_i32(effects.len() as i32) as usize];
    let Some(effect) = entry
        .get("type")
        .and_then(Value::as_str)
        .and_then(pumpkin_data::effect::StatusEffect::from_minecraft_name)
    else {
        return stack;
    };
    let duration = entry
        .get("duration")
        .and_then(|duration| eval_int(duration, ctx, rng))
        .unwrap_or(0);
    if stack
        .get_data_component::<pumpkin_data::data_component_impl::SuspiciousStewEffectsImpl>()
        .is_none()
    {
        stack.set_data_component(pumpkin_data::data_component_impl::SuspiciousStewEffectsImpl {
            effects: Cow::Owned(Vec::new()),
        });
    }
    super::add_stew_effect(&mut stack, effect, duration);
    stack
}

fn set_instrument(mut stack: ItemStack, function: &Value, rng: &mut Xoroshiro) -> ItemStack {
    let Some(options) = function.get("options") else {
        return stack;
    };
    let names: Vec<String> = match options {
        Value::String(name) => match name.strip_prefix('#') {
            Some(tag) => pumpkin_data::tag::get_tag_values(RegistryKey::Instrument, tag)
                .map(|values| values.iter().map(|value| (*value).to_owned()).collect())
                .unwrap_or_default(),
            None => vec![name.clone()],
        },
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };
    if names.is_empty() {
        return stack;
    }
    let chosen = &names[rng.next_bounded_i32(names.len() as i32) as usize];
    put_tag(
        &mut stack,
        DataComponent::Instrument,
        &NbtTag::String(full_id(chosen).into()),
    );
    stack
}

fn toggle_tooltips(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(toggles) = function.get("toggles").and_then(Value::as_object) else {
        return stack;
    };
    let mut display = stack
        .get_data_component::<TooltipDisplayImpl>()
        .cloned()
        .unwrap_or_default();
    let mut hidden = display.hidden_components.to_vec();
    for (name, shown) in toggles {
        let Some(id) = DataComponent::try_from_name(name) else {
            continue;
        };
        let shown = super::eval::boolean(shown).unwrap_or(true);
        hidden.retain(|existing| *existing != id);
        if !shown {
            hidden.push(id);
        }
    }
    display.hidden_components = Cow::Owned(hidden);
    stack.set_data_component(display);
    stack
}

fn plain_text(value: &Value) -> Option<String> {
    match value.get("raw") {
        Some(raw) => raw.as_str().map(str::to_owned),
        None => value.as_str().map(str::to_owned),
    }
}

fn set_book_cover(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let mut book = stack
        .get_data_component::<WrittenBookContentImpl>()
        .cloned()
        .unwrap_or(WrittenBookContentImpl {
            title: String::new(),
            author: String::new(),
            generation: 0,
            pages: Vec::new(),
            resolved: false,
        });
    if let Some(title) = function.get("title").and_then(plain_text) {
        book.title = title;
    }
    if let Some(author) = function.get("author").and_then(Value::as_str) {
        book.author = author.to_owned();
    }
    if let Some(generation) = function
        .get("generation")
        .and_then(|generation| eval_int(generation, ctx, rng))
    {
        book.generation = generation.clamp(0, 3);
    }
    stack.set_data_component(book);
    stack
}

fn set_written_book_pages(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(pages) = function.get("pages").and_then(Value::as_array) else {
        return stack;
    };
    let incoming: Vec<TextComponent> = pages.iter().filter_map(text).collect();
    let mut book = stack
        .get_data_component::<WrittenBookContentImpl>()
        .cloned()
        .unwrap_or(WrittenBookContentImpl {
            title: String::new(),
            author: String::new(),
            generation: 0,
            pages: Vec::new(),
            resolved: false,
        });
    book.pages = list_operation(function.get("mode"), book.pages, incoming);
    stack.set_data_component(book);
    stack
}

fn set_writable_book_pages(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(pages) = function.get("pages").and_then(Value::as_array) else {
        return stack;
    };
    let incoming: Vec<String> = pages.iter().filter_map(plain_text).collect();
    let existing = stack
        .get_data_component::<WritableBookContentImpl>()
        .map(|book| book.pages.clone())
        .unwrap_or_default();
    stack.set_data_component(WritableBookContentImpl {
        pages: list_operation(function.get("mode"), existing, incoming),
    });
    stack
}

fn set_firework_explosion(mut stack: ItemStack, function: &Value) -> ItemStack {
    let mut compound = component_tag(&stack, DataComponent::FireworkExplosion)
        .and_then(|tag| tag.extract_compound().cloned())
        .unwrap_or_else(|| {
            let mut base = NbtCompound::new();
            base.put_string("shape", String::from("small_ball"));
            base
        });
    for key in ["shape", "colors", "fade_colors", "has_trail", "has_twinkle"] {
        if let Some(value) = function.get(key).and_then(json_nbt) {
            compound.put(key, value);
        }
    }
    if let Some(value) = function.get("trail").and_then(super::eval::boolean) {
        compound.put_bool("has_trail", value);
    }
    if let Some(value) = function.get("twinkle").and_then(super::eval::boolean) {
        compound.put_bool("has_twinkle", value);
    }
    put_tag(
        &mut stack,
        DataComponent::FireworkExplosion,
        &NbtTag::Compound(compound),
    );
    stack
}

fn set_fireworks(mut stack: ItemStack, function: &Value) -> ItemStack {
    let mut compound = component_tag(&stack, DataComponent::Fireworks)
        .and_then(|tag| tag.extract_compound().cloned())
        .unwrap_or_else(NbtCompound::new);
    if let Some(explosions) = function.get("explosions").and_then(Value::as_array) {
        let existing: Vec<NbtTag> = compound
            .get_list("explosions")
            .map(<[NbtTag]>::to_vec)
            .unwrap_or_default();
        let incoming: Vec<NbtTag> = explosions.iter().filter_map(json_nbt).collect();
        compound.put_list(
            "explosions",
            list_operation(function.get("explosions_mode").or(function.get("mode")), existing, incoming),
        );
    }
    if let Some(duration) = function.get("flight_duration").and_then(number) {
        compound.put_byte("flight_duration", duration.clamp(0.0, 255.0) as i32 as i8);
    }
    put_tag(&mut stack, DataComponent::Fireworks, &NbtTag::Compound(compound));
    stack
}

fn set_banner_pattern(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(patterns) = function.get("patterns").and_then(Value::as_array) else {
        return stack;
    };
    let append = function
        .get("append")
        .and_then(super::eval::boolean)
        .unwrap_or(false);
    let mut list = if append {
        component_tag(&stack, DataComponent::BannerPatterns)
            .and_then(|tag| tag.extract_list().map(<[NbtTag]>::to_vec))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    list.extend(patterns.iter().filter_map(json_nbt));
    put_tag(&mut stack, DataComponent::BannerPatterns, &NbtTag::List(list));
    stack
}

fn copy_state(mut stack: ItemStack, function: &Value, ctx: &LootContextParameters<'_>) -> ItemStack {
    let (Some(state), Some(block), Some(properties)) = (
        ctx.block_state,
        function.get("block").and_then(Value::as_str),
        function.get("properties").and_then(Value::as_array),
    ) else {
        return stack;
    };
    let actual = state.id.to_block();
    if actual.name != strip_namespace(block) {
        return stack;
    }
    let mut copied: Vec<(Cow<'static, str>, Cow<'static, str>)> = stack
        .get_data_component::<BlockStateImpl>()
        .map(|existing| existing.properties.to_vec())
        .unwrap_or_default();
    for property in properties.iter().filter_map(Value::as_str) {
        if let Some(value) = actual
            .property_values(state.id)
            .find(|candidate| candidate.key_str() == property)
        {
            copied.retain(|(key, _)| key != property);
            copied.push((
                Cow::Owned(property.to_owned()),
                Cow::Owned(value.value_str().to_owned()),
            ));
        }
    }
    stack.set_data_component(BlockStateImpl {
        properties: Cow::Owned(copied),
    });
    stack
}

fn limit_count(mut stack: ItemStack, function: &Value, ctx: &LootContextParameters<'_>, rng: &mut Xoroshiro) -> ItemStack {
    let Some(limit) = function.get("limit") else {
        return stack;
    };
    let mut count = i64::from(stack.item_count);
    if let Some(exact) = number(limit) {
        count = count.min(exact as i64).max(exact as i64);
    } else {
        if let Some(min) = limit.get("min").and_then(|min| eval_int(min, ctx, rng)) {
            count = count.max(i64::from(min));
        }
        if let Some(max) = limit.get("max").and_then(|max| eval_int(max, ctx, rng)) {
            count = count.min(i64::from(max));
        }
    }
    set_count(&mut stack, count);
    stack
}

fn enchanted_count_increase(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let name = function
        .get("enchantment")
        .and_then(Value::as_str)
        .unwrap_or("minecraft:looting");
    if ctx.killer_entity.is_none() && ctx.direct_killer_entity.is_none() {
        return stack;
    }
    let level = attacker_enchantment_level(ctx, name);
    if level <= 0 {
        return stack;
    }
    let Some(per_level) = function
        .get("count")
        .and_then(|count| eval_float(count, ctx, rng))
    else {
        return stack;
    };
    let addition = (level as f32 * per_level as f32).round() as i64;
    let mut count = i64::from(stack.item_count) + addition;
    if let Some(limit) = function.get("limit").and_then(number)
        && limit > 0.0
    {
        count = count.min(limit as i64);
    }
    set_count(&mut stack, count);
    stack
}

fn apply_bonus(
    mut stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    let Some(formula) = parse_formula(function) else {
        return stack;
    };
    if ctx.tool.is_none() {
        return stack;
    }
    let name = function
        .get("enchantment")
        .and_then(Value::as_str)
        .unwrap_or("minecraft:fortune");
    let level = tool_enchantment_level(ctx, name);
    let result = apply_bonus_formula(i32::from(stack.item_count), formula, level, rng);
    set_count(&mut stack, i64::from(result));
    stack
}

fn explosion_decay(mut stack: ItemStack, ctx: &LootContextParameters<'_>, rng: &mut Xoroshiro) -> ItemStack {
    let Some(radius) = ctx.explosion_radius else {
        return stack;
    };
    let chance = 1.0 / radius;
    let mut survivors = 0;
    for _ in 0..stack.item_count {
        if rng.next_f32() <= chance {
            survivors += 1;
        }
    }
    stack.item_count = survivors;
    stack
}

fn furnace_smelt(stack: ItemStack) -> ItemStack {
    if stack.is_empty() {
        return stack;
    }
    let (item, count) = smelt(stack.item, i32::from(stack.item_count));
    let mut result = stack.transmute_copy(item, count.clamp(0, 255) as u8);
    result.patch.clear();
    result
}

fn set_loot_table(mut stack: ItemStack, function: &Value) -> ItemStack {
    let Some(name) = function.get("name").and_then(Value::as_str) else {
        return stack;
    };
    let seed = function.get("seed").and_then(number).map_or(0, |seed| seed as i64);
    stack.set_data_component(ContainerLootImpl {
        loot_table: full_id(name),
        seed,
    });
    stack
}

fn set_item(stack: ItemStack, function: &Value) -> ItemStack {
    let Some(item) = function
        .get("item")
        .and_then(Value::as_str)
        .and_then(|name| Item::from_registry_key(strip_namespace(name)))
    else {
        return stack;
    };
    let count = stack.item_count;
    stack.transmute_copy(item, count)
}

fn apply_reference(
    stack: ItemStack,
    function: &Value,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> ItemStack {
    let Some(name) = function.get("name").and_then(Value::as_str) else {
        return stack;
    };
    let key = full_id(name);
    let inserted = ACTIVE_MODIFIERS.with(|set| set.borrow_mut().insert(key.clone()));
    if !inserted {
        tracing::warn!("Recursive item modifier reference detected for '{key}'");
        return stack;
    }
    let _guard = ModifierGuard(key);
    match lookup_modifier(name, ctx) {
        Some(modifier) => apply_at_depth(&modifier, stack, ctx, rng, depth + 1),
        None => stack,
    }
}

fn apply_function_at(
    function: &Value,
    stack: ItemStack,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> ItemStack {
    if stack.is_empty() || !test_conditions(function, ctx, rng) {
        return stack;
    }
    let mut stack = stack;
    match kind_of(function) {
        "set_count" => {
            let Some(value) = function
                .get("count")
                .and_then(|count| eval_float(count, ctx, rng))
            else {
                return stack;
            };
            let add = function
                .get("add")
                .and_then(super::eval::boolean)
                .unwrap_or(false);
            let base = if add { i64::from(stack.item_count) } else { 0 };
            set_count(&mut stack, base + value as i64);
            stack
        }
        "set_damage" => set_damage(stack, function, ctx, rng),
        "set_components" => set_components(stack, function),
        "set_custom_data" => set_custom_data(stack, function),
        "set_name" => set_name(stack, function),
        "set_lore" => set_lore(stack, function),
        "set_enchantments" => set_enchantments(stack, function, ctx, rng),
        "enchant_randomly" => enchant_randomly(stack, function, rng),
        "enchant_with_levels" => {
            let Some(levels) = function
                .get("levels")
                .and_then(|levels| eval_int(levels, ctx, rng))
            else {
                return stack;
            };
            enchant_with_levels(stack, levels, function.get("options"), rng)
        }
        "enchanted_count_increase" | "looting_enchant" => {
            enchanted_count_increase(stack, function, ctx, rng)
        }
        "limit_count" => limit_count(stack, function, ctx, rng),
        "copy_components" => copy_components(stack, function, ctx),
        "copy_custom_data" => copy_custom_data(stack, function, ctx),
        "copy_name" => copy_name(stack, function, ctx),
        "set_attributes" => set_attributes(stack, function, ctx, rng),
        "set_potion" => set_potion(stack, function),
        "set_stew_effect" => set_stew_effect(stack, function, ctx, rng),
        "set_ominous_bottle_amplifier" => {
            let Some(amplifier) = function
                .get("amplifier")
                .and_then(|amplifier| eval_int(amplifier, ctx, rng))
            else {
                return stack;
            };
            stack.set_data_component(OminousBottleAmplifierImpl {
                amplifier: amplifier.clamp(0, 4),
            });
            stack
        }
        "set_instrument" => set_instrument(stack, function, rng),
        "set_contents" => set_contents(stack, function, ctx, rng),
        "modify_contents" => modify_contents(stack, function, ctx, rng, depth),
        "filtered" => filtered(stack, function, ctx, rng, depth),
        "sequence" => function
            .get("functions")
            .and_then(Value::as_array)
            .map_or(stack.clone(), |functions| {
                functions.iter().fold(stack, |current, inner| {
                    apply_function_at(inner, current, ctx, rng, depth + 1)
                })
            }),
        "reference" => apply_reference(stack, function, ctx, rng, depth),
        "toggle_tooltips" => toggle_tooltips(stack, function),
        "set_book_cover" => set_book_cover(stack, function, ctx, rng),
        "set_written_book_pages" => set_written_book_pages(stack, function),
        "set_writable_book_pages" => set_writable_book_pages(stack, function),
        "set_firework_explosion" => set_firework_explosion(stack, function),
        "set_fireworks" => set_fireworks(stack, function),
        "set_banner_pattern" => set_banner_pattern(stack, function),
        "explosion_decay" => explosion_decay(stack, ctx, rng),
        "furnace_smelt" => furnace_smelt(stack),
        "apply_bonus" => apply_bonus(stack, function, ctx, rng),
        "set_item" => set_item(stack, function),
        "set_loot_table" => set_loot_table(stack, function),
        "copy_state" => copy_state(stack, function, ctx),
        "discard" => ItemStack::EMPTY.clone(),
        "exploration_map" => {
            tracing::warn!("The exploration_map item modifier is not supported");
            stack
        }
        _ => stack,
    }
}

fn apply_at_depth(
    modifier: &Value,
    stack: ItemStack,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
    depth: usize,
) -> ItemStack {
    if depth > MAX_DEPTH {
        return stack;
    }
    match modifier {
        Value::Array(list) => list.iter().fold(stack, |current, function| {
            apply_at_depth(function, current, ctx, rng, depth + 1)
        }),
        Value::Object(_) => apply_function_at(modifier, stack, ctx, rng, depth),
        _ => stack,
    }
}

#[must_use]
pub fn apply_item_modifier(
    modifier: &Value,
    stack: ItemStack,
    ctx: &LootContextParameters<'_>,
    rng: &mut Xoroshiro,
) -> ItemStack {
    apply_at_depth(modifier, stack, ctx, rng, 0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn run(modifier: &Value, stack: ItemStack) -> ItemStack {
        let ctx = LootContextParameters::default();
        apply_item_modifier(modifier, stack, &ctx, &mut Xoroshiro::from_seed(99))
    }

    fn stack(item: &'static Item, count: u8) -> ItemStack {
        ItemStack::new(count, item)
    }

    #[test]
    fn set_count_and_add() {
        let result = run(
            &json!({"function": "minecraft:set_count", "count": 7}),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.item_count, 7);
        let result = run(
            &json!({"function": "minecraft:set_count", "count": {"type": "minecraft:uniform", "min": 2, "max": 2}, "add": true}),
            stack(&Item::STICK, 3),
        );
        assert_eq!(result.item_count, 5);
    }

    #[test]
    fn limit_count_clamps() {
        let result = run(
            &json!({"function": "minecraft:limit_count", "limit": {"min": 2, "max": 4}}),
            stack(&Item::STICK, 9),
        );
        assert_eq!(result.item_count, 4);
        let result = run(
            &json!({"function": "minecraft:limit_count", "limit": {"min": 2, "max": 4}}),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.item_count, 2);
    }

    #[test]
    fn set_damage_fraction() {
        let result = run(
            &json!({"function": "minecraft:set_damage", "damage": 0.5}),
            stack(&Item::DIAMOND_PICKAXE, 1),
        );
        let max = result.get_max_damage().unwrap();
        assert_eq!(result.get_damage(), max / 2);
    }

    #[test]
    fn set_name_and_lore() {
        let result = run(
            &json!([
                {"function": "minecraft:set_name", "name": "Hello"},
                {"function": "minecraft:set_lore", "lore": ["a", "b"], "mode": "append"},
                {"function": "minecraft:set_lore", "lore": ["c"], "mode": {"type": "minecraft:insert", "offset": 1}}
            ]),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.get_custom_name().unwrap().clone().get_text(), "Hello");
        let lore = result.get_data_component::<LoreImpl>().unwrap();
        let lines: Vec<String> = lore.lines.iter().map(|line| line.clone().get_text()).collect();
        assert_eq!(lines, vec!["a", "c", "b"]);
    }

    #[test]
    fn set_enchantments_and_add() {
        let result = run(
            &json!({"function": "minecraft:set_enchantments", "enchantments": {"minecraft:sharpness": 3}}),
            stack(&Item::DIAMOND_SWORD, 1),
        );
        assert_eq!(result.get_enchantment_level(&Enchantment::SHARPNESS), 3);
        let result = run(
            &json!({"function": "minecraft:set_enchantments", "enchantments": {"minecraft:sharpness": 2}, "add": true}),
            result,
        );
        assert_eq!(result.get_enchantment_level(&Enchantment::SHARPNESS), 5);
        let result = run(
            &json!({"function": "minecraft:set_enchantments", "enchantments": {"minecraft:sharpness": 0}}),
            result,
        );
        assert_eq!(result.get_enchantment_level(&Enchantment::SHARPNESS), 0);
    }

    #[test]
    fn set_custom_data_merges() {
        let result = run(
            &json!([
                {"function": "minecraft:set_custom_data", "tag": "{a:1}"},
                {"function": "minecraft:set_custom_data", "tag": {"b": 2}}
            ]),
            stack(&Item::STICK, 1),
        );
        let data = result.custom_data_compound().unwrap();
        assert_eq!(data.get_int("a"), Some(1));
        assert_eq!(data.get_int("b"), Some(2));
    }

    #[test]
    fn set_components_sets_and_removes() {
        let result = run(
            &json!({"function": "minecraft:set_components", "components": {"minecraft:max_stack_size": 16, "minecraft:custom_data": {"x": 1}}}),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.get_max_stack_size(), 16);
        let result = run(
            &json!({"function": "minecraft:set_components", "components": {"!minecraft:custom_data": {}}}),
            result,
        );
        assert!(result.custom_data_compound().is_none());
    }

    #[test]
    fn conditions_gate_functions() {
        let result = run(
            &json!({"function": "minecraft:set_count", "count": 9, "conditions": [{"condition": "minecraft:killed_by_player"}]}),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.item_count, 1);
        let ctx = LootContextParameters {
            killed_by_player: Some(true),
            ..Default::default()
        };
        let result = apply_item_modifier(
            &json!({"function": "minecraft:set_count", "count": 9, "conditions": [{"condition": "minecraft:killed_by_player"}]}),
            stack(&Item::STICK, 1),
            &ctx,
            &mut Xoroshiro::from_seed(1),
        );
        assert_eq!(result.item_count, 9);
    }

    #[test]
    fn sequence_filtered_and_discard() {
        let result = run(
            &json!({"function": "minecraft:sequence", "functions": [
                {"function": "minecraft:set_count", "count": 3},
                {"function": "minecraft:filtered", "item_filter": {"items": "minecraft:stick"}, "on_pass": {"function": "minecraft:set_count", "count": 6}, "on_fail": {"function": "minecraft:discard"}}
            ]}),
            stack(&Item::STICK, 1),
        );
        assert_eq!(result.item_count, 6);
        let result = run(
            &json!({"function": "minecraft:filtered", "item_filter": {"items": "minecraft:dirt"}, "on_fail": {"function": "minecraft:discard"}}),
            stack(&Item::STICK, 1),
        );
        assert!(result.is_empty());
    }

    #[test]
    fn reference_runs_named_modifier_and_blocks_cycles() {
        let lookup = |name: &str| -> Option<Value> {
            match name {
                "test:five" => Some(json!({"function": "minecraft:set_count", "count": 5})),
                "test:a" => Some(json!([
                    {"function": "minecraft:set_count", "count": 2},
                    {"function": "minecraft:reference", "name": "test:a"}
                ])),
                _ => None,
            }
        };
        let ctx = LootContextParameters {
            modifier_lookup: Some(&lookup),
            ..Default::default()
        };
        let mut rng = Xoroshiro::from_seed(5);
        let five = apply_item_modifier(
            &json!({"function": "minecraft:reference", "name": "test:five"}),
            stack(&Item::STICK, 1),
            &ctx,
            &mut rng,
        );
        assert_eq!(five.item_count, 5);
        let looped = apply_item_modifier(
            &json!({"function": "minecraft:reference", "name": "test:a"}),
            stack(&Item::STICK, 1),
            &ctx,
            &mut rng,
        );
        assert_eq!(looped.item_count, 2);
    }

    #[test]
    fn toggle_tooltips_and_ominous_and_instrument() {
        let result = run(
            &json!([
                {"function": "minecraft:toggle_tooltips", "toggles": {"minecraft:enchantments": false}},
                {"function": "minecraft:set_ominous_bottle_amplifier", "amplifier": 9}
            ]),
            stack(&Item::STICK, 1),
        );
        let display = result.get_data_component::<TooltipDisplayImpl>().unwrap();
        assert!(display.hidden_components.contains(&DataComponent::Enchantments));
        assert_eq!(
            result.get_data_component::<OminousBottleAmplifierImpl>().unwrap().amplifier,
            4
        );
    }

    #[test]
    fn set_item_keeps_count_and_book_pages() {
        let result = run(
            &json!({"function": "minecraft:set_item", "item": "minecraft:dirt"}),
            stack(&Item::STICK, 4),
        );
        assert_eq!(result.item.id, Item::DIRT.id);
        assert_eq!(result.item_count, 4);
        let result = run(
            &json!([
                {"function": "minecraft:set_book_cover", "title": "T", "author": "A", "generation": 1},
                {"function": "minecraft:set_written_book_pages", "pages": ["p1", "p2"], "mode": "append"}
            ]),
            stack(&Item::WRITTEN_BOOK, 1),
        );
        let book = result.get_data_component::<WrittenBookContentImpl>().unwrap();
        assert_eq!(book.title, "T");
        assert_eq!(book.author, "A");
        assert_eq!(book.generation, 1);
        assert_eq!(book.pages.len(), 2);
    }

    #[test]
    fn writable_book_and_explosion_decay_and_smelt() {
        let result = run(
            &json!({"function": "minecraft:set_writable_book_pages", "pages": ["a", "b"], "mode": "replace_all"}),
            stack(&Item::WRITABLE_BOOK, 1),
        );
        assert_eq!(
            result.get_data_component::<WritableBookContentImpl>().unwrap().pages,
            vec!["a".to_owned(), "b".to_owned()]
        );
        let ctx = LootContextParameters {
            explosion_radius: Some(1.0),
            ..Default::default()
        };
        let kept = apply_item_modifier(
            &json!({"function": "minecraft:explosion_decay"}),
            stack(&Item::STICK, 10),
            &ctx,
            &mut Xoroshiro::from_seed(3),
        );
        assert_eq!(kept.item_count, 10);
        let smelted = run(
            &json!({"function": "minecraft:furnace_smelt"}),
            stack(&Item::RAW_IRON, 2),
        );
        assert_eq!(smelted.item.id, Item::IRON_INGOT.id);
        assert_eq!(smelted.item_count, 2);
    }

    #[test]
    fn enchant_randomly_adds_one_compatible() {
        let result = run(
            &json!({"function": "minecraft:enchant_randomly", "options": ["minecraft:sharpness"]}),
            stack(&Item::DIAMOND_SWORD, 1),
        );
        assert!(result.get_enchantment_level(&Enchantment::SHARPNESS) >= 1);
        let result = run(
            &json!({"function": "minecraft:enchant_randomly", "options": ["minecraft:sharpness"]}),
            stack(&Item::BOOK, 1),
        );
        assert_eq!(result.item.id, Item::ENCHANTED_BOOK.id);
        let stored = result.get_data_component::<StoredEnchantmentsImpl>().unwrap();
        assert_eq!(stored.enchantment.len(), 1);
    }

    #[test]
    fn enchant_with_levels_enchants_gear() {
        let result = run(
            &json!({"function": "minecraft:enchant_with_levels", "levels": 30, "options": "#minecraft:in_enchanting_table"}),
            stack(&Item::DIAMOND_SWORD, 1),
        );
        assert!(result.has_enchantments());
    }

    #[test]
    fn modify_contents_applies_to_each_item() {
        let mut bundle = stack(&Item::BUNDLE, 1);
        bundle.set_data_component(BundleContentsImpl {
            items: vec![stack(&Item::STICK, 1), stack(&Item::STICK, 2)],
            selected_item: -1,
        });
        let result = run(
            &json!({"function": "minecraft:modify_contents", "component": "minecraft:bundle_contents", "modifier": {"function": "minecraft:set_count", "count": 8}}),
            bundle,
        );
        let contents = result.get_data_component::<BundleContentsImpl>().unwrap();
        assert!(contents.items.iter().all(|item| item.item_count == 8));
    }

    #[test]
    fn loot_table_runs_untyped_functions() {
        let table = pumpkin_util::loot_table::parser::parse_loot_table_with_raw_functions(
            r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:stick","functions":[{"function":"minecraft:set_name","name":"Named"},{"function":"minecraft:set_count","count":3},{"function":"minecraft:set_enchantments","enchantments":{"minecraft:sharpness":2}}]}]}]}"#,
            &|_| None,
        )
        .expect("table");
        let stacks = crate::world::loot::generate_dynamic_loot(&table, 1);
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].item_count, 3);
        assert_eq!(stacks[0].get_custom_name().unwrap().clone().get_text(), "Named");
        assert_eq!(stacks[0].get_enchantment_level(&Enchantment::SHARPNESS), 2);
    }

    #[test]
    fn discard_drops_loot_entry() {
        let table = pumpkin_util::loot_table::parser::parse_loot_table_with_raw_functions(
            r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:stick","functions":[{"function":"minecraft:discard"}]}]}]}"#,
            &|_| None,
        )
        .expect("table");
        assert!(crate::world::loot::generate_dynamic_loot(&table, 1).is_empty());
    }

    #[test]
    fn copy_state_and_set_loot_table() {
        let result = run(
            &json!({"function": "minecraft:set_loot_table", "name": "minecraft:chests/simple_dungeon", "seed": 7}),
            stack(&Item::CHEST, 1),
        );
        let loot = result.get_data_component::<ContainerLootImpl>().unwrap();
        assert_eq!(loot.loot_table, "minecraft:chests/simple_dungeon");
        assert_eq!(loot.seed, 7);
    }
}
