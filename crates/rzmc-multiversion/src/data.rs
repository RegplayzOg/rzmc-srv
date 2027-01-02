use std::collections::HashMap;
use std::sync::OnceLock;

pub struct VersionData {
    pub protocol: i32,
    pub packets: &'static [&'static [&'static str]; 10],
    pub registries: &'static [(&'static str, &'static [&'static str])],
    pub synced: &'static [(&'static str, &'static [&'static str])],
    pub blocks: &'static [(
        &'static str,
        u32,
        u32,
        &'static [(&'static str, &'static [&'static str])],
        u32,
    )],
    pub serializers: &'static [&'static str],
    pub tags: &'static [(
        &'static str,
        &'static [(&'static str, &'static [&'static str])],
    )],
    pub entities: &'static [(
        &'static str,
        &'static [(&'static str, u8, &'static str)],
        &'static [&'static str],
    )],
}

include!(concat!(env!("OUT_DIR"), "/tables.rs"));

pub const LATEST: i32 = 779;
pub const OLDEST: i32 = 766;
pub const PROTOCOLS: [i32; 13] = [
    OLDEST, 767, 768, 769, 770, 771, 772, 773, 774, 775, 776, 777, LATEST,
];

pub fn supported(protocol: i32) -> bool {
    PROTOCOLS.contains(&protocol)
}

pub fn version(protocol: i32) -> Option<&'static VersionData> {
    VERSION_DATA.iter().find(|v| v.protocol == protocol)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Handshake = 0,
    Status = 1,
    Login = 2,
    Configuration = 3,
    Play = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Clientbound = 0,
    Serverbound = 1,
}

pub fn packet_name(protocol: i32, phase: Phase, dir: Dir, id: i32) -> Option<&'static str> {
    let v = version(protocol)?;
    let table = v.packets[phase as usize * 2 + dir as usize];
    let n = *table.get(usize::try_from(id).ok()?)?;
    if n.is_empty() { None } else { Some(n) }
}

pub fn packet_id(protocol: i32, phase: Phase, dir: Dir, name: &str) -> Option<i32> {
    let v = version(protocol)?;
    v.packets[phase as usize * 2 + dir as usize]
        .iter()
        .position(|n| *n == name)
        .map(|i| i as i32)
}

pub struct RegView {
    pub names: Vec<&'static str>,
    pub ids: HashMap<&'static str, u32>,
}

impl RegView {
    fn from_names(names: Vec<&'static str>) -> Self {
        let mut ids = HashMap::with_capacity(names.len());
        for (i, n) in names.iter().enumerate() {
            if !n.is_empty() {
                ids.insert(*n, i as u32);
            }
        }
        Self { names, ids }
    }

    pub fn id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    pub fn name(&self, id: u32) -> Option<&'static str> {
        self.names
            .get(id as usize)
            .copied()
            .filter(|n| !n.is_empty())
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

type ViewKey = (i32, &'static str);

fn views() -> &'static HashMap<ViewKey, RegView> {
    static V: OnceLock<HashMap<ViewKey, RegView>> = OnceLock::new();
    V.get_or_init(|| {
        let mut map = HashMap::new();
        let latest = version(LATEST);
        for v in VERSION_DATA {
            for (name, entries) in v.registries {
                map.insert((v.protocol, *name), RegView::from_names(entries.to_vec()));
            }
            if let Some(latest) = latest {
                for (name, entries) in latest.synced {
                    let own: Option<&[&str]> =
                        v.synced.iter().find(|(n, _)| n == name).map(|(_, e)| *e);
                    let Some(own) = own else { continue };
                    let names: Vec<&'static str> = entries
                        .iter()
                        .copied()
                        .filter(|e| own.contains(e))
                        .map(|e| &*Box::leak(format!("minecraft:{e}").into_boxed_str()))
                        .collect();
                    map.insert((v.protocol, *name), RegView::from_names(names));
                }
            }
        }
        map
    })
}

type TagMap = HashMap<&'static str, &'static [&'static str]>;

fn tag_maps() -> &'static HashMap<(i32, &'static str), TagMap> {
    static M: OnceLock<HashMap<(i32, &'static str), TagMap>> = OnceLock::new();
    M.get_or_init(|| {
        let mut map = HashMap::new();
        for v in VERSION_DATA {
            for (reg, tags) in v.tags {
                map.insert((v.protocol, *reg), tags.iter().copied().collect());
            }
        }
        map
    })
}

pub fn vanilla_tag_registry(
    protocol: i32,
    registry: &str,
) -> Option<&'static [(&'static str, &'static [&'static str])]> {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    version(protocol)?
        .tags
        .iter()
        .find(|(n, _)| *n == r)
        .map(|(_, t)| *t)
}

pub fn vanilla_tag(protocol: i32, registry: &str, tag: &str) -> Option<&'static [&'static str]> {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    tag_maps()
        .iter()
        .find(|((p, n), _)| *p == protocol && *n == r)
        .and_then(|(_, m)| m.get(tag).copied())
}

pub fn is_synced(protocol: i32, registry: &str) -> bool {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    version(protocol).is_some_and(|v| v.synced.iter().any(|(n, _)| *n == r))
}

pub fn registry_exists(protocol: i32, registry: &str) -> bool {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    let has = |v: &VersionData| {
        v.registries.iter().any(|(n, _)| *n == r) || v.synced.iter().any(|(n, _)| *n == r)
    };
    match version(protocol) {
        Some(target) => has(target) || !VERSION_DATA.iter().any(has),
        None => true,
    }
}

pub fn registry_known(protocol: i32, registry: &str) -> bool {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    version(protocol).is_none_or(|v| v.registries.iter().any(|(n, _)| *n == r) || v.synced.iter().any(|(n, _)| *n == r))
}

pub fn view(protocol: i32, registry: &str) -> Option<&'static RegView> {
    let r = registry.strip_prefix("minecraft:").unwrap_or(registry);
    views()
        .iter()
        .find(|((p, n), _)| *p == protocol && *n == r)
        .map(|(_, v)| v)
}

type MapKey = (i32, i32, &'static str);

fn id_maps() -> &'static std::sync::Mutex<HashMap<MapKey, &'static [u32]>> {
    static M: OnceLock<std::sync::Mutex<HashMap<MapKey, &'static [u32]>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

pub const MISSING: u32 = u32::MAX;

pub fn registry_map(from: i32, to: i32, registry: &'static str) -> &'static [u32] {
    let key = (from, to, registry);
    {
        let g = id_maps().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = g.get(&key) {
            return m;
        }
    }
    let table: Vec<u32> = match (view(from, registry), view(to, registry)) {
        (Some(f), Some(t)) => f
            .names
            .iter()
            .map(|n| {
                if n.is_empty() {
                    return MISSING;
                }
                t.id(n)
                    .or_else(|| substitute(registry, n).and_then(|s| t.id(s)))
                    .unwrap_or(MISSING)
            })
            .collect(),
        _ => Vec::new(),
    };
    let leaked: &'static [u32] = Box::leak(table.into_boxed_slice());
    id_maps()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, leaked);
    leaked
}

pub fn map_id(from: i32, to: i32, registry: &'static str, id: u32) -> Option<u32> {
    if from == to {
        return Some(id);
    }
    let v = *registry_map(from, to, registry).get(id as usize)?;
    if v == MISSING { None } else { Some(v) }
}

pub fn substitute(registry: &str, name: &str) -> Option<&'static str> {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    match registry {
        "block" | "item" => Some(block_substitute(n)),
        "entity_type" => Some(match n {
            "sulfur_cube" => "minecraft:slime",
            "cushion" => "minecraft:falling_block",
            "poplar_boat" => "minecraft:oak_boat",
            "poplar_chest_boat" => "minecraft:oak_chest_boat",
            "frostbite" => "minecraft:zombie",
            "ice_ball" => "minecraft:snowball",
            "splash_potion" | "lingering_potion" => "minecraft:potion",
            "mannequin" => "minecraft:armor_stand",
            "creaking" => "minecraft:zombie",
            "happy_ghast" => "minecraft:ghast",
            _ if n.ends_with("_chest_boat") || n.ends_with("_chest_raft") => "minecraft:chest_boat",
            _ if n.ends_with("_boat") || n.ends_with("_raft") => "minecraft:boat",
            _ => "minecraft:pig",
        }),
        "sound_event" => None,
        _ => None,
    }
}

fn block_substitute(n: &str) -> &'static str {
    if let Some(sub) = winter_substitute(n) {
        sub
    } else if n.starts_with("potted_") {
        "minecraft:flower_pot"
    } else if n.ends_with("_slab") {
        "minecraft:stone_slab"
    } else if n.ends_with("_stairs") {
        "minecraft:stone_stairs"
    } else if n.ends_with("_wall") {
        "minecraft:cobblestone_wall"
    } else if n.ends_with("_fence_gate") {
        "minecraft:oak_fence_gate"
    } else if n.ends_with("_fence") {
        "minecraft:oak_fence"
    } else if n.ends_with("_leaves") {
        "minecraft:oak_leaves"
    } else if n.ends_with("_carpet") || n.ends_with("_cushion") {
        "minecraft:white_carpet"
    } else if n.ends_with("_wool") || n.ends_with("_concrete") {
        "minecraft:white_wool"
    } else if n.ends_with("_planks") {
        "minecraft:oak_planks"
    } else if n.ends_with("_log") || n.ends_with("_wood") {
        "minecraft:oak_log"
    } else if n.ends_with("_button") {
        "minecraft:stone_button"
    } else if n.ends_with("_pressure_plate") {
        "minecraft:stone_pressure_plate"
    } else if n.ends_with("_trapdoor") {
        "minecraft:oak_trapdoor"
    } else if n.ends_with("_door") {
        "minecraft:oak_door"
    } else if n.ends_with("_sapling") {
        "minecraft:oak_sapling"
    } else if n.ends_with("_boat") {
        "minecraft:oak_boat"
    } else if n.ends_with("_chest_boat") {
        "minecraft:oak_chest_boat"
    } else if n.ends_with("_sign") {
        "minecraft:oak_sign"
    } else {
        "minecraft:stone"
    }
}

fn winter_substitute(n: &str) -> Option<&'static str> {
    Some(match n {
        "brittle_ice" | "ice_crystal" => "minecraft:ice",
        "icicle" => "minecraft:pointed_dripstone",
        "chiseled_packed_ice" | "packed_ice_bricks" => "minecraft:packed_ice",
        "calcite_pillar" | "polished_calcite" | "polished_calcite_bricks" => "minecraft:calcite",
        "chiseled_soulshale" => "minecraft:soul_soil",
        "snow_bricks" => "minecraft:snow_block",
        "ice_ball" => "minecraft:snowball",
        "frostbite_spawn_egg" => "minecraft:zombie_spawn_egg",
        _ => return None,
    })
}

struct BlockTable {
    by_name: HashMap<&'static str, usize>,
    rows: &'static [(
        &'static str,
        u32,
        u32,
        &'static [(&'static str, &'static [&'static str])],
        u32,
    )],
}

fn block_table(protocol: i32) -> Option<&'static BlockTable> {
    static T: OnceLock<HashMap<i32, BlockTable>> = OnceLock::new();
    let t = T.get_or_init(|| {
        VERSION_DATA
            .iter()
            .map(|v| {
                let by_name = v.blocks.iter().enumerate().map(|(i, r)| (r.0, i)).collect();
                (
                    v.protocol,
                    BlockTable {
                        by_name,
                        rows: v.blocks,
                    },
                )
            })
            .collect()
    });
    t.get(&protocol)
}

pub fn block_state_count(protocol: i32) -> usize {
    block_table(protocol)
        .map(|t| {
            t.rows
                .iter()
                .map(|r| r.1 as usize + r.4 as usize)
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

fn decode_state(props: &[(&str, &[&str])], mut index: u32) -> Vec<usize> {
    let mut out = vec![0usize; props.len()];
    for i in (0..props.len()).rev() {
        let n = props[i].1.len().max(1) as u32;
        out[i] = (index % n) as usize;
        index /= n;
    }
    out
}

fn encode_state(props: &[(&str, &[&str])], values: &[usize]) -> u32 {
    let mut index = 0u32;
    for i in 0..props.len() {
        index = index * props[i].1.len().max(1) as u32 + values[i] as u32;
    }
    index
}

pub fn block_state_map(from: i32, to: i32) -> &'static [u32] {
    static M: OnceLock<std::sync::Mutex<HashMap<(i32, i32), &'static [u32]>>> = OnceLock::new();
    let m = M.get_or_init(Default::default);
    if let Some(v) = m.lock().unwrap_or_else(|e| e.into_inner()).get(&(from, to)) {
        return v;
    }
    let table = match (block_table(from), block_table(to)) {
        (Some(f), Some(t)) => {
            let total = f
                .rows
                .iter()
                .map(|r| r.1 as usize + r.4 as usize)
                .max()
                .unwrap_or(0);
            let mut out = vec![0u32; total];
            let stone = t
                .by_name
                .get("stone")
                .map(|i| t.rows[*i].1 + t.rows[*i].2)
                .unwrap_or(0);
            for row in f.rows {
                let (name, first, _default, props, count) = *row;
                let tgt = t
                    .by_name
                    .get(name)
                    .map(|i| (&t.rows[*i], true))
                    .or_else(|| {
                        let sub = block_substitute(name).trim_start_matches("minecraft:");
                        t.by_name.get(sub).map(|i| (&t.rows[*i], false))
                    });
                for s in 0..count {
                    let id = (first + s) as usize;
                    out[id] = match tgt {
                        None => stone,
                        Some((trow, _exact)) => {
                            let (_, tfirst, tdefault, tprops, tcount) = *trow;
                            if tprops.is_empty() {
                                tfirst + tdefault
                            } else {
                                let vals = decode_state(props, s);
                                let tdef = decode_state(tprops, tdefault);
                                let mut tv = tdef.clone();
                                for (ti, (tname, tvalues)) in tprops.iter().enumerate() {
                                    if let Some(fi) = props.iter().position(|(n, _)| n == tname) {
                                        let fv = props[fi].1[vals[fi]];
                                        if let Some(pos) = tvalues.iter().position(|x| *x == fv) {
                                            tv[ti] = pos;
                                        }
                                    }
                                }
                                let idx = encode_state(tprops, &tv);
                                if idx < tcount {
                                    tfirst + idx
                                } else {
                                    tfirst + tdefault
                                }
                            }
                        }
                    };
                }
            }
            out
        }
        _ => Vec::new(),
    };
    let leaked: &'static [u32] = Box::leak(table.into_boxed_slice());
    m.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((from, to), leaked);
    leaked
}

pub fn map_block_state(from: i32, to: i32, id: u32) -> u32 {
    if from == to {
        return id;
    }
    block_state_map(from, to)
        .get(id as usize)
        .copied()
        .unwrap_or(0)
}

pub fn block_name_of_state(protocol: i32, id: u32) -> Option<&'static str> {
    let t = block_table(protocol)?;
    let idx = t.rows.partition_point(|r| r.1 <= id);
    let row = t.rows.get(idx.checked_sub(1)?)?;
    if id < row.1 + row.4 {
        Some(row.0)
    } else {
        None
    }
}

pub fn state_range(protocol: i32, block: &str) -> Option<(u32, u32)> {
    let t = block_table(protocol)?;
    let r = &t.rows[*t.by_name.get(block)?];
    Some((r.1, r.1 + r.4))
}

#[derive(Clone, Copy, Debug)]
pub struct MetaEntry {
    pub to_index: u8,
    pub from_serializer: u8,
    pub to_serializer: u8,
}

#[derive(Clone, Debug, Default)]
pub struct MetaPlan {
    pub entries: HashMap<u8, MetaEntry>,
}

pub fn serializer_id(protocol: i32, name: &str) -> Option<u8> {
    version(protocol)?
        .serializers
        .iter()
        .position(|s| *s == name)
        .map(|i| i as u8)
}

pub fn serializer_name(protocol: i32, id: u8) -> Option<&'static str> {
    version(protocol)?.serializers.get(id as usize).copied()
}

pub fn meta_plan(from: i32, to: i32, entity_type_name: &str) -> &'static MetaPlan {
    static M: OnceLock<std::sync::Mutex<HashMap<(i32, i32, String), &'static MetaPlan>>> =
        OnceLock::new();
    let m = M.get_or_init(Default::default);
    let key = (from, to, entity_type_name.to_owned());
    if let Some(p) = m.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return p;
    }
    let mut plan = MetaPlan::default();
    let find = |p: i32, n: &str| version(p).and_then(|v| v.entities.iter().find(|e| e.0 == n));
    if let Some(src) = find(from, entity_type_name) {
        match find(to, entity_type_name) {
            Some(dst) => {
                for (field, idx, ser) in src.1 {
                    let Some((_, tidx, tser)) = dst.1.iter().find(|(f, _, _)| f == field) else {
                        continue;
                    };
                    let (Some(fs), Some(ts)) = (serializer_id(from, ser), serializer_id(to, tser))
                    else {
                        continue;
                    };
                    let same_wire = matches!(
                        (*ser, *tser),
                        ("humanoid_arm", "byte")
                            | ("optional_living_entity_reference", "optional_uuid")
                    );
                    if ser != tser
                        && !same_wire
                        && !(ser.ends_with("variant") && tser.ends_with("variant"))
                    {
                        continue;
                    }
                    plan.entries.insert(
                        *idx,
                        MetaEntry {
                            to_index: *tidx,
                            from_serializer: fs,
                            to_serializer: ts,
                        },
                    );
                }
            }
            None => {
                for (_, idx, ser) in src.1.iter().filter(|(_, i, _)| *i < 8) {
                    if let (Some(fs), Some(ts)) = (serializer_id(from, ser), serializer_id(to, ser))
                    {
                        plan.entries.insert(
                            *idx,
                            MetaEntry {
                                to_index: *idx,
                                from_serializer: fs,
                                to_serializer: ts,
                            },
                        );
                    }
                }
            }
        }
    }
    let leaked: &'static MetaPlan = Box::leak(Box::new(plan));
    m.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, leaked);
    leaked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_present_or_skip() {
        if !DATA_PRESENT {
            eprintln!("generated data missing, skipping");
            return;
        }
        assert_eq!(
            packet_name(
                777,
                Phase::Play,
                Dir::Clientbound,
                packet_id(777, Phase::Play, Dir::Clientbound, "login").unwrap()
            ),
            Some("login")
        );
        assert!(packet_id(774, Phase::Play, Dir::Serverbound, "attack").is_none());
        assert!(packet_id(775, Phase::Play, Dir::Serverbound, "attack").is_some());
    }

    #[test]
    fn registry_maps_are_name_stable() {
        if !DATA_PRESENT {
            return;
        }
        let stone777 = view(777, "block").unwrap().id("minecraft:stone").unwrap();
        let stone774 = view(774, "block").unwrap().id("minecraft:stone").unwrap();
        assert_eq!(map_id(777, 774, "block", stone777), Some(stone774));
        let cinnabar = view(777, "item").unwrap().id("minecraft:cinnabar").unwrap();
        let mapped = map_id(777, 774, "item", cinnabar).unwrap();
        assert_eq!(
            view(774, "item").unwrap().name(mapped),
            Some("minecraft:stone")
        );
    }

    #[test]
    fn block_states_round_trip_by_name() {
        if !DATA_PRESENT {
            return;
        }
        for (hi, lo) in [(777, 776), (776, 775), (775, 774), (777, 774)] {
            let map = block_state_map(hi, lo);
            let mut checked = 0;
            for id in (0..map.len() as u32).step_by(7) {
                let name = block_name_of_state(hi, id).unwrap();
                if let Some((s, e)) = state_range(lo, name) {
                    let m = map[id as usize];
                    assert!(m >= s && m < e, "{name} {id} -> {m} outside {s}..{e}");
                    checked += 1;
                }
            }
            assert!(checked > 1000);
        }
    }

    #[test]
    fn air_and_stone_state_ids_match() {
        if !DATA_PRESENT {
            return;
        }
        for (hi, lo) in [(777, 774), (776, 775)] {
            assert_eq!(map_block_state(hi, lo, 0), 0);
            assert_eq!(map_block_state(hi, lo, 1), 1);
        }
    }

    #[test]
    fn meta_plan_drops_new_fields() {
        if !DATA_PRESENT {
            return;
        }
        let p = meta_plan(775, 774, "cat");
        let cat_sound = serializer_id(775, "cat_sound_variant").unwrap();
        assert!(p.entries.values().all(|e| e.from_serializer != cat_sound));
        let base = meta_plan(777, 774, "pig");
        assert!(base.entries.contains_key(&0));
    }
}
