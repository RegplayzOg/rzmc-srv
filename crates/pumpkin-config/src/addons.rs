#![allow(missing_docs)]

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Default, Clone, toml_spanner::Toml)]
#[serde(default)]
#[toml(ignore_unknown_fields, recoverable)]
pub struct AddonsConfig {
    #[toml(default = Self::default().via)]
    pub via: ViaConfig,
    #[toml(default = Self::default().bukkit)]
    pub bukkit: BukkitConfig,
}

#[derive(Deserialize, Serialize, Clone, toml_spanner::Toml)]
#[serde(default)]
#[toml(ignore_unknown_fields, recoverable)]
pub struct ViaConfig {
    #[toml(default = Self::default().enabled)]
    pub enabled: bool,
}

impl Default for ViaConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Deserialize, Serialize, Clone, toml_spanner::Toml)]
#[serde(default)]
#[toml(ignore_unknown_fields, recoverable)]
pub struct BukkitConfig {
    #[toml(default = Self::default().enabled)]
    pub enabled: bool,
    #[toml(default = Self::default().nms)]
    pub nms: String,
}

impl Default for BukkitConfig {
    fn default() -> Self {
        Self { enabled: true, nms: "off".to_string() }
    }
}
