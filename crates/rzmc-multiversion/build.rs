use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const VERSIONS: &[(i32, &str)] = &[
    (766, "1.20.6"),
    (767, "1.21.1"),
    (768, "1.21.3"),
    (769, "1.21.4"),
    (770, "1.21.5"),
    (771, "1.21.6"),
    (772, "1.21.8"),
    (773, "1.21.10"),
    (774, "1.21.11"),
    (775, "26.1.2"),
    (776, "26.2"),
    (777, "26.3"),
    (779, "26.4.1"),
];

const PACKETS_ADDED_IN_1_21: &[&str] =
    &["minecraft:custom_report_details", "minecraft:server_links"];

fn without_1_21_packets(mut packets: Value) -> Value {
    for phase in ["configuration", "play"] {
        let Some(table) = packets
            .get_mut(phase)
            .and_then(|p| p.get_mut("clientbound"))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        for name in PACKETS_ADDED_IN_1_21 {
            table.remove(*name);
        }
        let mut order: Vec<(i64, String)> = table
            .iter()
            .filter_map(|(n, v)| Some((v.get("protocol_id")?.as_i64()?, n.clone())))
            .collect();
        order.sort();
        for (id, (_, name)) in order.into_iter().enumerate() {
            table.insert(name, serde_json::json!({ "protocol_id": id }));
        }
    }
    packets
}

fn current_name(name: &str) -> String {
    let (hash, rest) = match name.strip_prefix('#') {
        Some(rest) => ("#", rest),
        None => ("", name),
    };
    let (namespace, path) = match rest.split_once(':') {
        Some((n, p)) => (format!("{n}:"), p),
        None => (String::new(), rest),
    };
    let path = match path {
        "chain" => "iron_chain",
        other => other,
    };
    format!("{hash}{namespace}{path}")
}

fn attribute_name(name: &str) -> String {
    ["generic.", "player.", "zombie."]
        .iter()
        .fold(name.to_owned(), |n, prefix| n.replacen(prefix, "", 1))
}

fn tag_registry(dir: &str) -> &str {
    match dir {
        "blocks" => "block",
        "items" => "item",
        "fluids" => "fluid",
        "entity_types" => "entity_type",
        "game_events" => "game_event",
        other => other,
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

const SYNCED: &[&str] = &[
    "worldgen/biome",
    "chat_type",
    "trim_pattern",
    "trim_material",
    "wolf_variant",
    "wolf_sound_variant",
    "pig_variant",
    "pig_sound_variant",
    "frog_variant",
    "cat_variant",
    "cat_sound_variant",
    "cow_variant",
    "cow_sound_variant",
    "chicken_variant",
    "chicken_sound_variant",
    "zombie_nautilus_variant",
    "painting_variant",
    "dimension_type",
    "damage_type",
    "jukebox_song",
    "banner_pattern",
    "instrument",
    "enchantment",
    "timeline",
    "dialog",
    "world_clock",
    "test_environment",
    "test_instance",
    "sulfur_cube_archetype",
    "decorated_pot_pattern",
    "block_transformer",
    "worldgen/block_state_provider",
];

fn collect_entries(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_entries(&path, &format!("{prefix}{file_name}/"), out);
        } else if let Some(stem) = file_name.strip_suffix(".json") {
            out.push(format!("{prefix}{stem}"));
        }
    }
}

fn collect_tag_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_tag_files(&path, &format!("{prefix}{file_name}/"), out);
        } else if let Some(stem) = file_name.strip_suffix(".json") {
            out.push((format!("{prefix}{stem}"), path));
        }
    }
}

fn resolve_tag(
    reg: &str,
    tag: &str,
    raw: &BTreeMap<(String, String), Vec<String>>,
    seen: &mut Vec<String>,
    out: &mut std::collections::BTreeSet<String>,
) {
    if seen.iter().any(|s| s == tag) {
        return;
    }
    seen.push(tag.to_owned());
    let Some(values) = raw.get(&(reg.to_owned(), tag.to_owned())) else {
        return;
    };
    for v in values {
        if let Some(inner) = v.strip_prefix('#') {
            resolve_tag(reg, inner, raw, seen, out);
        } else {
            out.insert(v.clone());
        }
    }
}

fn tag_table(base: &Path) -> String {
    let root = base.join("data/minecraft/tags");
    let mut files = Vec::new();
    collect_tag_files(&root, "", &mut files);
    let mut raw: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (rel, path) in files {
        let (reg, tag) = if let Some(rest) = rel.strip_prefix("worldgen/") {
            match rest.split_once('/') {
                Some((r, t)) => (format!("worldgen/{r}"), t.to_owned()),
                None => continue,
            }
        } else {
            match rel.split_once('/') {
                Some((r, t)) => (tag_registry(r).to_owned(), t.to_owned()),
                None => continue,
            }
        };
        let Some(v) = read_json(&path) else { continue };
        let mut values = Vec::new();
        if let Some(a) = v.get("values").and_then(|x| x.as_array()) {
            for e in a {
                if let Some(s) = e.as_str() {
                    values.push(current_name(s));
                } else if let Some(s) = e.get("id").and_then(|x| x.as_str()) {
                    values.push(current_name(s));
                }
            }
        }
        raw.insert((reg, format!("minecraft:{tag}")), values);
    }
    let mut by_reg: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ((reg, tag), _) in &raw {
        let mut set = std::collections::BTreeSet::new();
        let mut seen = Vec::new();
        resolve_tag(reg, tag, &raw, &mut seen, &mut set);
        let list: Vec<String> = set.iter().map(|e| q(e)).collect();
        by_reg.entry(reg.clone()).or_default().push(format!(
            "({}, &[{}] as &[&str])",
            q(tag),
            list.join(",")
        ));
    }
    let items: Vec<String> = by_reg
        .iter()
        .map(|(r, t)| format!("({}, &[{}] as &[(&str, &[&str])])", q(r), t.join(",")))
        .collect();
    format!("&[{}]", items.join(","))
}

fn q(s: &str) -> String {
    format!("{s:?}")
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RZMC_DATA_DIR");
    println!("cargo:rerun-if-env-changed=WASHI_DATA_DIR");
    let data_root =
        match std::env::var("RZMC_DATA_DIR").or_else(|_| std::env::var("WASHI_DATA_DIR")) {
            Ok(p) => PathBuf::from(p),
            Err(_) => root.join(".cache/data"),
        };
    let mut out = String::new();
    let mut version_items = Vec::new();
    for (protocol, dir) in VERSIONS {
        let base = data_root.join(dir).join("generated");
        let reports = base.join("reports");
        for f in ["packets.json", "registries.json", "blocks.json"] {
            println!("cargo:rerun-if-changed={}", reports.join(f).display());
        }
        println!(
            "cargo:rerun-if-changed={}",
            base.join("extracted/entities.json").display()
        );
        let mut packets = read_json(&reports.join("packets.json"));
        if packets.is_none() && *protocol == 766 {
            let newer = data_root.join("1.21.1/generated/reports/packets.json");
            packets = read_json(&newer).map(without_1_21_packets);
        }
        let (Some(packets), Some(regs), Some(blocks)) = (
            packets,
            read_json(&reports.join("registries.json")),
            read_json(&reports.join("blocks.json")),
        ) else {
            continue;
        };
        let entities = read_json(&base.join("extracted/entities.json"));
        let id = format!("V{protocol}");
        let mut pk_items = Vec::new();
        for phase in ["handshake", "status", "login", "configuration", "play"] {
            for dir in ["clientbound", "serverbound"] {
                let mut table: BTreeMap<i64, String> = BTreeMap::new();
                if let Some(obj) = packets
                    .get(phase)
                    .and_then(|p| p.get(dir))
                    .and_then(|p| p.as_object())
                {
                    for (name, v) in obj {
                        if let Some(n) = v.get("protocol_id").and_then(|x| x.as_i64()) {
                            table.insert(n, name.trim_start_matches("minecraft:").to_owned());
                        }
                    }
                }
                let max = table.keys().next_back().map(|m| m + 1).unwrap_or(0);
                let mut arr = String::new();
                for i in 0..max {
                    let _ = write!(
                        arr,
                        "{},",
                        q(table.get(&i).map(|s| s.as_str()).unwrap_or(""))
                    );
                }
                pk_items.push(format!("&[{arr}] as &[&str]"));
            }
        }
        let _ = writeln!(
            out,
            "static {id}_PACKETS: [&[&str]; 10] = [{}];",
            pk_items.join(",")
        );

        let mut reg_items = Vec::new();
        if let Some(obj) = regs.as_object() {
            for (rname, rv) in obj {
                let Some(entries) = rv.get("entries").and_then(|e| e.as_object()) else {
                    continue;
                };
                let mut table: BTreeMap<i64, String> = BTreeMap::new();
                for (name, v) in entries {
                    if let Some(n) = v.get("protocol_id").and_then(|x| x.as_i64()) {
                        table.insert(
                            n,
                            if rname == "minecraft:attribute" {
                                attribute_name(name)
                            } else {
                                current_name(name)
                            },
                        );
                    }
                }
                let max = table.keys().next_back().map(|m| m + 1).unwrap_or(0);
                let mut arr = String::new();
                for i in 0..max {
                    let _ = write!(
                        arr,
                        "{},",
                        q(table.get(&i).map(String::as_str).unwrap_or(""))
                    );
                }
                reg_items.push(format!(
                    "({}, &[{arr}] as &[&str])",
                    q(rname.trim_start_matches("minecraft:"))
                ));
            }
        }
        let _ = writeln!(
            out,
            "static {id}_REGISTRIES: &[(&str, &[&str])] = &[{}];",
            reg_items.join(",")
        );

        let mut block_rows: Vec<(i64, String)> = Vec::new();
        if let Some(obj) = blocks.as_object() {
            for (bname, bv) in obj {
                let mut props = String::new();
                if let Some(po) = bv.get("properties").and_then(|p| p.as_object()) {
                    for (pn, pvals) in po {
                        let vals: Vec<String> = pvals
                            .as_array()
                            .map(|a| a.iter().filter_map(|x| x.as_str()).map(q).collect())
                            .unwrap_or_default();
                        let _ = write!(props, "({},&[{}] as &[&str]),", q(pn), vals.join(","));
                    }
                }
                let states = bv
                    .get("states")
                    .and_then(|s| s.as_array())
                    .cloned()
                    .unwrap_or_default();
                let first = states
                    .iter()
                    .filter_map(|s| s.get("id").and_then(|x| x.as_i64()))
                    .min()
                    .unwrap_or(0);
                let default = states
                    .iter()
                    .find(|s| s.get("default").and_then(|d| d.as_bool()).unwrap_or(false))
                    .and_then(|s| s.get("id").and_then(|x| x.as_i64()))
                    .unwrap_or(first);
                block_rows.push((
                    first,
                    format!(
                        "({},{first},{},&[{props}] as &[(&str,&[&str])],{})",
                        q(current_name(bname).trim_start_matches("minecraft:")),
                        default - first,
                        states.len()
                    ),
                ));
            }
        }
        block_rows.sort_by_key(|r| r.0);
        let rows: Vec<String> = block_rows.into_iter().map(|r| r.1).collect();
        let _ = writeln!(
            out,
            "static {id}_BLOCKS: &[(&str, u32, u32, &[(&str, &[&str])], u32)] = &[{}];",
            rows.join(",")
        );

        let mut synced_items = Vec::new();
        for reg in SYNCED {
            let dir = base.join("data/minecraft").join(reg);
            if !dir.is_dir() {
                continue;
            }
            let mut entries = Vec::new();
            collect_entries(&dir, "", &mut entries);
            entries.sort();
            let list: Vec<String> = entries.iter().map(|e| q(e)).collect();
            synced_items.push(format!("({}, &[{}] as &[&str])", q(reg), list.join(",")));
        }
        let _ = writeln!(
            out,
            "static {id}_SYNCED: &[(&str, &[&str])] = &[{}];",
            synced_items.join(",")
        );

        println!(
            "cargo:rerun-if-changed={}",
            base.join("data/minecraft/tags").display()
        );
        let _ = writeln!(
            out,
            "static {id}_TAGS: &[(&str, &[(&str, &[&str])])] = {};",
            tag_table(&base)
        );

        let mut serializers = Vec::new();
        let mut chains = Vec::new();
        if let Some(e) = &entities {
            if let Some(s) = e.get("serializers").and_then(|s| s.as_array()) {
                serializers = s.iter().filter_map(|x| x.as_str()).map(q).collect();
            }
            let classes = e.get("classes").and_then(|c| c.as_object());
            if let (Some(classes), Some(types)) =
                (classes, e.get("entity_types").and_then(|t| t.as_array()))
            {
                for t in types {
                    let Some(name) = t.get("name").and_then(|n| n.as_str()) else {
                        continue;
                    };
                    let chain: Vec<&str> = t
                        .get("class_chain")
                        .and_then(|c| c.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                        .unwrap_or_default();
                    let mut fields = String::new();
                    for cls in chain.iter().rev() {
                        let Some(td) = classes
                            .get(*cls)
                            .and_then(|c| c.get("tracked_data"))
                            .and_then(|d| d.as_array())
                        else {
                            continue;
                        };
                        for f in td {
                            let (Some(field), Some(idx), Some(ser)) = (
                                f.get("field").and_then(|x| x.as_str()),
                                f.get("id").and_then(|x| x.as_i64()),
                                f.get("serializer").and_then(|x| x.as_str()),
                            ) else {
                                continue;
                            };
                            let _ = write!(fields, "({},{idx}u8,{}),", q(field), q(ser));
                        }
                    }
                    let parents: Vec<String> = chain
                        .iter()
                        .map(|c| q(c.rsplit('.').next().unwrap_or(c)))
                        .collect();
                    chains.push(format!(
                        "({},&[{fields}] as &[(&str,u8,&str)],&[{}] as &[&str])",
                        q(name.trim_start_matches("minecraft:")),
                        parents.join(",")
                    ));
                }
            }
        }
        let _ = writeln!(
            out,
            "static {id}_SERIALIZERS: &[&str] = &[{}];",
            serializers.join(",")
        );
        let _ = writeln!(
            out,
            "static {id}_ENTITIES: &[(&str, &[(&str, u8, &str)], &[&str])] = &[{}];",
            chains.join(",")
        );
        version_items.push(format!(
            "VersionData {{ protocol: {protocol}, packets: &{id}_PACKETS, registries: {id}_REGISTRIES, synced: {id}_SYNCED, blocks: {id}_BLOCKS, serializers: {id}_SERIALIZERS, tags: {id}_TAGS, entities: {id}_ENTITIES }}"
        ));
    }
    let _ = writeln!(
        out,
        "pub static DATA_PRESENT: bool = {};",
        version_items.len() == VERSIONS.len()
    );
    let _ = writeln!(
        out,
        "pub static VERSION_DATA: &[VersionData] = &[{}];",
        version_items.join(",")
    );
    fs::write(out_dir.join("tables.rs"), out).unwrap();
}
