#![allow(missing_docs)]

use std::net::{Ipv4Addr, SocketAddr};

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, toml_spanner::Toml)]
#[serde(default)]
#[toml(ignore_unknown_fields, recoverable)]
pub struct RconConfig {
    #[toml(default = Self::default().enabled)]
    pub enabled: bool,
    #[toml(default = Self::default().address, with = toml_spanner::helper::parse_string)]
    pub address: SocketAddr,
    #[toml(default = Self::default().password)]
    pub password: String,
    #[toml(default = Self::default().max_connections)]
    pub max_connections: usize,
}

impl Default for RconConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            address: SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), 25575),
            password: String::new(),
            max_connections: 16,
        }
    }
}
