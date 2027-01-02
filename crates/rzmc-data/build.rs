use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

mod extracted_gen;

struct Version {
    module: &'static str,
    protocol: i32,
    dir: &'static str,
    env_override: bool,
}

const VERSIONS: &[Version] = &[Version {
    module: "v777",
    protocol: 777,
    dir: "26.3",
    env_override: true,
}];

const SYNCED: &[&str] = &[
    "minecraft:worldgen/biome",
    "minecraft:chat_type",
    "minecraft:trim_pattern",
    "minecraft:trim_material",
    "minecraft:wolf_variant",
    "minecraft:wolf_sound_variant",
    "minecraft:pig_variant",
    "minecraft:pig_sound_variant",
    "minecraft:frog_variant",
    "minecraft:cat_variant",
    "minecraft:cat_sound_variant",
    "minecraft:cow_variant",
    "minecraft:cow_sound_variant",
    "minecraft:chicken_variant",
    "minecraft:chicken_sound_variant",
    "minecraft:zombie_nautilus_variant",
    "minecraft:painting_variant",
    "minecraft:dimension_type",
    "minecraft:damage_type",
    "minecraft:jukebox_song",
    "minecraft:banner_pattern",
    "minecraft:instrument",
    "minecraft:enchantment",
    "minecraft:timeline",
    "minecraft:dialog",
    "minecraft:world_clock",
    "minecraft:test_environment",
    "minecraft:test_instance",
    "minecraft:sulfur_cube_archetype",
    "minecraft:decorated_pot_pattern",
    "minecraft:block_transformer",
    "minecraft:worldgen/block_state_provider",
];

const PHASES: &[(&str, &str)] = &[
    ("handshake", "Handshake"),
    ("status", "Status"),
    ("login", "Login"),
    ("configuration", "Configuration"),
    ("play", "Play"),
];

const DIRECTIONS: &[(&str, &str)] = &[("clientbound", "Clientbound"), ("serverbound", "Serverbound")];

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace = manifest.join("../..");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=RZMC_DATA_ROOT");
    println!("cargo:rerun-if-env-changed=WASHI_DATA_ROOT");
    println!("cargo:rerun-if-changed=build.rs");
    for version in VERSIONS {
        let root = match std::env::var("RZMC_DATA_ROOT").or_else(|_| std::env::var("WASHI_DATA_ROOT")) {
            Ok(v) if version.env_override && !v.is_empty() => PathBuf::from(v),
            _ => workspace
                .join(".cache/data")
                .join(version.dir)
                .join("generated"),
        };
        if !root.join("reports/packets.json").is_file() {
            panic!(
                "rzmc-data: Mojang data root {} is missing; run `cargo run -p xtask -- fetch-data --versions {}` or set RZMC_DATA_ROOT",
                root.display(),
                version.dir
            );
        }
        println!("cargo:rerun-if-changed={}", root.display());
        let code = generate(version, &root);
        fs::write(out_dir.join(format!("{}.rs", version.module)), code).unwrap();
        let extracted_dir = root.join("extracted");
        println!("cargo:rerun-if-changed={}", extracted_dir.display());
        println!("cargo:rerun-if-changed=extracted_gen.rs");
        if !extracted_dir.join("blocks.json").is_file() {
            println!(
                "cargo:warning=rzmc-data: extracted gameplay data missing at {}; run `cargo run -p xtask -- extract --versions {}` (typed tables will be empty)",
                extracted_dir.display(),
                version.dir
            );
        }
        let block_names = registry_block_names(&root.join("reports/registries.json"));
        fs::write(
            out_dir.join(format!("{}_extracted.rs", version.module)),
            extracted_gen::generate(&extracted_dir, &block_names),
        )
        .unwrap();
    }
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("rzmc-data: cannot read {}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("rzmc-data: cannot parse {}: {e}", path.display()))
}

fn registry_block_names(path: &Path) -> Vec<String> {
    let json = read_json(path);
    let entries = json["minecraft:block"]["entries"].as_object().expect("block registry entries");
    let mut list: Vec<(i64, &str)> = entries
        .iter()
        .map(|(n, v)| (v["protocol_id"].as_i64().expect("protocol_id"), n.as_str()))
        .collect();
    list.sort();
    list.into_iter().map(|e| e.1.to_owned()).collect()
}

fn const_name(name: &str) -> String {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    let mut out = String::new();
    for c in short.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn generate(version: &Version, root: &Path) -> String {
    let mut out = String::new();
    writeln!(out, "use crate::types::*;").unwrap();
    writeln!(out, "pub const PROTOCOL_VERSION: i32 = {};", version.protocol).unwrap();
    gen_packets(&mut out, &root.join("reports/packets.json"));
    let block_ids = gen_registries(&mut out, &root.join("reports/registries.json"));
    gen_blocks(&mut out, &root.join("reports/blocks.json"), &block_ids);
    gen_synced(&mut out, &root.join("data/minecraft"));
    gen_tags(&mut out, &root.join("data/minecraft/tags"));
    out
}

fn gen_packets(out: &mut String, path: &Path) {
    let json = read_json(path);
    let obj = json.as_object().expect("packets.json object");
    writeln!(out, "pub mod packets {{").unwrap();
    writeln!(out, "use super::*;").unwrap();
    let mut tables = Vec::new();
    for (phase, phase_variant) in PHASES {
        let Some(phase_obj) = obj.get(*phase).and_then(Value::as_object) else {
            continue;
        };
        writeln!(out, "pub mod {phase} {{").unwrap();
        for (dir, dir_variant) in DIRECTIONS {
            let Some(dir_obj) = phase_obj.get(*dir).and_then(Value::as_object) else {
                continue;
            };
            let mut entries: Vec<(i64, &str)> = dir_obj
                .iter()
                .map(|(name, v)| (v["protocol_id"].as_i64().expect("protocol_id"), name.as_str()))
                .collect();
            entries.sort();
            writeln!(out, "pub mod {dir} {{").unwrap();
            for (id, name) in &entries {
                writeln!(out, "pub const {}: i32 = {id};", const_name(name)).unwrap();
            }
            writeln!(out, "pub static NAMES: [(i32, &str); {}] = [", entries.len()).unwrap();
            for (id, name) in &entries {
                writeln!(out, "({id}, {name:?}),").unwrap();
            }
            writeln!(out, "];").unwrap();
            writeln!(out, "pub const COUNT: usize = {};", entries.len()).unwrap();
            writeln!(out, "}}").unwrap();
            tables.push((*phase, *phase_variant, *dir, *dir_variant));
        }
        writeln!(out, "}}").unwrap();
    }
    writeln!(out, "pub fn names(phase: Phase, dir: Direction) -> &'static [(i32, &'static str)] {{").unwrap();
    writeln!(out, "match (phase, dir) {{").unwrap();
    for (phase, pv, dir, dv) in &tables {
        writeln!(out, "(Phase::{pv}, Direction::{dv}) => &{phase}::{dir}::NAMES,").unwrap();
    }
    writeln!(out, "_ => &[],").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn name_of(phase: Phase, dir: Direction, id: i32) -> Option<&'static str> {{").unwrap();
    writeln!(out, "let table = names(phase, dir);").unwrap();
    writeln!(out, "table.binary_search_by_key(&id, |e| e.0).ok().map(|i| table[i].1)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn count(phase: Phase, dir: Direction) -> usize {{").unwrap();
    writeln!(out, "names(phase, dir).len()").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
}

fn gen_registries(out: &mut String, path: &Path) -> Vec<String> {
    let json = read_json(path);
    let obj = json.as_object().expect("registries.json object");
    let mut block_names = Vec::new();
    writeln!(out, "pub mod registries {{").unwrap();
    writeln!(out, "use super::*;").unwrap();
    let mut names = Vec::new();
    for (i, (registry, value)) in obj.iter().enumerate() {
        let entries = value["entries"].as_object().expect("registry entries");
        let mut list: Vec<(i64, &str)> = entries
            .iter()
            .map(|(n, v)| (v["protocol_id"].as_i64().expect("protocol_id"), n.as_str()))
            .collect();
        list.sort();
        for (idx, (id, name)) in list.iter().enumerate() {
            assert_eq!(*id, idx as i64, "registry {registry}: ids not contiguous at {name}");
        }
        if registry == "minecraft:block" {
            block_names = list.iter().map(|e| e.1.to_owned()).collect();
        }
        let mut map = phf_codegen::Map::new();
        for (id, name) in &list {
            map.entry(*name, &id.to_string());
        }
        writeln!(out, "static ENTRIES_{i}: [&str; {}] = [", list.len()).unwrap();
        for (_, name) in &list {
            writeln!(out, "{name:?},").unwrap();
        }
        writeln!(out, "];").unwrap();
        writeln!(out, "static IDS_{i}: phf::Map<&'static str, u32> = {};", map.build()).unwrap();
        names.push(registry.as_str());
    }
    writeln!(out, "pub static REGISTRIES: [Registry; {}] = [", names.len()).unwrap();
    for (i, name) in names.iter().enumerate() {
        writeln!(out, "Registry {{ name: {name:?}, entries: &ENTRIES_{i}, ids: &IDS_{i} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    let mut by_name = phf_codegen::Map::new();
    for (i, name) in names.iter().enumerate() {
        by_name.entry(*name, &i.to_string());
    }
    writeln!(out, "static BY_NAME: phf::Map<&'static str, usize> = {};", by_name.build()).unwrap();
    writeln!(out, "pub fn registry(name: &str) -> Option<&'static Registry> {{").unwrap();
    writeln!(out, "BY_NAME.get(name).map(|&i| &REGISTRIES[i])").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn id_of(registry_name: &str, name: &str) -> Option<u32> {{").unwrap();
    writeln!(out, "registry(registry_name)?.id_of(name)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn name_of(registry_name: &str, id: u32) -> Option<&'static str> {{").unwrap();
    writeln!(out, "registry(registry_name)?.name_of(id)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
    block_names
}

fn gen_blocks(out: &mut String, path: &Path, order: &[String]) {
    let json = read_json(path);
    let obj = json.as_object().expect("blocks.json object");
    assert_eq!(obj.len(), order.len(), "blocks.json and block registry disagree");
    let mut value_sets: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    let mut prop_sets: BTreeMap<Vec<(String, usize)>, usize> = BTreeMap::new();
    let mut blocks = Vec::new();
    let mut previous_last: i64 = -1;
    for name in order {
        let block = obj
            .get(name)
            .unwrap_or_else(|| panic!("block {name} missing from blocks.json"));
        let props: Vec<(String, Vec<String>)> = block
            .get("properties")
            .and_then(Value::as_object)
            .map(|p| {
                p.iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.as_array()
                                .unwrap()
                                .iter()
                                .map(|s| s.as_str().unwrap().to_owned())
                                .collect(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let states = block["states"].as_array().expect("states");
        let mut first = i64::MAX;
        let mut last = i64::MIN;
        let mut default = None;
        for s in states {
            let id = s["id"].as_i64().unwrap();
            first = first.min(id);
            last = last.max(id);
            if s.get("default").and_then(Value::as_bool).unwrap_or(false) {
                default = Some(id);
            }
        }
        let total: usize = props.iter().map(|p| p.1.len()).product();
        assert_eq!(states.len(), total, "block {name}: state count mismatch");
        assert_eq!(last - first + 1, total as i64, "block {name}: states not contiguous");
        assert!(first > previous_last, "block {name}: states out of order");
        previous_last = last;
        for s in states {
            let id = s["id"].as_i64().unwrap();
            let mut offset = 0usize;
            for (pname, values) in &props {
                let v = s["properties"][pname.as_str()].as_str().unwrap();
                let idx = values.iter().position(|x| x == v).unwrap();
                offset = offset * values.len() + idx;
            }
            assert_eq!(offset as i64, id - first, "block {name}: unexpected state layout");
        }
        let mut prop_refs = Vec::new();
        for (pname, values) in props {
            let next = value_sets.len();
            let vi = *value_sets.entry(values).or_insert(next);
            prop_refs.push((pname, vi));
        }
        let next = prop_sets.len();
        let pi = *prop_sets.entry(prop_refs).or_insert(next);
        blocks.push((name.as_str(), pi, default.expect("default state"), first, last));
    }
    writeln!(out, "pub mod blocks {{").unwrap();
    writeln!(out, "use super::*;").unwrap();
    writeln!(out, "pub const STATE_COUNT: u32 = {};", previous_last + 1).unwrap();
    writeln!(out, "pub const BLOCK_COUNT: usize = {};", blocks.len()).unwrap();
    for (values, i) in &value_sets {
        writeln!(out, "static VALUES_{i}: [&str; {}] = {values:?};", values.len()).unwrap();
    }
    for (props, i) in &prop_sets {
        writeln!(out, "static PROPS_{i}: [PropertyDef; {}] = [", props.len()).unwrap();
        for (pname, vi) in props {
            writeln!(out, "PropertyDef {{ name: {pname:?}, values: &VALUES_{vi} }},").unwrap();
        }
        writeln!(out, "];").unwrap();
    }
    writeln!(out, "pub static BLOCKS: [BlockDef; {}] = [", blocks.len()).unwrap();
    for (name, pi, default, first, last) in &blocks {
        writeln!(
            out,
            "BlockDef {{ name: {name:?}, properties: &PROPS_{pi}, default_state: {default}, first_state: {first}, last_state: {last} }},"
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    let mut by_name = phf_codegen::Map::new();
    for (i, b) in blocks.iter().enumerate() {
        by_name.entry(b.0, &i.to_string());
    }
    writeln!(out, "static BY_NAME: phf::Map<&'static str, usize> = {};", by_name.build()).unwrap();
    writeln!(out, "pub fn block_by_name(name: &str) -> Option<&'static BlockDef> {{").unwrap();
    writeln!(out, "BY_NAME.get(name).map(|&i| &BLOCKS[i])").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn block_id(name: &str) -> Option<u32> {{").unwrap();
    writeln!(out, "BY_NAME.get(name).map(|&i| i as u32)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn default_state(name: &str) -> Option<u32> {{").unwrap();
    writeln!(out, "block_by_name(name).map(|b| b.default_state)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn block_index_of_state(state: u32) -> Option<usize> {{").unwrap();
    writeln!(out, "if state >= STATE_COUNT {{ return None; }}").unwrap();
    writeln!(out, "Some(BLOCKS.partition_point(|b| b.last_state < state))").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn block_of_state(state: u32) -> Option<&'static BlockDef> {{").unwrap();
    writeln!(out, "block_index_of_state(state).map(|i| &BLOCKS[i])").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(
        out,
        "pub fn state_properties(state: u32) -> Option<(&'static BlockDef, Vec<(&'static str, &'static str)>)> {{"
    )
    .unwrap();
    writeln!(out, "let block = block_of_state(state)?;").unwrap();
    writeln!(out, "let values = block.decode(state)?;").unwrap();
    writeln!(out, "Some((block, values))").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
}

fn collect_entries(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_entries(&path, &format!("{prefix}{file_name}/"), out);
        } else if let Some(stem) = file_name.strip_suffix(".json") {
            out.push(format!("minecraft:{prefix}{stem}"));
        }
    }
}

fn gen_synced(out: &mut String, data: &Path) {
    writeln!(out, "pub mod synced {{").unwrap();
    writeln!(out, "use super::*;").unwrap();
    for (i, registry) in SYNCED.iter().enumerate() {
        let path = registry.strip_prefix("minecraft:").unwrap();
        let dir = data.join(path);
        assert!(dir.is_dir(), "synchronized registry directory {} is missing", dir.display());
        let mut entries = Vec::new();
        collect_entries(&dir, "", &mut entries);
        entries.sort();
        writeln!(out, "static ENTRIES_{i}: [&str; {}] = [", entries.len()).unwrap();
        for e in &entries {
            writeln!(out, "{e:?},").unwrap();
        }
        writeln!(out, "];").unwrap();
    }
    writeln!(out, "pub static REGISTRIES: [SyncedRegistry; {}] = [", SYNCED.len()).unwrap();
    for (i, registry) in SYNCED.iter().enumerate() {
        writeln!(out, "SyncedRegistry {{ name: {registry:?}, entries: &ENTRIES_{i} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub fn registry(name: &str) -> Option<&'static SyncedRegistry> {{").unwrap();
    writeln!(out, "REGISTRIES.iter().find(|r| r.name == name)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn id_of(registry_name: &str, name: &str) -> Option<u32> {{").unwrap();
    writeln!(out, "registry(registry_name)?.id_of(name)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn name_of(registry_name: &str, id: u32) -> Option<&'static str> {{").unwrap();
    writeln!(out, "registry(registry_name)?.name_of(id)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
}

fn collect_tag_files(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<(String, bool)>>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_tag_files(&path, &format!("{prefix}{file_name}/"), out);
        } else if let Some(stem) = file_name.strip_suffix(".json") {
            let json = read_json(&path);
            let values = json["values"].as_array().cloned().unwrap_or_default();
            let parsed = values
                .iter()
                .map(|v| match v {
                    Value::String(s) => (s.clone(), true),
                    other => (
                        other["id"].as_str().expect("tag entry id").to_owned(),
                        other.get("required").and_then(Value::as_bool).unwrap_or(true),
                    ),
                })
                .collect();
            out.insert(format!("minecraft:{prefix}{stem}"), parsed);
        }
    }
}

fn resolve_tag(
    name: &str,
    raw: &BTreeMap<String, Vec<(String, bool)>>,
    stack: &mut Vec<String>,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<String>,
) {
    assert!(!stack.iter().any(|s| s == name), "tag cycle through {name}");
    stack.push(name.to_owned());
    for (value, required) in &raw[name] {
        if let Some(reference) = value.strip_prefix('#') {
            if raw.contains_key(reference) {
                resolve_tag(reference, raw, stack, seen, out);
            } else if *required {
                panic!("tag {name} references missing tag {reference}");
            }
        } else if seen.insert(value.clone()) {
            out.push(value.clone());
        }
    }
    stack.pop();
}

fn gen_tags(out: &mut String, tags_dir: &Path) {
    let mut registries: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(tags_dir).expect("tags dir").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().is_dir() {
            continue;
        }
        if name == "worldgen" {
            for sub in fs::read_dir(entry.path()).unwrap().flatten() {
                let sub_name = sub.file_name().to_string_lossy().into_owned();
                registries.push((format!("minecraft:worldgen/{sub_name}"), sub.path()));
            }
        } else {
            registries.push((format!("minecraft:{name}"), entry.path()));
        }
    }
    registries.sort();
    writeln!(out, "pub mod tags {{").unwrap();
    writeln!(out, "use super::*;").unwrap();
    let mut resolved_all = Vec::new();
    for (reg, dir) in &registries {
        let mut raw = BTreeMap::new();
        collect_tag_files(dir, "", &mut raw);
        let mut resolved = Vec::new();
        for name in raw.keys() {
            let mut entries = Vec::new();
            resolve_tag(name, &raw, &mut Vec::new(), &mut BTreeSet::new(), &mut entries);
            resolved.push((name.clone(), entries));
        }
        resolved_all.push((reg.clone(), resolved));
    }
    for (i, (_, tags)) in resolved_all.iter().enumerate() {
        writeln!(out, "static TAGS_{i}: [TagDef; {}] = [", tags.len()).unwrap();
        for (name, entries) in tags {
            writeln!(out, "TagDef {{ name: {name:?}, entries: &{entries:?} }},").unwrap();
        }
        writeln!(out, "];").unwrap();
    }
    writeln!(out, "pub static REGISTRIES: [TagRegistry; {}] = [", resolved_all.len()).unwrap();
    for (i, (reg, _)) in resolved_all.iter().enumerate() {
        writeln!(out, "TagRegistry {{ registry: {reg:?}, tags: &TAGS_{i} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub fn registry(name: &str) -> Option<&'static TagRegistry> {{").unwrap();
    writeln!(out, "REGISTRIES.binary_search_by(|r| r.registry.cmp(name)).ok().map(|i| &REGISTRIES[i])").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub fn get(registry_name: &str, tag: &str) -> Option<&'static [&'static str]> {{").unwrap();
    writeln!(out, "registry(registry_name)?.get(tag)").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "}}").unwrap();
}
