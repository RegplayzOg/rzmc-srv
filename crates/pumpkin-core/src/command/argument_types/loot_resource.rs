use pumpkin_data::translation;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;
use serde_json::{Map, Number, Value};

use crate::command::CommandSource;
use crate::command::argument_types::FromStringReader;
use crate::command::argument_types::argument_type::{ArgumentType, JavaClientArgumentType};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::string_reader::StringReader;
use crate::command::suggestion::suggestions::{Suggestions, SuggestionsBuilder};

const ERROR_NO_SUCH_ELEMENT: CommandErrorType<2> = CommandErrorType::new(
    translation::java::ARGUMENT_RESOURCE_OR_ID_NO_SUCH_ELEMENT,
    translation::java::ARGUMENT_RESOURCE_OR_ID_NO_SUCH_ELEMENT,
);

#[derive(Clone, Debug, PartialEq)]
pub enum LootResource {
    Id(String),
    Inline(Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootResourceKind {
    Predicate,
    ItemModifier,
}

impl LootResourceKind {
    const fn registry(self) -> &'static str {
        match self {
            Self::Predicate => "minecraft:predicate",
            Self::ItemModifier => "minecraft:item_modifier",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LootResourceArgumentType(pub LootResourceKind);

#[must_use]
pub fn nbt_to_json(tag: &NbtTag) -> Value {
    match tag {
        NbtTag::Byte(value) => Value::from(*value),
        NbtTag::Short(value) => Value::from(*value),
        NbtTag::Int(value) => Value::from(*value),
        NbtTag::Long(value) => Value::from(*value),
        NbtTag::Float(value) => Number::from_f64(f64::from(*value)).map_or(Value::Null, Value::Number),
        NbtTag::Double(value) => Number::from_f64(*value).map_or(Value::Null, Value::Number),
        NbtTag::String(value) => Value::String(value.to_string()),
        NbtTag::List(values) => Value::Array(values.iter().map(nbt_to_json).collect()),
        NbtTag::Compound(compound) => {
            let mut object = Map::new();
            for (key, value) in &compound.child_tags {
                object.insert(key.to_string(), nbt_to_json(value));
            }
            Value::Object(object)
        }
        NbtTag::ByteArray(values) => Value::Array(values.iter().map(|v| Value::from(*v)).collect()),
        NbtTag::IntArray(values) => Value::Array(values.iter().map(|v| Value::from(*v)).collect()),
        NbtTag::LongArray(values) => Value::Array(values.iter().map(|v| Value::from(*v)).collect()),
        NbtTag::End => Value::Null,
    }
}

impl ArgumentType<CommandSource> for LootResourceArgumentType {
    type Item = LootResource;

    fn parse(&self, reader: &mut StringReader) -> Result<Self::Item, CommandSyntaxError> {
        if matches!(reader.peek(), Some('{' | '[')) {
            let tag = pumpkin_command::snbt::SnbtParser::parse_for_commands(reader)?;
            return Ok(LootResource::Inline(nbt_to_json(&tag)));
        }
        Ok(LootResource::Id(Identifier::from_reader(reader)?.to_string()))
    }

    fn list_suggestions(
        &self,
        context: &CommandContext,
        builder: SuggestionsBuilder,
    ) -> Suggestions {
        let manager = &context.server().datapack_manager;
        let ids = match self.0 {
            LootResourceKind::Predicate => manager.get_predicate_ids(),
            LootResourceKind::ItemModifier => manager.get_item_modifier_ids(),
        };
        builder.filter_and_suggest_iter(ids).build()
    }

    fn client_side_parser(&self) -> JavaClientArgumentType {
        match self.0 {
            LootResourceKind::Predicate => JavaClientArgumentType::LootPredicate {
                context: pumpkin_data::command_registry::context_key_set::COMMAND_PREDICATE,
            },
            LootResourceKind::ItemModifier => JavaClientArgumentType::LootModifier {
                context: pumpkin_data::command_registry::context_key_set::COMMAND_MODIFIER,
            },
        }
    }

    fn examples(&self) -> Vec<String> {
        examples!("foo", "foo:bar", "{}")
    }
}

impl LootResourceArgumentType {
    pub fn get_json(
        &self,
        context: &CommandContext,
        name: &str,
    ) -> Result<Value, CommandSyntaxError> {
        match context.get_argument::<LootResource>(name)? {
            LootResource::Inline(value) => Ok(value.clone()),
            LootResource::Id(id) => {
                let manager = &context.server().datapack_manager;
                let found = match self.0 {
                    LootResourceKind::Predicate => manager
                        .get_predicate(id)
                        .or_else(|| pumpkin_data::loot_table::get_loot_predicate(id).cloned()),
                    LootResourceKind::ItemModifier => manager.get_item_modifier(id),
                };
                found.ok_or_else(|| {
                    ERROR_NO_SUCH_ELEMENT.create_without_context(
                        TextComponent::text(id.clone()),
                        TextComponent::text(self.0.registry().to_owned()),
                    )
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ids_and_inline_snbt() {
        let argument = LootResourceArgumentType(LootResourceKind::Predicate);
        let mut reader = StringReader::new("foo:bar");
        assert_eq!(
            argument.parse(&mut reader).unwrap(),
            LootResource::Id("foo:bar".into())
        );
        let mut reader = StringReader::new("{condition:\"minecraft:random_chance\",chance:0.5d}");
        let LootResource::Inline(value) = argument.parse(&mut reader).unwrap() else {
            panic!("expected inline");
        };
        assert_eq!(value["condition"], "minecraft:random_chance");
        assert_eq!(value["chance"], 0.5);
    }
}
