use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::function::FunctionArgumentType;
use crate::command::argument_types::nbt::NbtCompoundArgumentType;
use crate::command::argument_types::nbt_path::{NbtPath, NbtPathArgumentType};
use crate::command::commands::data::{TargetKind, get_single_tag, make_target_arg};
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::{CommandErrorType, LiteralCommandErrorType};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::{FunctionRunError, is_nested_function_call};

const DESCRIPTION: &str = "Runs commands found in the corresponding function files.";
const PERMISSION: &str = "minecraft:command.function";

pub(super) static ERROR_UNKNOWN_FUNCTION: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
);

pub(super) static ERROR_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of nested function calls reached");

pub(super) static ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of commands in a function chain reached");

pub(super) static ERROR_EXPECTED_COMPOUND: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Function arguments must be a compound tag");

struct FunctionSuggestionProvider;

impl SuggestionProvider for FunctionSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let server = context.server();
        let function_names = server.datapack_manager.get_function_names();
        for name in function_names {
            builder = builder.suggest(name);
        }
        builder.build()
    }
}

#[derive(Clone, Copy)]
enum ArgumentSource {
    None,
    Inline,
    Data(TargetKind, bool),
}

struct FunctionExecutor(ArgumentSource);

impl FunctionExecutor {
    fn arguments(&self, context: &CommandContext) -> Result<Option<NbtCompound>, CommandSyntaxError> {
        match self.0 {
            ArgumentSource::None => Ok(None),
            ArgumentSource::Inline => Ok(Some(
                NbtCompoundArgumentType::get(context, "arguments")?.clone(),
            )),
            ArgumentSource::Data(kind, has_path) => {
                let accessor = kind.access(context, "target")?;
                if has_path {
                    let path = context.get_argument::<NbtPath>("path")?;
                    match get_single_tag(path, accessor.as_ref())? {
                        NbtTag::Compound(compound) => Ok(Some(compound)),
                        _ => Err(ERROR_EXPECTED_COMPOUND.create_without_context()),
                    }
                } else {
                    Ok(Some(accessor.get_data()?))
                }
            }
        }
    }
}

impl CommandExecutor for FunctionExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = FunctionArgumentType::get(context, "name")?;
        let server = context.server();
        let arguments = self.arguments(context)?;

        let run =
            match server.datapack_manager.execute_function_with_arguments(
                server,
                &context.source,
                name_str,
                arguments.as_ref(),
            ) {
                Ok(run) => run,
                Err(FunctionRunError::ChainLimitExceeded) => {
                    return Err(ERROR_CHAIN_LIMIT_EXCEEDED.create_without_context());
                }
                Err(FunctionRunError::CommandChainLimitExceeded) => {
                    return Err(ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED.create_without_context());
                }
                Err(FunctionRunError::Unknown(_)) => {
                    return Err(ERROR_UNKNOWN_FUNCTION
                        .create_without_context(TextComponent::text(name_str.to_string())));
                }
            };

        // Only the outermost call reports a result, or unwinding prints one line per level.
        if !is_nested_function_call() {
            let function_ids = name_str
                .strip_prefix('#')
                .and_then(|tag| server.datapack_manager.get_function_tag_values(tag))
                .filter(|ids| ids.len() != 1);
            let message = if let Some(ids) = function_ids {
                TextComponent::translate_cross(
                    translation::java::COMMANDS_FUNCTION_SCHEDULED_MULTIPLE,
                    translation::java::COMMANDS_FUNCTION_SCHEDULED_MULTIPLE,
                    [TextComponent::text(ids.join(", "))],
                )
            } else {
                let id = name_str
                    .strip_prefix('#')
                    .and_then(|tag| server.datapack_manager.get_function_tag_values(tag))
                    .and_then(|ids| ids.into_iter().next())
                    .unwrap_or_else(|| name_str.to_string());
                TextComponent::translate_cross(
                    translation::java::COMMANDS_FUNCTION_SCHEDULED_SINGLE,
                    translation::java::COMMANDS_FUNCTION_SCHEDULED_SINGLE,
                    [TextComponent::text(id)],
                )
            };
            context.source.send_feedback(message, true);
        }

        Ok(if run.returned {
            run.result
        } else {
            0
        })
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let mut with_node = literal("with");
    for (kind, name) in [
        (TargetKind::Entity, "entity"),
        (TargetKind::Block, "block"),
        (TargetKind::Storage, "storage"),
    ] {
        with_node = with_node.then(
            literal(name).then(
                make_target_arg(kind, "target")
                    .executes(FunctionExecutor(ArgumentSource::Data(kind, false)))
                    .then(
                        argument("path", NbtPathArgumentType)
                            .executes(FunctionExecutor(ArgumentSource::Data(kind, true))),
                    ),
            ),
        );
    }

    dispatcher.register(
        command("function", DESCRIPTION).requires(PERMISSION).then(
            argument("name", FunctionArgumentType)
                .suggests(FunctionSuggestionProvider)
                .executes(FunctionExecutor(ArgumentSource::None))
                .then(
                    argument("arguments", NbtCompoundArgumentType)
                        .executes(FunctionExecutor(ArgumentSource::Inline)),
                )
                .then(with_node),
        ),
    );
}
