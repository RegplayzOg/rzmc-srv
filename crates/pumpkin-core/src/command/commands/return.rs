use std::sync::Arc;

use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::context::command_source::{
    ResultValueTaker, ReturnValue, ReturnValueCallable,
};
use crate::command::node::{
    CommandExecutor, CommandExecutorResult, RedirectModifier, RedirectModifierResult, Redirection,
};
use crate::data::datapack::record_function_return;

const DESCRIPTION: &str = "Controls execution flow in functions and sets return values.";
const PERMISSION: &str = "minecraft:command.return";

struct ReturnValueExecutor;

impl CommandExecutor for ReturnValueExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let value = IntegerArgumentType::get(context, "value")?;
        record_function_return(ReturnValue::Success(value));
        Ok(value)
    }
}

struct ReturnFailExecutor;

impl CommandExecutor for ReturnFailExecutor {
    fn execute(&self, _context: &CommandContext) -> CommandExecutorResult {
        record_function_return(ReturnValue::Failure);
        Ok(0)
    }
}

struct ReturnRunCallback;

impl ReturnValueCallable for ReturnRunCallback {
    fn call(
        &self,
        value: ReturnValue,
    ) -> Result<(), pumpkin_command::errors::command_syntax_error::CommandSyntaxError> {
        record_function_return(value);
        Ok(())
    }
}

fn return_run_modifier(context: &CommandContext) -> RedirectModifierResult {
    let mut source = context.source.as_ref().clone();
    source.command_result_taker = ResultValueTaker::merge(
        &source.command_result_taker,
        &ResultValueTaker(vec![Arc::new(ReturnRunCallback)]),
    );
    Ok(vec![Arc::new(source)])
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("return", DESCRIPTION)
            .requires(PERMISSION)
            .then(argument("value", IntegerArgumentType::any()).executes(ReturnValueExecutor))
            .then(literal("fail").executes(ReturnFailExecutor))
            .then(literal("run").redirect_with_modifier(
                Redirection::Root,
                RedirectModifier::Custom(Arc::new(return_run_modifier)),
            )),
    );
}
