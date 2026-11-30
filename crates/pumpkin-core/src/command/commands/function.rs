use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command};
use crate::command::argument_types::function::FunctionArgumentType;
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

struct FunctionExecutor;

impl CommandExecutor for FunctionExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = FunctionArgumentType::get(context, "name")?;
        let server = context.server();

        let run =
            match server
                .datapack_manager
                .execute_function_with_result(server, &context.source, name_str)
            {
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

    dispatcher.register(
        command("function", DESCRIPTION).requires(PERMISSION).then(
            argument("name", FunctionArgumentType)
                .suggests(FunctionSuggestionProvider)
                .executes(FunctionExecutor),
        ),
    );
}
