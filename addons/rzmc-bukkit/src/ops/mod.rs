mod admin;
mod block;
mod board;
mod common;
mod entity;
mod inventory;
mod living;
mod nms;
mod player;
mod recipe;
mod session;
mod storage;
mod tile;
mod server;
mod world;
mod worlds;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::facade::PumpkinFacade;

pub struct Call<'a> {
    pub owner: Vec<&'a str>,
    pub method: &'a str,
    pub args: Vec<&'a str>,
}

impl<'a> Call<'a> {
    pub fn arg(&self, i: usize) -> &'a str {
        self.args.get(i).copied().unwrap_or("")
    }

    pub fn owner(&self, i: usize) -> &'a str {
        self.owner.get(i).copied().unwrap_or("")
    }
}

pub type CallHandler = fn(&PumpkinFacade, &Call) -> Option<String>;
pub type NamedHandler = fn(&PumpkinFacade, &[String]) -> Option<String>;

#[derive(Default)]
pub struct Table {
    pub calls: HashMap<&'static str, HashMap<&'static str, CallHandler>>,
    pub named: HashMap<&'static str, NamedHandler>,
}

impl Table {
    pub fn call(&mut self, kind: &'static str, method: &'static str, h: CallHandler) {
        self.calls.entry(kind).or_default().insert(method, h);
    }

    pub fn named(&mut self, name: &'static str, h: NamedHandler) {
        self.named.insert(name, h);
    }
}

pub use storage::flush as flush_plugin_data;

static TABLE: OnceLock<Table> = OnceLock::new();

fn table() -> &'static Table {
    TABLE.get_or_init(|| {
        let mut t = Table::default();
        server::register(&mut t);
        world::register(&mut t);
        block::register(&mut t);
        admin::register(&mut t);
        board::register(&mut t);
        entity::register(&mut t);
        living::register(&mut t);
        player::register(&mut t);
        crate::configure::register(&mut t);
        nms::register(&mut t);
        recipe::register(&mut t);
        tile::register(&mut t);
        inventory::register(&mut t);
        session::register(&mut t);
        storage::register(&mut t);
        worlds::register(&mut t);
        t
    })
}

fn owner_len(kind: &str, args: &[String]) -> usize {
    match kind {
        "server" => 0,
        "world" | "entity" | "offline" => 1,
        "block" => 4,
        "chunk" => 3,
        "inventory" => {
            if args.first().map(String::as_str) == Some("player") {
                2
            } else {
                1
            }
        }
        _ => 0,
    }
}

pub fn dispatch(f: &PumpkinFacade, name: &str, args: &[String]) -> Option<String> {
    let t = table();
    if let Some(kind) = name.strip_suffix(".call") {
        let n = owner_len(kind, args);
        if args.len() <= n {
            return None;
        }
        let call = Call { owner: args[..n].iter().map(String::as_str).collect(), method: &args[n], args: args[n + 1..].iter().map(String::as_str).collect() };
        let h = t.calls.get(kind)?.get(call.method)?;
        return h(f, &call);
    }
    let h = t.named.get(name)?;
    h(f, args)
}
