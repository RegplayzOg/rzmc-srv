pub mod chunk;
pub mod compat;
pub mod data;
pub mod hop;
pub mod pipeline;
pub mod rw;
pub mod text;
pub mod wire;

use std::sync::atomic::{AtomicBool, Ordering};

static VANILLA_26_3_LAYOUTS: AtomicBool = AtomicBool::new(true);

pub fn set_vanilla_26_3_layouts(on: bool) {
    VANILLA_26_3_LAYOUTS.store(on, Ordering::Relaxed);
}

pub fn vanilla_26_3_layouts() -> bool {
    VANILLA_26_3_LAYOUTS.load(Ordering::Relaxed)
}

pub use hop::{take_malformed, take_malformed_samples};
pub use data::{DATA_PRESENT, LATEST, OLDEST, Phase, supported};
pub use pipeline::{Pipeline, SERVER_PACK_VERSION, supported_protocols, version_names};

#[cfg(test)]
mod tests;

pub fn is_vanilla_entry(registry: &str, entry: &str) -> bool {
    let short = registry.strip_prefix("minecraft:").unwrap_or(registry);
    let full = if entry.contains(':') { entry.to_owned() } else { format!("minecraft:{entry}") };
    data::view(LATEST, short).is_some_and(|view| view.id(&full).is_some())
}
