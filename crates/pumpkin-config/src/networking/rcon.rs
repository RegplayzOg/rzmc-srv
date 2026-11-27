#![allow(missing_docs)]

use std::net::{Ipv4Addr, SocketAddr};

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct RconConfig {
    pub enabled: bool,
    pub address: SocketAddr,
    pub password: String,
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
