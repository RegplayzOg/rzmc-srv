use bytes::Bytes;
use pumpkin_macros::Event;
use std::sync::Arc;

use crate::net::java::configuration::ConfigurationConnection;

#[derive(Event, Clone)]
pub struct PlayerConfigureEvent {
    pub connection: Arc<ConfigurationConnection>,
}

#[derive(Event, Clone)]
pub struct PlayerConfigureClickEvent {
    pub connection: Arc<ConfigurationConnection>,
    pub id: String,
    pub payload: Option<Bytes>,
}

#[derive(Event, Clone)]
pub struct PlayerConfigureCloseEvent {
    pub connection: Arc<ConfigurationConnection>,
}
