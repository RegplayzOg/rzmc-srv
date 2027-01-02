use std::sync::Arc;

use pumpkin_nbt::tag::NbtTag;

use crate::command::argument_builder::{
    ArgumentBuilder, LiteralArgumentBuilder, RequiredArgumentBuilder, argument, literal,
};
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::core::double::DoubleArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::identifier::IdentifierArgumentType;
use crate::command::argument_types::nbt_path::{NbtPath, NbtPathArgumentType};
use crate::command::argument_types::objective::ObjectiveArgumentType;
use crate::command::argument_types::score_holder::ScoreHolderArgumentType;
use crate::command::commands::bossbar::{BossbarIdArgumentType, handle_bossbar_error};
use crate::command::commands::data::{DataAccessor, TargetKind};
use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::{
    ResultValueTaker, ReturnValue, ReturnValueCallable,
};
use crate::command::node::{RedirectModifier, RedirectModifierResult, Redirection};
use crate::world::custom_bossbar::BossbarUpdateError;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StoreKind {
    Result,
    Success,
}

impl StoreKind {
    const fn value(self, outcome: ReturnValue) -> i32 {
        match self {
            Self::Result => outcome.result_value(),
            Self::Success => outcome.success_value() as i32,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StoreType {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl StoreType {
    const ALL: [(&'static str, Self); 6] = [
        ("byte", Self::Byte),
        ("short", Self::Short),
        ("int", Self::Int),
        ("long", Self::Long),
        ("float", Self::Float),
        ("double", Self::Double),
    ];

    #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn make(self, value: i32, scale: f64) -> NbtTag {
        let scaled = f64::from(value) * scale;
        match self {
            Self::Byte => NbtTag::Byte(scaled as i32 as i8),
            Self::Short => NbtTag::Short(scaled as i32 as i16),
            Self::Int => NbtTag::Int(scaled as i32),
            Self::Long => NbtTag::Long(scaled as i64),
            Self::Float => NbtTag::Float(scaled as f32),
            Self::Double => NbtTag::Double(scaled),
        }
    }
}

struct StoreCallback(Box<dyn Fn(ReturnValue) + Send + Sync>);

impl ReturnValueCallable for StoreCallback {
    fn call(
        &self,
        value: ReturnValue,
    ) -> Result<(), pumpkin_command::errors::command_syntax_error::CommandSyntaxError> {
        (self.0)(value);
        Ok(())
    }
}

fn with_callback(
    context: &CommandContext,
    callback: impl Fn(ReturnValue) + Send + Sync + 'static,
) -> RedirectModifierResult {
    let mut source = context.source.as_ref().clone();
    source.command_result_taker = ResultValueTaker::merge(
        &source.command_result_taker,
        &ResultValueTaker(vec![Arc::new(StoreCallback(Box::new(callback)))]),
    );
    Ok(vec![Arc::new(source)])
}

fn store_score(context: &CommandContext, kind: StoreKind) -> RedirectModifierResult {
    let holders = ScoreHolderArgumentType::get_score_holders(context, "targets")?;
    let objective = ObjectiveArgumentType::get(context, "objective")?.to_string();
    let world = context.world().clone();
    {
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ObjectiveArgumentType::objective_or_error(&scoreboard, &objective)?;
    }
    let names: Vec<String> = holders.into_iter().map(|holder| holder.name).collect();
    with_callback(context, move |outcome| {
        let value = kind.value(outcome);
        let mut scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for name in &names {
            scoreboard.set_score_value(&world, name.clone(), objective.clone(), value);
        }
    })
}

fn store_bossbar(context: &CommandContext, kind: StoreKind, max: bool) -> RedirectModifierResult {
    let id = BossbarIdArgumentType::get(context, "id")?;
    let server = context.server().clone();
    let known = server
        .bossbars
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_bossbar(&id)
        .is_some();
    if !known {
        return Err(handle_bossbar_error(
            BossbarUpdateError::InvalidResourceLocation(id),
        ));
    }
    with_callback(context, move |outcome| {
        let value = kind.value(outcome);
        let mut bossbars = server
            .bossbars
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if max {
            if value >= 1 {
                let _ = bossbars.update_max(&server, id.clone(), value);
            }
        } else {
            let _ = bossbars.update_value(&server, id.clone(), value);
        }
    })
}

fn store_data(
    context: &CommandContext,
    kind: StoreKind,
    target: TargetKind,
    prefix: &str,
    store_type: StoreType,
) -> RedirectModifierResult {
    let accessor: Arc<dyn DataAccessor> = Arc::from(target.access(context, prefix)?);
    let path = context.get_argument::<NbtPath>("path")?.clone();
    let scale = DoubleArgumentType::get(context, "scale")?;
    with_callback(context, move |outcome| {
        let tag = store_type.make(kind.value(outcome), scale);
        let Ok(data) = accessor.get_data() else {
            return;
        };
        let mut root = NbtTag::Compound(data);
        if path.set(&mut root, tag).is_err() {
            return;
        }
        if let NbtTag::Compound(compound) = root {
            let _ = accessor.set_data(&compound);
        }
    })
}

fn modifier(
    kind: StoreKind,
    apply: impl Fn(&CommandContext, StoreKind) -> RedirectModifierResult + Send + Sync + 'static,
) -> RedirectModifier {
    RedirectModifier::Custom(Arc::new(move |context: &CommandContext| {
        apply(context, kind)
    }))
}

fn data_tail(
    kind: StoreKind,
    target: TargetKind,
    prefix: &'static str,
    head: RequiredArgumentBuilder,
) -> RequiredArgumentBuilder {
    let mut path = argument("path", NbtPathArgumentType);
    for (name, store_type) in StoreType::ALL {
        path = path.then(
            literal(name).then(
                argument("scale", DoubleArgumentType::any()).redirect_with_modifier(
                    Redirection::Root,
                    modifier(kind, move |context, kind| {
                        store_data(context, kind, target, prefix, store_type)
                    }),
                ),
            ),
        );
    }
    head.then(path)
}

fn store_branch(name: &'static str, kind: StoreKind) -> LiteralArgumentBuilder {
    let score = literal("score").then(
        argument("targets", ScoreHolderArgumentType::Multiple).then(
            argument("objective", ObjectiveArgumentType).redirect_with_modifier(
                Redirection::Root,
                modifier(kind, store_score),
            ),
        ),
    );

    let storage = literal("storage").then(data_tail(
        kind,
        TargetKind::Storage,
        "target",
        argument("target", IdentifierArgumentType),
    ));

    let bossbar = literal("bossbar").then(
        argument("id", BossbarIdArgumentType)
            .then(
                literal("value").redirect_with_modifier(
                    Redirection::Root,
                    modifier(kind, |context, kind| store_bossbar(context, kind, false)),
                ),
            )
            .then(
                literal("max").redirect_with_modifier(
                    Redirection::Root,
                    modifier(kind, |context, kind| store_bossbar(context, kind, true)),
                ),
            ),
    );

    let entity = literal("entity").then(data_tail(
        kind,
        TargetKind::Entity,
        "target",
        argument("target", EntityArgumentType::Entity),
    ));

    let block = literal("block").then(data_tail(
        kind,
        TargetKind::Block,
        "targetPos",
        argument("targetPos", BlockPosArgumentType),
    ));

    literal(name)
        .then(score)
        .then(storage)
        .then(bossbar)
        .then(entity)
        .then(block)
}

pub fn store_node() -> LiteralArgumentBuilder {
    literal("store")
        .then(store_branch("result", StoreKind::Result))
        .then(store_branch("success", StoreKind::Success))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_picks_result_or_success() {
        assert_eq!(StoreKind::Result.value(ReturnValue::Success(7)), 7);
        assert_eq!(StoreKind::Result.value(ReturnValue::Failure), 0);
        assert_eq!(StoreKind::Success.value(ReturnValue::Success(7)), 1);
        assert_eq!(StoreKind::Success.value(ReturnValue::Failure), 0);
    }

    #[test]
    fn types_apply_scale_and_narrow() {
        assert_eq!(StoreType::Byte.make(3, 2.0), NbtTag::Byte(6));
        assert_eq!(StoreType::Byte.make(300, 1.0), NbtTag::Byte(44));
        assert_eq!(StoreType::Short.make(5, 0.5), NbtTag::Short(2));
        assert_eq!(StoreType::Int.make(-4, 1.0), NbtTag::Int(-4));
        assert_eq!(StoreType::Long.make(i32::MAX, 4.0), NbtTag::Long(8_589_934_588));
        assert_eq!(StoreType::Float.make(1, 0.25), NbtTag::Float(0.25));
        assert_eq!(StoreType::Double.make(3, 1.5), NbtTag::Double(4.5));
    }
}
