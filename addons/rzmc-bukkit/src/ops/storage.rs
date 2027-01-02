use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, PoisonError};

use pumpkin_core::data::LoadJSONConfiguration;
use pumpkin_core::data::banned_ip::BannedIpList;
use pumpkin_core::data::banned_player::BannedPlayerList;
use pumpkin_core::data::op::OperatorConfig;
use pumpkin_core::data::whitelist::WhitelistConfig;
use pumpkin_data::tag::{RegistryKey, get_latest_map, get_tag_values};
use pumpkin_nbt::compound::NbtCompound;
use uuid::Uuid;

use super::Table;
use crate::codec::ret_unit;
use crate::facade::PumpkinFacade;
use crate::names::world_name;

#[derive(Default)]
struct Pdc {
    path: PathBuf,
    entries: HashMap<String, String>,
    dirty: bool,
}

impl Pdc {
    fn open(path: PathBuf) -> Self {
        let entries = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { path, entries, dirty: false }
    }

    fn set(&mut self, scope: &str, key: &str, value: &str) {
        let id = format!("{scope}/{key}");
        if value.is_empty() || value == "{}" {
            self.dirty |= self.entries.remove(&id).is_some();
        } else if self.entries.get(&id).map(String::as_str) != Some(value) {
            self.entries.insert(id, value.to_string());
            self.dirty = true;
        }
    }

    fn get(&self, scope: &str, key: &str) -> String {
        self.entries.get(&format!("{scope}/{key}")).cloned().unwrap_or_default()
    }

    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let Ok(text) = serde_json::to_string(&self.entries) else { return };
        let temporary = self.path.with_extension("tmp");
        if std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, &self.path)).is_ok() {
            self.dirty = false;
        } else {
            tracing::warn!("Could not save plugin data to {}", self.path.display());
        }
    }
}

static PDC: LazyLock<Mutex<Option<Pdc>>> = LazyLock::new(Default::default);

fn with_pdc<R>(f: &PumpkinFacade, run: impl FnOnce(&mut Pdc) -> R) -> R {
    let mut guard = PDC.lock().unwrap_or_else(PoisonError::into_inner);
    let store = guard.get_or_insert_with(|| Pdc::open(f.server.basic_config.get_world_path().join("rzmc-pdc.json")));
    run(store)
}

pub fn flush() {
    if let Some(store) = PDC.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        store.save();
    }
}

fn reload_list(f: &PumpkinFacade, name: &str) -> Option<String> {
    fn store<T>(slot: &std::sync::RwLock<T>, value: T) {
        *slot.write().unwrap_or_else(PoisonError::into_inner) = value;
    }
    match name {
        "banned-players.json" => store(&f.server.data.banned_player_list, BannedPlayerList::load()),
        "banned-ips.json" => store(&f.server.data.banned_ip_list, BannedIpList::load()),
        "ops.json" => store(&f.server.data.operator_config, OperatorConfig::load()),
        "whitelist.json" => store(&f.server.data.whitelist_config, WhitelistConfig::load()),
        _ => {}
    }
    ret_unit()
}

fn triple(tags: Option<Vec<f64>>) -> [f64; 3] {
    match tags.as_deref() {
        Some([x, y, z]) => [*x, *y, *z],
        _ => [0.0; 3],
    }
}

fn offline_record(data: &NbtCompound, world_of: impl Fn(&str) -> String) -> String {
    let dimension = data.get_string("Dimension").unwrap_or("minecraft:overworld");
    let pos = triple(data.get_list("Pos").map(|l| l.iter().filter_map(|t| t.extract_double()).collect()));
    let rotation: Vec<f32> = data.get_list("Rotation").map(|l| l.iter().filter_map(|t| t.extract_float()).collect()).unwrap_or_default();
    let mut out = vec![
        world_of(dimension),
        pos[0].to_string(),
        pos[1].to_string(),
        pos[2].to_string(),
        rotation.first().copied().unwrap_or(0.0).to_string(),
        rotation.get(1).copied().unwrap_or(0.0).to_string(),
    ];
    let respawn = data.get_compound("respawn");
    match respawn.and_then(|r| r.get_int_array("pos").map(|p| (r, p))) {
        Some((r, p)) if p.len() == 3 => {
            out.push(world_of(r.get_string("dimension").unwrap_or("minecraft:overworld")));
            out.extend(p.iter().map(ToString::to_string));
        }
        _ => out.extend(["", "0", "0", "0"].map(String::from)),
    }
    out.join("\t")
}

fn tag_registry(name: &str) -> Option<RegistryKey> {
    Some(match name.trim_end_matches('s') {
        "block" => RegistryKey::Block,
        "item" => RegistryKey::Item,
        "entity_type" => RegistryKey::EntityType,
        "fluid" => RegistryKey::Fluid,
        "game_event" => RegistryKey::GameEvent,
        "damage_type" => RegistryKey::DamageType,
        "enchantment" => RegistryKey::Enchantment,
        "worldgen/biome" | "biome" => RegistryKey::WorldgenBiome,
        _ => return None,
    })
}

fn namespaced(name: &str) -> String {
    if name.contains(':') { name.to_string() } else { format!("minecraft:{name}") }
}

fn tag_values(registry: RegistryKey, key: &str) -> Option<String> {
    let bare = key.strip_prefix("minecraft:").unwrap_or(key);
    let names = get_tag_values(registry, key).or_else(|| get_tag_values(registry, bare))?;
    Some(names.iter().map(namespaced).collect::<Vec<_>>().join(","))
}

pub fn register(t: &mut Table) {
    t.named("pdc.get", |f, a| {
        let (scope, key) = (a.first()?, a.get(1)?);
        Some(with_pdc(f, |p| p.get(scope, key)))
    });
    t.named("pdc.set", |f, a| {
        let (scope, key, value) = (a.first()?, a.get(1)?, a.get(2)?);
        with_pdc(f, |p| p.set(scope, key, value));
        ret_unit()
    });
    t.named("list.reload", |f, a| reload_list(f, a.first()?));
    t.named("offline.data", |f, a| {
        let id = Uuid::parse_str(a.first()?).ok()?;
        let data = f.server.player_data_storage.load_data(&id).ok()??;
        let worlds = f.server.worlds.load();
        Some(offline_record(&data, |dimension| {
            worlds.iter().find(|w| w.dimension.minecraft_name == dimension).or_else(|| worlds.first()).map_or_else(String::new, |w| world_name(&w))
        }))
    });
    t.named("tag.values", |_, a| tag_values(tag_registry(a.first()?)?, a.get(1)?));
    t.named("tag.list", |_, a| {
        let registry = tag_registry(a.first()?)?;
        Some(get_latest_map(registry).keys().map(|k| namespaced(k)).collect::<Vec<_>>().join(","))
    });
}

#[cfg(test)]
mod tests {
    use super::{Pdc, namespaced, tag_registry};

    #[test]
    fn plugin_data_persists_and_removes_empty_containers() {
        let path = std::env::temp_dir().join(format!("rzmc-pdc-test-{}.json", std::process::id()));
        let mut store = Pdc::open(path.clone());
        store.set("entity", "a", "{x:1}");
        store.save();
        let mut reopened = Pdc::open(path.clone());
        assert_eq!(reopened.get("entity", "a"), "{x:1}");
        reopened.set("entity", "a", "{}");
        reopened.save();
        assert_eq!(Pdc::open(path.clone()).get("entity", "a"), "");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tag_names_map_to_registries() {
        assert!(tag_registry("blocks").is_some());
        assert!(tag_registry("entity_types").is_some());
        assert!(tag_registry("nope").is_none());
        assert_eq!(namespaced("stone"), "minecraft:stone");
        assert_eq!(namespaced("a:b"), "a:b");
    }
}
