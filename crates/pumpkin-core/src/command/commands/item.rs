use pumpkin_data::command_registry::context_key_set;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_util::math::position::BlockPos;
use std::sync::Arc;
use crate::entity::EntityBase;
use crate::world::World;
use pumpkin_inventory::Inventory;
use pumpkin_inventory::screen_handler::InventoryPlayer;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::java::client::play::CSetContainerSlot;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::hover::HoverEvent;

use crate::command::argument_builder::{
    ArgumentBuilder, RequiredArgumentBuilder, argument, command, literal,
};
use crate::command::argument_types::argument_type::JavaClientArgumentType;
use crate::command::argument_types::client_parsed::ClientParsed;
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::item::ItemStackArgumentType;
use crate::command::argument_types::loot_resource::{LootResourceArgumentType, LootResourceKind};
use crate::command::argument_types::slot::SlotArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};

const DESCRIPTION: &str = "Modifies items in block or entity inventories.";
const PERMISSION: &str = "minecraft:command.item";

const ERROR_NOT_CONTAINER: CommandErrorType<3> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
);

const ERROR_NO_SUCH_SLOT: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
);

pub(super) fn entity_slot_stack(
    entity: &Arc<dyn EntityBase>,
    mojang_slot: usize,
) -> Option<ItemStack> {
    if let Some(player) = entity.get_player() {
        if (200..=226).contains(&mojang_slot) {
            let ender_slot = mojang_slot - 200;
            return (ender_slot < player.ender_chest_inventory.size())
                .then(|| player.ender_chest_inventory.get_stack(ender_slot));
        }
        let inventory = player.inventory();
        let mapped = match mojang_slot {
            98 => inventory.get_selected_slot() as usize,
            99 => 40,
            100 => 36,
            101 => 37,
            102 => 38,
            103 => 39,
            slot if slot <= 35 => slot,
            _ => return None,
        };
        return (mapped < inventory.size()).then(|| inventory.get_stack(mapped));
    }
    let living = entity.get_living_entity()?;
    let equipment_slot = match mojang_slot {
        98 => EquipmentSlot::MAIN_HAND,
        99 => EquipmentSlot::OFF_HAND,
        100 => EquipmentSlot::FEET,
        101 => EquipmentSlot::LEGS,
        102 => EquipmentSlot::CHEST,
        103 => EquipmentSlot::HEAD,
        105 => EquipmentSlot::BODY,
        106 => EquipmentSlot::SADDLE,
        _ => return None,
    };
    let stack = living
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&equipment_slot);
    Some(stack)
}

pub(super) fn block_slot_stack(
    world: &World,
    pos: &BlockPos,
    mojang_slot: usize,
) -> Option<ItemStack> {
    let inventory = world.get_block_entity(pos)?.get_inventory()?;
    (mojang_slot < inventory.size()).then(|| inventory.get_stack(mojang_slot))
}

struct BlockReplaceExecutor {
    has_count: bool,
}

impl CommandExecutor for BlockReplaceExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let world = context.source.world();
        let pos = BlockPosArgumentType::get_loaded_block_pos(context, "target")?;
        let slot = SlotArgumentType::get(context, "slots")?;
        let parsed_stack = ItemStackArgumentType::get(context, "item")?;
        let item = parsed_stack.item;
        let count = if self.has_count {
            IntegerArgumentType::get(context, "count")?
        } else {
            1
        };

        let block_entity = world.get_block_entity(&pos).ok_or_else(|| {
            ERROR_NOT_CONTAINER.create_without_context(
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string()),
            )
        })?;

        let inventory = block_entity.get_inventory().ok_or_else(|| {
            ERROR_NOT_CONTAINER.create_without_context(
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string()),
            )
        })?;

        if slot >= inventory.size() {
            return Err(
                ERROR_NO_SUCH_SLOT.create_without_context(TextComponent::text(slot.to_string()))
            );
        }

        let mut item_stack = parsed_stack.clone();
        item_stack.item_count = count as u8;
        inventory.set_stack(slot, item_stack);

        let item_name = item.registry_key;
        let msg = TextComponent::translate_cross(
            translation::java::COMMANDS_ITEM_BLOCK_REPLACE_SUCCESS_KNOWN_ITEM,
            translation::java::COMMANDS_ITEM_BLOCK_REPLACE_SUCCESS_KNOWN_ITEM,
            [
                TextComponent::text("1"),
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string()),
                TextComponent::text("[")
                    .add_child(parsed_stack.translated_name())
                    .add_child(TextComponent::text("]"))
                    .hover_event(HoverEvent::ShowItem {
                        id: item_name.to_string().into(),
                        count: Some(count),
                        components: None,
                    }),
            ],
        );
        context.source.send_feedback(msg, true);

        Ok(1)
    }
}

struct EntityReplaceExecutor {
    has_count: bool,
}

impl CommandExecutor for EntityReplaceExecutor {
    #[expect(clippy::too_many_lines)]
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_entities(context, "target")?;
        let mojang_slot = SlotArgumentType::get(context, "slots")?;
        let parsed_stack = ItemStackArgumentType::get(context, "item")?;
        let item = parsed_stack.item;
        let count = if self.has_count {
            IntegerArgumentType::get(context, "count")?
        } else {
            1
        };

        let mut modified_count = 0;
        let mut item_stack = parsed_stack.clone();
        item_stack.item_count = count as u8;

        for target in &targets {
            if let Some(player) = target.get_player() {
                if let Some(player_arc) = player.world().get_player_by_uuid(player.gameprofile.id) {
                    if (200..=226).contains(&mojang_slot) {
                        let ender_slot = mojang_slot - 200;
                        if ender_slot < player.ender_chest_inventory.size() {
                            player_arc
                                .ender_chest_inventory
                                .set_stack(ender_slot, item_stack.clone());
                            modified_count += 1;
                        }
                    } else {
                        let inventory = player.inventory();
                        let mapped_slot = if mojang_slot == 98 {
                            Some(inventory.get_selected_slot() as usize)
                        } else if mojang_slot == 99 {
                            Some(40)
                        } else if mojang_slot == 100 {
                            Some(36)
                        } else if mojang_slot == 101 {
                            Some(37)
                        } else if mojang_slot == 102 {
                            Some(38)
                        } else if mojang_slot == 103 {
                            Some(39)
                        } else if mojang_slot <= 35 {
                            Some(mojang_slot)
                        } else {
                            None
                        };

                        if let Some(slot) = mapped_slot
                            && slot < inventory.size()
                        {
                            player_arc.inventory().set_stack(slot, item_stack.clone());

                            let stack_serializer = ItemStackSerializer::from(item_stack.clone());
                            let packet =
                                CSetContainerSlot::new(0, 0, slot as i16, &stack_serializer);
                            player_arc.enqueue_slot_packet(&packet, None, 0);

                            let eq_slot = if slot == 36 {
                                Some(EquipmentSlot::FEET)
                            } else if slot == 37 {
                                Some(EquipmentSlot::LEGS)
                            } else if slot == 38 {
                                Some(EquipmentSlot::CHEST)
                            } else if slot == 39 {
                                Some(EquipmentSlot::HEAD)
                            } else if slot == 40 {
                                Some(EquipmentSlot::OFF_HAND)
                            } else if slot == inventory.get_selected_slot() as usize {
                                Some(EquipmentSlot::MAIN_HAND)
                            } else {
                                None
                            };

                            if let Some(eq) = eq_slot {
                                player
                                    .living_entity
                                    .send_equipment_changes(&[(eq, item_stack.clone())]);
                            }

                            modified_count += 1;
                        }
                    }
                }
            } else if let Some(living) = target.get_living_entity() {
                let mapped_eq = if mojang_slot == 98 {
                    Some(EquipmentSlot::MAIN_HAND)
                } else if mojang_slot == 99 {
                    Some(EquipmentSlot::OFF_HAND)
                } else if mojang_slot == 100 {
                    Some(EquipmentSlot::FEET)
                } else if mojang_slot == 101 {
                    Some(EquipmentSlot::LEGS)
                } else if mojang_slot == 102 {
                    Some(EquipmentSlot::CHEST)
                } else if mojang_slot == 103 {
                    Some(EquipmentSlot::HEAD)
                } else if mojang_slot == 105 {
                    Some(EquipmentSlot::BODY)
                } else if mojang_slot == 106 {
                    Some(EquipmentSlot::SADDLE)
                } else {
                    None
                };

                if let Some(eq) = mapped_eq {
                    living
                        .entity_equipment
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .put(&eq, item_stack.clone());
                    living.send_equipment_changes(&[(eq, item_stack.clone())]);
                    modified_count += 1;
                } else if target
                    .get_mob()
                    .is_some_and(|mob| mob.set_inventory_slot(mojang_slot, item_stack.clone()))
                {
                    modified_count += 1;
                }
            }
        }

        if modified_count == 0 {
            return Err(ERROR_NO_SUCH_SLOT
                .create_without_context(TextComponent::text(mojang_slot.to_string())));
        }

        let item_name = item.registry_key;
        let msg = if targets.len() == 1 {
            TextComponent::translate_cross(
                translation::java::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_SINGLE_KNOWN_ITEM,
                translation::java::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_SINGLE_KNOWN_ITEM,
                [
                    TextComponent::text("1"),
                    targets[0].as_ref().get_display_name(),
                    TextComponent::text("[")
                        .add_child(parsed_stack.translated_name())
                        .add_child(TextComponent::text("]"))
                        .hover_event(HoverEvent::ShowItem {
                            id: item_name.to_string().into(),
                            count: Some(count),
                            components: None,
                        }),
                ],
            )
        } else {
            TextComponent::translate_cross(
                translation::java::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_MULTIPLE_KNOWN_ITEM,
                translation::java::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_MULTIPLE_KNOWN_ITEM,
                [
                    TextComponent::text(modified_count.to_string()),
                    TextComponent::text("[")
                        .add_child(parsed_stack.translated_name())
                        .add_child(TextComponent::text("]"))
                        .hover_event(HoverEvent::ShowItem {
                            id: item_name.to_string().into(),
                            count: Some(count),
                            components: None,
                        }),
                ],
            )
        };
        context.source.send_feedback(msg, true);

        Ok(modified_count)
    }
}

fn set_entity_slot(entity: &Arc<dyn EntityBase>, mojang_slot: usize, stack: ItemStack) -> bool {
    if let Some(player) = entity.get_player() {
        let Some(player_arc) = player.world().get_player_by_uuid(player.gameprofile.id) else {
            return false;
        };
        if (200..=226).contains(&mojang_slot) {
            let ender_slot = mojang_slot - 200;
            if ender_slot >= player.ender_chest_inventory.size() {
                return false;
            }
            player_arc.ender_chest_inventory.set_stack(ender_slot, stack);
            return true;
        }
        let inventory = player.inventory();
        let selected = inventory.get_selected_slot() as usize;
        let mapped = match mojang_slot {
            98 => Some(selected),
            99 => Some(40),
            100 => Some(36),
            101 => Some(37),
            102 => Some(38),
            103 => Some(39),
            slot if slot <= 35 => Some(slot),
            _ => None,
        };
        let Some(slot) = mapped.filter(|slot| *slot < inventory.size()) else {
            return false;
        };
        player_arc.inventory().set_stack(slot, stack.clone());
        let serializer = ItemStackSerializer::from(stack.clone());
        let packet = CSetContainerSlot::new(0, 0, slot as i16, &serializer);
        player_arc.enqueue_slot_packet(&packet, None, 0);
        let equipment = match slot {
            36 => Some(EquipmentSlot::FEET),
            37 => Some(EquipmentSlot::LEGS),
            38 => Some(EquipmentSlot::CHEST),
            39 => Some(EquipmentSlot::HEAD),
            40 => Some(EquipmentSlot::OFF_HAND),
            slot if slot == selected => Some(EquipmentSlot::MAIN_HAND),
            _ => None,
        };
        if let Some(equipment) = equipment {
            player
                .living_entity
                .send_equipment_changes(&[(equipment, stack)]);
        }
        return true;
    }
    let Some(living) = entity.get_living_entity() else {
        return false;
    };
    let equipment = match mojang_slot {
        98 => EquipmentSlot::MAIN_HAND,
        99 => EquipmentSlot::OFF_HAND,
        100 => EquipmentSlot::FEET,
        101 => EquipmentSlot::LEGS,
        102 => EquipmentSlot::CHEST,
        103 => EquipmentSlot::HEAD,
        105 => EquipmentSlot::BODY,
        106 => EquipmentSlot::SADDLE,
        _ => return false,
    };
    living
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .put(&equipment, stack.clone());
    living.send_equipment_changes(&[(equipment, stack)]);
    true
}

fn modified_stack(
    modifier: &serde_json::Value,
    stack: ItemStack,
    ctx: &crate::world::loot::LootContextParameters<'_>,
) -> ItemStack {
    use pumpkin_util::random::xoroshiro128::Xoroshiro;
    let mut result = crate::world::loot::apply_item_modifier(
        modifier,
        stack,
        ctx,
        &mut Xoroshiro::from_seed(rand::random()),
    );
    let max = result.get_max_stack_size();
    if result.item_count > max {
        result.item_count = max;
    }
    result
}

struct BlockModifyExecutor;

impl CommandExecutor for BlockModifyExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let world = context.source.world();
        let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;
        let slot = SlotArgumentType::get(context, "slots")?;
        let modifier = LootResourceArgumentType(LootResourceKind::ItemModifier)
            .get_json(context, "modifier")?;
        let inventory = world
            .get_block_entity(&pos)
            .and_then(|entity| entity.get_inventory())
            .ok_or_else(|| {
                ERROR_NOT_CONTAINER.create_without_context(
                    TextComponent::text(pos.0.x.to_string()),
                    TextComponent::text(pos.0.y.to_string()),
                    TextComponent::text(pos.0.z.to_string()),
                )
            })?;
        if slot >= inventory.size() {
            return Err(
                ERROR_NO_SUCH_SLOT.create_without_context(TextComponent::text(slot.to_string()))
            );
        }
        let ctx = crate::world::loot::LootContextParameters {
            world: Some(world),
            position: Some(pumpkin_util::math::vector3::Vector3::new(
                f64::from(pos.0.x) + 0.5,
                f64::from(pos.0.y) + 0.5,
                f64::from(pos.0.z) + 0.5,
            )),
            world_time: world
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .time_of_day as u64,
            ..Default::default()
        };
        let result = modified_stack(&modifier, inventory.get_stack(slot), &ctx);
        inventory.set_stack(slot, result);
        context.source.send_feedback(
            TextComponent::translate_cross(
                translation::java::COMMANDS_ITEM_BLOCK_MODIFY_SUCCESS,
                translation::java::COMMANDS_ITEM_BLOCK_MODIFY_SUCCESS,
                [
                    TextComponent::text("1"),
                    TextComponent::text(pos.0.x.to_string()),
                    TextComponent::text(pos.0.y.to_string()),
                    TextComponent::text(pos.0.z.to_string()),
                ],
            ),
            true,
        );
        Ok(1)
    }
}

struct EntityModifyExecutor;

impl CommandExecutor for EntityModifyExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let targets = EntityArgumentType::get_entities(context, "target")?;
        let slot = SlotArgumentType::get(context, "slots")?;
        let modifier = LootResourceArgumentType(LootResourceKind::ItemModifier)
            .get_json(context, "modifier")?;
        let mut modified = 0;
        let mut last = None;
        for target in &targets {
            let Some(stack) = entity_slot_stack(target, slot) else {
                continue;
            };
            let position = target.get_entity().pos.load();
            let world = target.get_entity().world.load_full();
            let ctx = crate::world::loot::LootContextParameters {
                world: Some(&world),
                this_entity: Some(target.as_ref()),
                position: Some(position),
                world_time: world
                    .level_time
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .time_of_day as u64,
                ..Default::default()
            };
            let result = modified_stack(&modifier, stack, &ctx);
            if set_entity_slot(target, slot, result) {
                modified += 1;
                last = Some(target.clone());
            }
        }
        if modified == 0 {
            return Err(
                ERROR_NO_SUCH_SLOT.create_without_context(TextComponent::text(slot.to_string()))
            );
        }
        let message = match (modified, last) {
            (1, Some(target)) => TextComponent::translate_cross(
                translation::java::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_SINGLE,
                translation::java::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_SINGLE,
                [TextComponent::text("1"), target.as_ref().get_display_name()],
            ),
            _ => TextComponent::translate_cross(
                translation::java::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_MULTIPLE,
                translation::java::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_MULTIPLE,
                [TextComponent::text(modified.to_string())],
            ),
        };
        context.source.send_feedback(message, true);
        Ok(modified)
    }
}

fn modifier_node() -> RequiredArgumentBuilder {
    argument(
        "modifier",
        LootResourceArgumentType(LootResourceKind::ItemModifier),
    )
}

fn block_item_node() -> RequiredArgumentBuilder {
    argument("item", ItemStackArgumentType)
        .executes(BlockReplaceExecutor { has_count: false })
        .then(
            argument("count", IntegerArgumentType::new(1, 99))
                .executes(BlockReplaceExecutor { has_count: true }),
        )
}

fn entity_item_node() -> RequiredArgumentBuilder {
    argument("item", ItemStackArgumentType)
        .executes(EntityReplaceExecutor { has_count: false })
        .then(
            argument("count", IntegerArgumentType::new(1, 99))
                .executes(EntityReplaceExecutor { has_count: true }),
        )
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let block_node = literal("block").then(
        argument("target", BlockPosArgumentType).then(
            argument(
                "slots",
                ClientParsed::new(
                    SlotArgumentType,
                    JavaClientArgumentType::SlotSource {
                        context: context_key_set::COMMAND_SLOT_SOURCE,
                    },
                ),
            )
            .then(literal("with").then(block_item_node())),
        ),
    );

    let entity_node = literal("entity").then(
        argument("target", EntityArgumentType::Entities).then(
            argument(
                "slots",
                ClientParsed::new(
                    SlotArgumentType,
                    JavaClientArgumentType::SlotSource {
                        context: context_key_set::COMMAND_SLOT_SOURCE,
                    },
                ),
            )
            .then(literal("with").then(entity_item_node())),
        ),
    );

    let slot_argument = || {
        argument(
            "slots",
            ClientParsed::new(
                SlotArgumentType,
                JavaClientArgumentType::SlotSource {
                    context: pumpkin_data::command_registry::context_key_set::COMMAND_SLOT_SOURCE,
                },
            ),
        )
    };
    let modify_block = literal("block").then(
        argument("pos", BlockPosArgumentType)
            .then(slot_argument().then(modifier_node().executes(BlockModifyExecutor))),
    );
    let modify_entity = literal("entity").then(
        argument("target", EntityArgumentType::Entities)
            .then(slot_argument().then(modifier_node().executes(EntityModifyExecutor))),
    );

    dispatcher.register(
        command("item", DESCRIPTION)
            .requires(PERMISSION)
            .then(literal("replace").then(block_node).then(entity_node))
            .then(literal("modify").then(modify_block).then(modify_entity)),
    );
}
