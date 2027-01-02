use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

use pumpkin_util::version::JavaMinecraftVersion;
use rzmc_protocol::PacketTranslator;

pub trait JavaTranslatorProvider: Send + Sync {
    fn versions(&self) -> Vec<JavaMinecraftVersion>;
    fn create(&self, protocol: i32) -> Option<Box<dyn PacketTranslator>>;
    fn strips_registry_entry(&self, registry_id: &str, entry_id: &str) -> bool;
}

#[derive(Default)]
pub struct JavaTranslators {
    providers: RwLock<BTreeMap<String, Arc<dyn JavaTranslatorProvider>>>,
}

impl JavaTranslators {
    pub(crate) fn register(&self, name: &str, provider: Arc<dyn JavaTranslatorProvider>) {
        self.providers
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_string(), provider);
    }

    pub(crate) fn unregister(&self, name: &str) -> bool {
        self.providers
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(name)
            .is_some()
    }

    #[must_use]
    pub fn create(&self, protocol: i32) -> Option<Box<dyn PacketTranslator>> {
        self.providers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .find_map(|provider| provider.create(protocol))
    }

    #[must_use]
    pub fn strips_registry_entry(&self, registry_id: &str, entry_id: &str) -> bool {
        self.providers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .any(|provider| provider.strips_registry_entry(registry_id, entry_id))
    }
}
