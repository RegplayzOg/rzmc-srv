use std::sync::Arc;

use pumpkin_core::command::CommandSender;
use pumpkin_core::command::argument_builder::{ArgumentBuilder, argument, command};
use pumpkin_core::command::argument_types::core::string::StringArgumentType;
use pumpkin_core::command::CommandOutputBuffer;
use pumpkin_core::command::context::command_context::CommandContext;
use pumpkin_core::command::node::{CommandExecutor, CommandExecutorResult};
use pumpkin_core::command::suggestion::provider::SuggestionProvider;
use pumpkin_core::command::suggestion::suggestions::{Suggestions, SuggestionsBuilder};
use pumpkin_core::server::Server;
use rzmc_plugin_host::{CommandSpec, Sender};

use crate::runtime;

static RCON: std::sync::Mutex<Option<Arc<CommandOutputBuffer>>> = std::sync::Mutex::new(None);

pub fn rcon_capture(text: &str) -> bool {
    match RCON.lock() {
        Ok(g) => match g.as_ref() {
            Some(buf) => {
                buf.push(text.to_string());
                true
            }
            None => false,
        },
        Err(_) => false,
    }
}

const ARG: &str = "args";

struct BukkitCommand;

impl CommandExecutor for BukkitCommand {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let Some(rt) = runtime::current() else { return Ok(0) };
        let input = context.input.trim_start_matches('/').to_string();
        let (label, rest) = match input.split_once(' ') {
            Some((l, r)) => (l.to_string(), r.to_string()),
            None => (input, String::new()),
        };
        let args: Vec<String> = if rest.is_empty() { Vec::new() } else { rest.split(' ').map(str::to_string).collect() };
        let sender = match &context.source.output {
            CommandSender::Player(p) => Sender::Player(p.gameprofile.id),
            _ => Sender::Console,
        };
        let rcon = match &context.source.output {
            CommandSender::Rcon(buf) => Some(buf.clone()),
            _ => None,
        };
        if rcon.is_some()
            && let Ok(mut g) = RCON.lock()
        {
            *g = rcon.clone();
        }
        let handled = rt
            .call_blocking(move |host| {
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                host.execute_command(sender, &label, &refs)
            })
            .unwrap_or(false);
        if rcon.is_some()
            && let Ok(mut g) = RCON.lock()
        {
            *g = None;
        }
        Ok(i32::from(handled))
    }
}

impl SuggestionProvider for BukkitCommand {
    fn suggest(&self, context: &CommandContext, builder: SuggestionsBuilder) -> Suggestions {
        let Some(rt) = runtime::current() else { return builder.build() };
        let input = context.input.trim_start_matches('/').to_string();
        let (label, rest) = match input.split_once(' ') {
            Some((l, r)) => (l.to_string(), r.to_string()),
            None => (input.clone(), String::new()),
        };
        let args: Vec<String> = rest.split(' ').map(str::to_string).collect();
        let sender = match &context.source.output {
            CommandSender::Player(p) => Sender::Player(p.gameprofile.id),
            _ => Sender::Console,
        };
        let options = rt
            .call_blocking(move |host| {
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                host.tab_complete(sender, &label, &refs)
            })
            .unwrap_or_default();
        let full = builder.input.clone();
        let offset = full.rfind(' ').map_or(builder.start, |i| i + 1);
        let sub = builder.create_offset(offset);
        let typed = sub.remaining_lowercase().to_string();
        let mut out = sub;
        for o in options {
            if o.to_lowercase().starts_with(&typed) {
                out = out.suggest(o);
            }
        }
        out.build()
    }
}

fn node(label: &str, description: &str) -> pumpkin_core::command::node::detached::CommandDetachedNode {
    command(label.to_string(), description.to_string())
        .executes(BukkitCommand)
        .then(argument(ARG, StringArgumentType::GreedyPhrase).suggests(BukkitCommand).executes(BukkitCommand))
        .into()
}

fn resend(server: &Arc<Server>) {
    let dispatcher = server.command_dispatcher.load();
    for world in server.worlds.load().iter() {
        for player in world.players.load().iter() {
            pumpkin_core::command::client_suggestions::send_c_commands_packet(player, server, &dispatcher);
        }
    }
}

pub fn register(server: &Arc<Server>, spec: &CommandSpec) {
    let source = spec.plugin.clone();
    let description = spec.description.clone();
    let name = spec.name.to_ascii_lowercase();
    let aliases: Vec<String> = spec.aliases.iter().map(|a| a.to_ascii_lowercase()).collect();
    let namespaced = format!("{}:{}", spec.plugin.to_ascii_lowercase(), name);
    server.command_dispatcher.rcu(|dispatcher| {
        let mut next = (**dispatcher).clone();
        let mut main = node(&name, &description);
        main.meta.source = Some(source.clone());
        next.register_with_aliases(main, &aliases);
        let mut ns = node(&namespaced, &description);
        ns.meta.source = Some(source.clone());
        next.register(ns);
        Arc::new(next)
    });
    resend(server);
}

pub fn unregister(server: &Arc<Server>, plugin: &str) {
    server.command_dispatcher.rcu(|dispatcher| {
        let mut next = (**dispatcher).clone();
        next.deactivate_commands_from_source(plugin);
        Arc::new(next)
    });
    resend(server);
}
