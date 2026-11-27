pub mod access;
pub mod codec;
pub mod component;
pub mod comps;
pub mod hash;
pub mod hashed;
mod custom;
mod disk;
mod jorder;
pub mod reg;
pub mod schema;
pub mod snbt;
pub mod snbt_out;
pub mod text;
mod textnorm;
mod typed;
mod typed2;
mod network;
mod patch;
mod stack;

pub mod defaults;

pub use network::{decode_patch, encode_patch};

pub fn profile_wire(tag: &Tag) -> Option<Vec<u8>> {
    let normalized = typed2::norm_profile(tag).ok()?;
    let mut out = Vec::new();
    typed2::net_write_profile(&normalized, &mut out).ok()?;
    Some(out)
}

pub use patch::{ComponentPatch, PatchEntry};
pub use stack::{ComponentId, ItemId, ItemStack, AIR};
pub use washi_nbt::Tag;
