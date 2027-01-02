use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;

const ENTITY_CATEGORIES: &[&str] = &[
    "monster",
    "creature",
    "ambient",
    "axolotls",
    "underground_water_creature",
    "water_creature",
    "water_ambient",
    "misc",
];
const SPAWN_PLACEMENTS: &[&str] = &["on_ground", "in_water", "no_restrictions", "in_lava", "unknown"];
const HEIGHTMAPS: &[&str] = &[
    "world_surface_wg",
    "world_surface",
    "ocean_floor_wg",
    "ocean_floor",
    "motion_blocking",
    "motion_blocking_no_leaves",
];
const RARITIES: &[&str] = &["common", "uncommon", "rare", "epic"];
const EQUIP_SLOTS: &[&str] = &["none", "mainhand", "offhand", "feet", "legs", "chest", "head", "body", "saddle"];
const EFFECT_CATEGORIES: &[&str] = &["beneficial", "harmful", "neutral"];
const OPERATIONS: &[&str] = &["add_value", "add_multiplied_base", "add_multiplied_total"];
const SENTIMENTS: &[&str] = &["positive", "neutral", "negative"];
const FLAG_NAMES: &[&str] = &[
    "air",
    "solid",
    "liquid",
    "replaceable",
    "random_ticks",
    "redstone_conductor",
    "signal_source",
    "analog_output",
    "requires_correct_tool",
    "propagates_skylight_down",
    "can_occlude",
    "use_shape_for_light_occlusion",
    "full_collision_block",
    "solid_render",
    "large_collision_shape",
    "suffocating",
    "ignited_by_lava",
    "has_block_entity",
    "emissive_rendering",
    "path_land",
    "path_water",
    "path_air",
    "light_permeable",
    "has_offset_function",
    "view_blocking",
    "has_fluid",
    "is_source_fluid",
];
const CHUNK_TYPES: &[&str] = &["protochunk", "levelchunk"];

struct Names {
    list: Vec<String>,
}

impl Names {
    fn new(canonical: &[&str]) -> Names {
        Names {
            list: canonical.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn id(&mut self, name: &str) -> usize {
        if let Some(i) = self.list.iter().position(|n| n == name) {
            return i;
        }
        self.list.push(name.to_string());
        self.list.len() - 1
    }

    fn emit(&self, out: &mut String, const_name: &str) {
        writeln!(out, "pub static {const_name}: [&str; {}] = {:?};", self.list.len(), self.list).unwrap();
    }
}

fn read(dir: &Path, name: &str) -> Option<Value> {
    let text = fs::read_to_string(dir.join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

fn f32s(v: &Value) -> String {
    format!("{:?}", v.as_f64().unwrap_or(0.0) as f32)
}

fn f64s(v: &Value) -> String {
    format!("{:?}", v.as_f64().unwrap_or(0.0))
}

fn u(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_i64().map(|i| i.max(0) as u64)).unwrap_or(0)
}

fn flag_const(name: &str) -> String {
    name.to_ascii_uppercase()
}

fn array_lines<T: std::fmt::Display>(out: &mut String, name: &str, ty: &str, items: &[T]) {
    writeln!(out, "pub static {name}: [{ty}; {}] = [", items.len()).unwrap();
    for chunk in items.chunks(8) {
        let line: Vec<String> = chunk.iter().map(|i| i.to_string()).collect();
        writeln!(out, "{},", line.join(", ")).unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn name_to_id(v: &Value, key: &str) -> HashMap<String, u64> {
    let mut m = HashMap::new();
    if let Some(arr) = v[key].as_array() {
        for e in arr {
            if let (Some(n), Some(i)) = (e["name"].as_str(), e["id"].as_u64()) {
                m.insert(n.to_string(), i);
            }
        }
    }
    m
}

pub fn generate(dir: &Path, block_names: &[String]) -> String {
    let mut out = String::new();
    let blocks = read(dir, "blocks.json");
    let Some(blocks) = blocks else {
        writeln!(out, "pub const AVAILABLE: bool = false;").unwrap();
        writeln!(
            out,
            "pub const MISSING_MESSAGE: &str = {:?};",
            "extracted data missing; run `cargo run -p xtask -- extract --versions 26.3`"
        )
        .unwrap();
        emit_empty(&mut out);
        return out;
    };
    writeln!(out, "pub const AVAILABLE: bool = true;").unwrap();
    writeln!(out, "pub const MISSING_MESSAGE: &str = \"\";").unwrap();
    gen_blocks(&mut out, &blocks, block_names, dir);
    let items = read(dir, "items.json");
    let sounds = read(dir, "sounds.json");
    let sound_ids = sounds
        .as_ref()
        .map(|s| name_to_id(s, "sounds"))
        .unwrap_or_default();
    let attributes = read(dir, "attributes.json");
    let attr_ids = attributes
        .as_ref()
        .map(|s| name_to_id(s, "attributes"))
        .unwrap_or_default();
    let item_ids = items
        .as_ref()
        .map(|s| name_to_id(s, "items"))
        .unwrap_or_default();
    gen_sound_types(&mut out, &blocks, &sound_ids);
    gen_items(&mut out, items.as_ref(), dir.parent().map(|p| p.join("data/minecraft/context_int_provider")));
    gen_entities(&mut out, read(dir, "entities.json").as_ref(), &attr_ids);
    gen_fluids(&mut out, read(dir, "fluids.json").as_ref(), &item_ids);
    gen_game_rules(&mut out, read(dir, "game_rules.json").as_ref());
    gen_effects(&mut out, read(dir, "effects.json").as_ref(), &attr_ids);
    gen_attributes(&mut out, attributes.as_ref());
    gen_sounds(&mut out, sounds.as_ref());
    gen_particles(&mut out, read(dir, "particles.json").as_ref());
    gen_game_events(&mut out, read(dir, "game_events.json").as_ref());
    gen_poi(&mut out, read(dir, "poi_villagers.json").as_ref());
    gen_chunk_status(&mut out, read(dir, "chunk_status.json").as_ref());
    gen_menus(&mut out, read(dir, "menus_stats.json").as_ref());
    let block_ids: HashMap<&str, usize> = block_names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    gen_block_entities(&mut out, read(dir, "block_entities.json").as_ref(), &block_ids);
    gen_transforms(&mut out, read(dir, "transformations.json").as_ref(), &block_ids);
    gen_colors(&mut out, read(dir, "colors.json").as_ref());
    gen_components(&mut out, read(dir, "data_components.json").as_ref());
    out
}

fn emit_empty(out: &mut String) {
    let tables: &[(&str, &str)] = &[
        ("STATE_PROPS_TABLE", "StateProps"),
        ("STATE_SHAPES_TABLE", "StateShapes"),
        ("SHAPE_RANGES", "ShapeRange"),
        ("BLOCK_INFO", "BlockInfo"),
        ("SOUND_TYPES", "SoundTypeInfo"),
        ("ITEM_INFO", "ItemInfo"),
        ("ENTITY_INFO", "EntityInfo"),
        ("ENTITY_ATTRIBUTES", "EntityAttribute"),
        ("TRACKED_FIELDS", "TrackedField"),
        ("FLUID_INFO", "FluidInfo"),
        ("FLUID_STATES", "FluidStateInfo"),
        ("GAME_RULES", "GameRuleInfo"),
        ("EFFECT_INFO", "EffectInfo"),
        ("EFFECT_MODIFIERS", "EffectModifier"),
        ("ATTRIBUTE_INFO", "AttributeInfo"),
        ("PARTICLE_INFO", "ParticleInfo"),
        ("POI_INFO", "PoiInfo"),
        ("CHUNK_STATUSES", "ChunkStatusInfo"),
        ("BLOCK_ENTITY_INFO", "BlockEntityInfo"),
        ("DYE_INFO", "DyeInfo"),
        ("COMPONENT_TYPE_INFO", "ComponentTypeInfo"),
    ];
    for (n, t) in tables {
        writeln!(out, "pub static {n}: [{t}; 0] = [];").unwrap();
    }
    let others: &[(&str, &str)] = &[
        ("STATE_PROPS_INDEX", "u16"),
        ("STATE_SHAPES_INDEX", "u16"),
        ("POI_STATES", "u16"),
        ("BLOCK_ENTITY_BLOCKS", "u16"),
        ("SOUND_FIXED_RANGE_IDS", "u16"),
        ("GAME_EVENT_RADIUS", "u8"),
        ("MAP_COLOR_RGB", "u32"),
    ];
    for (n, t) in others {
        writeln!(out, "pub static {n}: [{t}; 0] = [];").unwrap();
    }
    writeln!(out, "pub static SHAPE_BOXES: [[f64; 6]; 0] = [];").unwrap();
    writeln!(out, "pub static SOUND_FIXED_RANGES: [f32; 0] = [];").unwrap();
    writeln!(out, "pub static OXIDATION_NEXT: [(u16, u16); 0] = [];").unwrap();
    writeln!(out, "pub static WAXABLES: [(u16, u16); 0] = [];").unwrap();
    writeln!(out, "pub static FLOWER_POTS: [(u16, u16); 0] = [];").unwrap();
    writeln!(out, "pub static MENUS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static SERIALIZERS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static INSTRUMENTS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static ITEM_FUELS: [(u16, u16); 0] = [];").unwrap();
    writeln!(out, "pub static ITEM_COMPOSTABLES: [(u16, u8); 0] = [];").unwrap();
    writeln!(out, "pub static ENTITY_CATEGORIES: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static SPAWN_PLACEMENTS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static HEIGHTMAPS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static RARITIES: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static EQUIP_SLOTS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static EFFECT_CATEGORIES: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static OPERATIONS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static SENTIMENTS: [&str; 0] = [];").unwrap();
    writeln!(out, "pub static CHUNK_TYPES: [&str; 0] = [];").unwrap();
    writeln!(out, "pub const STATE_COUNT: usize = 0;").unwrap();
    writeln!(out, "pub const BLOCK_STATE_FLAG_COUNT: usize = {};", FLAG_NAMES.len()).unwrap();
    writeln!(out, "pub mod flag {{").unwrap();
    for (i, f) in FLAG_NAMES.iter().enumerate() {
        writeln!(out, "pub const {}: u32 = 1 << {i};", flag_const(f)).unwrap();
    }
    writeln!(out, "}}").unwrap();
    emit_accessors(out);
}

fn emit_accessors(out: &mut String) {
    out.push_str(
        r#"
pub fn state_props(state: u32) -> Option<&'static StateProps> {
    let i = *STATE_PROPS_INDEX.get(state as usize)? as usize;
    STATE_PROPS_TABLE.get(i)
}

pub fn state_shapes(state: u32) -> Option<&'static StateShapes> {
    let i = *STATE_SHAPES_INDEX.get(state as usize)? as usize;
    STATE_SHAPES_TABLE.get(i)
}

pub fn shape(index: u16) -> &'static [[f64; 6]] {
    match SHAPE_RANGES.get(index as usize) {
        Some(r) => &SHAPE_BOXES[r.start as usize..r.start as usize + r.len as usize],
        None => &[],
    }
}

pub fn block_info(block: u32) -> Option<&'static BlockInfo> {
    BLOCK_INFO.get(block as usize)
}

pub fn item_info(item: u32) -> Option<&'static ItemInfo> {
    ITEM_INFO.get(item as usize)
}

pub fn entity_info(entity: u32) -> Option<&'static EntityInfo> {
    ENTITY_INFO.get(entity as usize)
}

pub fn entity_attributes(entity: u32) -> &'static [EntityAttribute] {
    match ENTITY_INFO.get(entity as usize) {
        Some(e) => &ENTITY_ATTRIBUTES[e.attributes_start as usize..e.attributes_start as usize + e.attributes_len as usize],
        None => &[],
    }
}

pub fn entity_tracked(entity: u32) -> &'static [TrackedField] {
    match ENTITY_INFO.get(entity as usize) {
        Some(e) => &TRACKED_FIELDS[e.tracked_start as usize..e.tracked_start as usize + e.tracked_len as usize],
        None => &[],
    }
}

pub fn fluid_info(fluid: u32) -> Option<&'static FluidInfo> {
    FLUID_INFO.get(fluid as usize)
}

pub fn fluid_state(id: u32) -> Option<&'static FluidStateInfo> {
    FLUID_STATES.get(id as usize)
}

pub fn effect_modifiers(effect: u32) -> &'static [EffectModifier] {
    match EFFECT_INFO.get(effect as usize) {
        Some(e) => &EFFECT_MODIFIERS[e.modifiers_start as usize..e.modifiers_start as usize + e.modifiers_len as usize],
        None => &[],
    }
}

pub fn poi_states(poi: usize) -> &'static [u16] {
    match POI_INFO.get(poi) {
        Some(p) => &POI_STATES[p.states_start as usize..p.states_start as usize + p.states_len as usize],
        None => &[],
    }
}

pub fn block_entity_blocks(index: usize) -> &'static [u16] {
    match BLOCK_ENTITY_INFO.get(index) {
        Some(b) => &BLOCK_ENTITY_BLOCKS[b.blocks_start as usize..b.blocks_start as usize + b.blocks_len as usize],
        None => &[],
    }
}

pub fn sound_fixed_range(sound: u16) -> Option<f32> {
    SOUND_FIXED_RANGE_IDS
        .binary_search(&sound)
        .ok()
        .map(|i| SOUND_FIXED_RANGES[i])
}

pub fn game_event_radius(event: usize) -> Option<u8> {
    GAME_EVENT_RADIUS.get(event).copied()
}

pub fn oxidation_next(block: u16) -> Option<u16> {
    OXIDATION_NEXT.iter().find(|p| p.0 == block).map(|p| p.1)
}

pub fn waxed(block: u16) -> Option<u16> {
    WAXABLES.iter().find(|p| p.0 == block).map(|p| p.1)
}

pub fn flower_pot_for(content: u16) -> Option<u16> {
    FLOWER_POTS.iter().find(|p| p.1 == content).map(|p| p.0)
}

pub fn map_color_rgb(id: usize) -> Option<u32> {
    MAP_COLOR_RGB.get(id).copied()
}
"#,
    );
}

fn gen_blocks(out: &mut String, root: &Value, block_names: &[String], _dir: &Path) {
    let flag_names: Vec<&str> = root["flag_names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let fields: Vec<&str> = root["state_fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let col: HashMap<&str, usize> = fields.iter().enumerate().map(|(i, f)| (*f, i)).collect();
    writeln!(out, "pub mod flag {{").unwrap();
    for (i, f) in flag_names.iter().enumerate() {
        writeln!(out, "pub const {}: u32 = 1 << {i};", flag_const(f)).unwrap();
    }
    writeln!(out, "}}").unwrap();
    writeln!(out, "pub const BLOCK_STATE_FLAG_COUNT: usize = {};", flag_names.len()).unwrap();
    let blocks = root["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), block_names.len(), "extracted block count differs from registry");
    for (i, b) in blocks.iter().enumerate() {
        assert_eq!(b["name"].as_str().unwrap(), block_names[i], "extracted block order differs at {i}");
    }
    let shapes = root["shapes"].as_array().unwrap();
    let mut ranges = Vec::new();
    let mut boxes: Vec<[f64; 6]> = Vec::new();
    for s in shapes {
        let list = s.as_array().unwrap();
        ranges.push((boxes.len(), list.len()));
        for bx in list {
            let a = bx.as_array().unwrap();
            let mut arr = [0.0; 6];
            for (k, v) in a.iter().enumerate() {
                arr[k] = v.as_f64().unwrap();
            }
            boxes.push(arr);
        }
    }
    writeln!(out, "pub static SHAPE_RANGES: [ShapeRange; {}] = [", ranges.len()).unwrap();
    for (s, l) in &ranges {
        writeln!(out, "ShapeRange {{ start: {s}, len: {l} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static SHAPE_BOXES: [[f64; 6]; {}] = [", boxes.len()).unwrap();
    for b in &boxes {
        writeln!(
            out,
            "[{:?}, {:?}, {:?}, {:?}, {:?}, {:?}],",
            b[0], b[1], b[2], b[3], b[4], b[5]
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    let shape_idx = |v: &Value| -> u16 {
        match v.as_i64() {
            Some(i) if i >= 0 => i as u16,
            _ => u16::MAX,
        }
    };
    let mut props_set: BTreeMap<String, usize> = BTreeMap::new();
    let mut props_list: Vec<String> = Vec::new();
    let mut shapes_set: BTreeMap<String, usize> = BTreeMap::new();
    let mut shapes_list: Vec<String> = Vec::new();
    let mut props_index: Vec<usize> = Vec::new();
    let mut shapes_index: Vec<usize> = Vec::new();
    for b in blocks {
        for s in b["states"].as_array().unwrap() {
            let g = |name: &str| &s[col[name]];
            let p = format!(
                "StateProps {{ flags: {}, luminance: {}, light_dampening: {}, push_reaction: {}, instrument: {}, map_color: {}, fluid_state: {}, hardness: {} }}",
                u(g("flags")),
                u(g("luminance")),
                u(g("light_dampening")),
                u(g("push_reaction")),
                u(g("instrument")),
                u(g("map_color")),
                u(g("fluid_state")),
                f32s(g("hardness"))
            );
            let next = props_list.len();
            let pi = *props_set.entry(p.clone()).or_insert_with(|| {
                props_list.push(p);
                next
            });
            props_index.push(pi);
            let sh = format!(
                "StateShapes {{ collision: {}, outline: {}, occlusion: {}, interaction: {}, visual: {}, support: {}, face_occlusion: [{}, {}, {}, {}, {}, {}], sturdy_full: {}, sturdy_center: {}, sturdy_rigid: {} }}",
                shape_idx(g("collision")),
                shape_idx(g("outline")),
                shape_idx(g("occlusion")),
                shape_idx(g("interaction")),
                shape_idx(g("visual")),
                shape_idx(g("support")),
                shape_idx(g("face_occlusion_down")),
                shape_idx(g("face_occlusion_up")),
                shape_idx(g("face_occlusion_north")),
                shape_idx(g("face_occlusion_south")),
                shape_idx(g("face_occlusion_west")),
                shape_idx(g("face_occlusion_east")),
                u(g("sturdy_full")),
                u(g("sturdy_center")),
                u(g("sturdy_rigid"))
            );
            let next = shapes_list.len();
            let si = *shapes_set.entry(sh.clone()).or_insert_with(|| {
                shapes_list.push(sh);
                next
            });
            shapes_index.push(si);
        }
    }
    writeln!(out, "pub const STATE_COUNT: usize = {};", props_index.len()).unwrap();
    writeln!(out, "pub static STATE_PROPS_TABLE: [StateProps; {}] = [", props_list.len()).unwrap();
    for p in &props_list {
        writeln!(out, "{p},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static STATE_SHAPES_TABLE: [StateShapes; {}] = [", shapes_list.len()).unwrap();
    for p in &shapes_list {
        writeln!(out, "{p},").unwrap();
    }
    writeln!(out, "];").unwrap();
    array_lines(out, "STATE_PROPS_INDEX", "u16", &props_index);
    array_lines(out, "STATE_SHAPES_INDEX", "u16", &shapes_index);
    writeln!(out, "pub static BLOCK_INFO: [BlockInfo; {}] = [", blocks.len()).unwrap();
    for b in blocks {
        let item = b["item_id"].as_u64().map(|i| i.to_string()).unwrap_or_else(|| "NONE_U16".into());
        let (ignite, burn) = match b["ignite_odds"].as_i64() {
            Some(i) => (i.to_string(), b["burn_odds"].as_i64().unwrap_or(0).to_string()),
            None => ("NONE_I16".to_string(), "NONE_I16".to_string()),
        };
        let h = b["offset_max_horizontal"].as_f64().unwrap_or(0.0);
        let v = b["offset_max_vertical"].as_f64().unwrap_or(0.0);
        let kind = if v > 0.0 {
            2
        } else if h > 0.0 {
            1
        } else {
            0
        };
        writeln!(
            out,
            "BlockInfo {{ hardness: {}, explosion_resistance: {}, friction: {}, speed_factor: {}, jump_factor: {}, sound_type: {}, item: {item}, ignite_odds: {ignite}, burn_odds: {burn}, offset_kind: {kind}, offset_max_horizontal: {}, offset_max_vertical: {}, dynamic_shape: {} }},",
            f32s(&b["hardness"]),
            f32s(&b["explosion_resistance"]),
            f32s(&b["friction"]),
            f32s(&b["speed_factor"]),
            f32s(&b["jump_factor"]),
            u(&b["sound_type"]),
            f32s(&b["offset_max_horizontal"]),
            f32s(&b["offset_max_vertical"]),
            b["dynamic_shape"].as_bool().unwrap_or(false)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    let instruments: Vec<String> = root["instruments"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_string()).collect())
        .unwrap_or_default();
    writeln!(out, "pub static INSTRUMENTS: [&str; {}] = {:?};", instruments.len(), instruments).unwrap();
    emit_accessors(out);
}

fn gen_sound_types(out: &mut String, blocks: &Value, sound_ids: &HashMap<String, u64>) {
    let types = blocks["sound_types"].as_array().unwrap();
    let id = |v: &Value| -> u64 { sound_ids.get(v.as_str().unwrap_or("")).copied().unwrap_or(65535) };
    writeln!(out, "pub static SOUND_TYPES: [SoundTypeInfo; {}] = [", types.len()).unwrap();
    for t in types {
        writeln!(
            out,
            "SoundTypeInfo {{ name: {:?}, volume: {}, pitch: {}, break_sound: {}, step_sound: {}, place_sound: {}, hit_sound: {}, fall_sound: {} }},",
            t["name"].as_str().unwrap(),
            f32s(&t["volume"]),
            f32s(&t["pitch"]),
            id(&t["break"]),
            id(&t["step"]),
            id(&t["place"]),
            id(&t["hit"]),
            id(&t["fall"])
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn provider_json(base: &Option<std::path::PathBuf>, id: &str) -> Option<Value> {
    let rel = id.strip_prefix("minecraft:")?;
    let text = fs::read_to_string(base.as_ref()?.join(format!("{rel}.json"))).ok()?;
    serde_json::from_str(&text).ok()
}

fn burn_ticks(base: &Option<std::path::PathBuf>, id: &str) -> u64 {
    let Some(v) = provider_json(base, id) else {
        return 0;
    };
    if let Some(n) = v.as_u64() {
        return n;
    }
    let left = v["left"].as_u64().unwrap_or(0);
    let right = match v["right"]["on_false"].as_str() {
        Some(r) => provider_json(base, r).and_then(|x| x.as_u64()).unwrap_or(1),
        None => v["right"].as_u64().unwrap_or(1),
    };
    left / right.max(1)
}

fn compost_percent(base: &Option<std::path::PathBuf>, id: &str) -> u64 {
    let Some(v) = provider_json(base, id) else {
        return 0;
    };
    if let Some(n) = v.as_u64() {
        return n * 100;
    }
    let dist = v["default"]["distribution"].as_array();
    let Some(dist) = dist else {
        return 0;
    };
    let total: u64 = dist.iter().map(|d| d["weight"].as_u64().unwrap_or(0)).sum();
    let hit: u64 = dist
        .iter()
        .filter(|d| d["data"].as_u64() == Some(1))
        .map(|d| d["weight"].as_u64().unwrap_or(0))
        .sum();
    if total == 0 { 0 } else { hit * 100 / total }
}

fn gen_items(out: &mut String, root: Option<&Value>, providers: Option<std::path::PathBuf>) {
    let mut rarities = Names::new(RARITIES);
    let mut slots = Names::new(EQUIP_SLOTS);
    let mut fuels = Vec::new();
    let mut compost = Vec::new();
    let items = root.and_then(|r| r["items"].as_array()).cloned().unwrap_or_default();
    writeln!(out, "pub static ITEM_INFO: [ItemInfo; {}] = [", items.len()).unwrap();
    for it in &items {
        let comps = &it["components"];
        let food = &comps["minecraft:food"];
        let has_food = food.is_object();
        let slot = comps["minecraft:equippable"]["slot"].as_str().map(|s| slots.id(s)).unwrap_or(0);
        let block = it["block_id"].as_u64().map(|b| b.to_string()).unwrap_or_else(|| "NONE_U16".into());
        let id = it["id"].as_u64().unwrap();
        if let Some(p) = comps["minecraft:cooking_fuel"]["burn_time"].as_str() {
            fuels.push((id, burn_ticks(&providers, p)));
        }
        if let Some(p) = comps["minecraft:compostable"]["layers"].as_str() {
            compost.push((id, compost_percent(&providers, p)));
        }
        writeln!(
            out,
            "ItemInfo {{ max_stack_size: {}, rarity: {}, max_damage: {}, block: {block}, food_nutrition: {}, food_saturation: {}, food_always_edible: {}, equip_slot: {slot}, food: {has_food} }},",
            u(&it["max_stack_size"]),
            rarities.id(it["rarity"].as_str().unwrap_or("common")),
            u(&it["max_damage"]),
            u(&food["nutrition"]),
            f32s(&food["saturation"]),
            food["can_always_eat"].as_bool().unwrap_or(false)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    rarities.emit(out, "RARITIES");
    slots.emit(out, "EQUIP_SLOTS");
    writeln!(out, "pub static ITEM_FUELS: [(u16, u16); {}] = [", fuels.len()).unwrap();
    for (i, p) in &fuels {
        writeln!(out, "({i}, {p}),").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static ITEM_COMPOSTABLES: [(u16, u8); {}] = [", compost.len()).unwrap();
    for (i, p) in &compost {
        writeln!(out, "({i}, {p}),").unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn gen_entities(out: &mut String, root: Option<&Value>, attr_ids: &HashMap<String, u64>) {
    let mut categories = Names::new(ENTITY_CATEGORIES);
    let mut placements = Names::new(SPAWN_PLACEMENTS);
    let mut heightmaps = Names::new(HEIGHTMAPS);
    let empty = Vec::new();
    let types = root.and_then(|r| r["entity_types"].as_array()).unwrap_or(&empty);
    let classes = root.map(|r| &r["classes"]);
    let mut attrs: Vec<(u64, String)> = Vec::new();
    let mut tracked: Vec<(u64, u64)> = Vec::new();
    writeln!(out, "pub static ENTITY_INFO: [EntityInfo; {}] = [", types.len()).unwrap();
    for t in types {
        let attr_start = attrs.len();
        let mut list: Vec<(u64, f64)> = Vec::new();
        if let Some(o) = t["attributes"].as_object() {
            for (k, v) in o {
                if let Some(id) = attr_ids.get(k) {
                    list.push((*id, v.as_f64().unwrap_or(0.0)));
                }
            }
        }
        list.sort_by_key(|e| e.0);
        for (id, v) in &list {
            attrs.push((*id, format!("{v:?}")));
        }
        let tr_start = tracked.len();
        let mut fields: Vec<(u64, u64)> = Vec::new();
        if let (Some(chain), Some(classes)) = (t["class_chain"].as_array(), classes) {
            for c in chain.iter().rev() {
                if let Some(tr) = classes[c.as_str().unwrap()]["tracked_data"].as_array() {
                    for f in tr {
                        fields.push((u(&f["id"]), u(&f["serializer_id"])));
                    }
                }
            }
        }
        fields.sort();
        fields.dedup();
        tracked.extend(fields.iter());
        writeln!(
            out,
            "EntityInfo {{ width: {}, height: {}, eye_height: {}, fixed: {}, category: {}, fire_immune: {}, summonable: {}, serializable: {}, can_spawn_far_from_player: {}, client_tracking_range: {}, update_interval: {}, track_deltas: {}, spawn_placement: {}, spawn_heightmap: {}, attributes_start: {attr_start}, attributes_len: {}, tracked_start: {tr_start}, tracked_len: {} }},",
            f32s(&t["width"]),
            f32s(&t["height"]),
            f32s(&t["eye_height"]),
            t["fixed"].as_bool().unwrap_or(false),
            categories.id(t["category"].as_str().unwrap_or("misc")),
            t["fire_immune"].as_bool().unwrap_or(false),
            t["summonable"].as_bool().unwrap_or(false),
            t["serializable"].as_bool().unwrap_or(false),
            t["can_spawn_far_from_player"].as_bool().unwrap_or(false),
            u(&t["client_tracking_range"]),
            u(&t["update_interval"]),
            t["track_deltas"].as_bool().unwrap_or(false),
            placements.id(t["spawn_placement"].as_str().unwrap_or("unknown")),
            heightmaps.id(t["spawn_heightmap"].as_str().unwrap_or("motion_blocking")),
            list.len(),
            fields.len()
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static ENTITY_ATTRIBUTES: [EntityAttribute; {}] = [", attrs.len()).unwrap();
    for (id, v) in &attrs {
        writeln!(out, "EntityAttribute {{ attribute: {id}, base: {v} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static TRACKED_FIELDS: [TrackedField; {}] = [", tracked.len()).unwrap();
    for (id, s) in &tracked {
        writeln!(out, "TrackedField {{ id: {id}, serializer: {s} }},").unwrap();
    }
    writeln!(out, "];").unwrap();
    categories.emit(out, "ENTITY_CATEGORIES");
    placements.emit(out, "SPAWN_PLACEMENTS");
    heightmaps.emit(out, "HEIGHTMAPS");
    let sers: Vec<String> = root
        .and_then(|r| r["serializers"].as_array())
        .map(|a| a.iter().map(|v| v.as_str().unwrap().to_string()).collect())
        .unwrap_or_default();
    writeln!(out, "pub static SERIALIZERS: [&str; {}] = {:?};", sers.len(), sers).unwrap();
}

fn gen_fluids(out: &mut String, root: Option<&Value>, item_ids: &HashMap<String, u64>) {
    let empty = Vec::new();
    let fluids = root.and_then(|r| r["fluids"].as_array()).unwrap_or(&empty);
    let mut state_lines = Vec::new();
    writeln!(out, "pub static FLUID_INFO: [FluidInfo; {}] = [", fluids.len()).unwrap();
    for (fi, f) in fluids.iter().enumerate() {
        let start = state_lines.len();
        for s in f["states"].as_array().unwrap() {
            let falling = s["values"]["falling"].as_str() == Some("true");
            state_lines.push(format!(
                "FluidStateInfo {{ fluid: {fi}, amount: {}, source: {}, falling: {falling}, height: {}, explosion_resistance: {}, block_state: {} }}",
                u(&s["amount"]),
                s["source"].as_bool().unwrap_or(false),
                f32s(&s["height"]),
                f32s(&s["explosion_resistance"]),
                s["legacy_block_state"].as_u64().unwrap_or(0)
            ));
        }
        let bucket = f["bucket"]
            .as_str()
            .and_then(|b| item_ids.get(b))
            .map(|i| i.to_string())
            .unwrap_or_else(|| "NONE_U16".into());
        let drop = u(&f["getDropOff"]);
        let slope = u(&f["getSlopeFindDistance"]);
        writeln!(
            out,
            "FluidInfo {{ name: {:?}, tick_delay: {}, tick_delay_fast_lava: {}, drop_off: {drop}, drop_off_fast_lava: {}, slope_find_distance: {slope}, slope_find_distance_fast_lava: {}, states_start: {start}, states_len: {}, bucket: {bucket} }},",
            f["name"].as_str().unwrap(),
            u(&f["tick_delay_default"]),
            u(&f["tick_delay_fast_lava"]),
            u(&f["getDropOff_fast_lava"]),
            u(&f["getSlopeFindDistance_fast_lava"]),
            f["states"].as_array().unwrap().len()
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static FLUID_STATES: [FluidStateInfo; {}] = [", state_lines.len()).unwrap();
    for l in &state_lines {
        writeln!(out, "{l},").unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn gen_game_rules(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let rules = root.and_then(|r| r["game_rules"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static GAME_RULES: [GameRuleInfo; {}] = [", rules.len()).unwrap();
    for r in rules {
        let is_bool = matches!(r["type"].as_str(), Some("bool") | Some("boolean"));
        let default_int = if is_bool {
            if r["default"].as_str() == Some("true") { 1 } else { 0 }
        } else {
            r["default"].as_str().and_then(|s| s.parse::<i64>().ok()).unwrap_or(0)
        };
        writeln!(
            out,
            "GameRuleInfo {{ name: {:?}, category: {:?}, is_bool: {is_bool}, default_int: {default_int}, min: {}, max: {} }},",
            r["name"].as_str().unwrap(),
            r["category"].as_str().unwrap_or(""),
            r["min"].as_i64().unwrap_or(0),
            r["max"].as_i64().unwrap_or(0)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn gen_effects(out: &mut String, root: Option<&Value>, attr_ids: &HashMap<String, u64>) {
    let mut categories = Names::new(EFFECT_CATEGORIES);
    let mut ops = Names::new(OPERATIONS);
    let empty = Vec::new();
    let effects = root.and_then(|r| r["effects"].as_array()).unwrap_or(&empty);
    let mut mods = Vec::new();
    writeln!(out, "pub static EFFECT_INFO: [EffectInfo; {}] = [", effects.len()).unwrap();
    for e in effects {
        let start = mods.len();
        let mut n = 0;
        for m in e["attribute_modifiers"].as_array().unwrap() {
            if m["amplifier"].as_u64() != Some(0) {
                continue;
            }
            let attr = attr_ids.get(m["attribute"].as_str().unwrap()).copied().unwrap_or(65535);
            mods.push(format!(
                "EffectModifier {{ attribute: {attr}, id: {:?}, amount: {}, operation: {} }}",
                m["modifier_id"].as_str().unwrap(),
                f64s(&m["amount"]),
                ops.id(m["operation"].as_str().unwrap())
            ));
            n += 1;
        }
        writeln!(
            out,
            "EffectInfo {{ color: {}, category: {}, instantaneous: {}, modifiers_start: {start}, modifiers_len: {n} }},",
            u(&e["color"]),
            categories.id(e["category"].as_str().unwrap_or("neutral")),
            e["instantaneous"].as_bool().unwrap_or(false)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "pub static EFFECT_MODIFIERS: [EffectModifier; {}] = [", mods.len()).unwrap();
    for m in &mods {
        writeln!(out, "{m},").unwrap();
    }
    writeln!(out, "];").unwrap();
    categories.emit(out, "EFFECT_CATEGORIES");
    ops.emit(out, "OPERATIONS");
}

fn gen_attributes(out: &mut String, root: Option<&Value>) {
    let mut sentiments = Names::new(SENTIMENTS);
    let empty = Vec::new();
    let attrs = root.and_then(|r| r["attributes"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static ATTRIBUTE_INFO: [AttributeInfo; {}] = [", attrs.len()).unwrap();
    for a in attrs {
        let min = if a["min"].is_null() { "f64::NEG_INFINITY".to_string() } else { f64s(&a["min"]) };
        let max = if a["max"].is_null() { "f64::INFINITY".to_string() } else { f64s(&a["max"]) };
        writeln!(
            out,
            "AttributeInfo {{ default: {}, min: {min}, max: {max}, syncable: {}, sentiment: {} }},",
            f64s(&a["default"]),
            a["client_syncable"].as_bool().unwrap_or(false),
            sentiments.id(a["sentiment"].as_str().unwrap_or("neutral"))
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    sentiments.emit(out, "SENTIMENTS");
}

fn gen_sounds(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let sounds = root.and_then(|r| r["sounds"].as_array()).unwrap_or(&empty);
    let mut ids = Vec::new();
    let mut ranges = Vec::new();
    for s in sounds {
        if !s["fixed_range"].is_null() {
            ids.push(u(&s["id"]));
            ranges.push(f32s(&s["fixed_range"]));
        }
    }
    array_lines(out, "SOUND_FIXED_RANGE_IDS", "u16", &ids);
    array_lines(out, "SOUND_FIXED_RANGES", "f32", &ranges);
}

fn gen_particles(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["particles"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static PARTICLE_INFO: [ParticleInfo; {}] = [", list.len()).unwrap();
    for p in list {
        writeln!(
            out,
            "ParticleInfo {{ override_limiter: {}, simple: {} }},",
            p["override_limiter"].as_bool().unwrap_or(false),
            p["simple"].as_bool().unwrap_or(false)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn gen_game_events(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["game_events"].as_array()).unwrap_or(&empty);
    let radii: Vec<u64> = list.iter().map(|e| u(&e["notification_radius"])).collect();
    array_lines(out, "GAME_EVENT_RADIUS", "u8", &radii);
}

fn gen_poi(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["poi_types"].as_array()).unwrap_or(&empty);
    let mut states: Vec<u64> = Vec::new();
    writeln!(out, "pub static POI_INFO: [PoiInfo; {}] = [", list.len()).unwrap();
    for p in list {
        let start = states.len();
        for s in p["matching_states"].as_array().unwrap() {
            states.push(u(s));
        }
        writeln!(
            out,
            "PoiInfo {{ name: {:?}, max_tickets: {}, search_distance: {}, states_start: {start}, states_len: {} }},",
            p["name"].as_str().unwrap(),
            u(&p["max_tickets"]),
            u(&p["search_distance"]),
            states.len() - start
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    array_lines(out, "POI_STATES", "u16", &states);
}

fn gen_chunk_status(out: &mut String, root: Option<&Value>) {
    let mut types = Names::new(CHUNK_TYPES);
    let empty = Vec::new();
    let list = root.and_then(|r| r["statuses"].as_array()).unwrap_or(&empty);
    let gen_steps = root.and_then(|r| r["generation_pyramid"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static CHUNK_STATUSES: [ChunkStatusInfo; {}] = [", list.len()).unwrap();
    for s in list {
        let name = s["name"].as_str().unwrap();
        let radius = gen_steps
            .iter()
            .find(|g| g["status"].as_str() == Some(name))
            .map(|g| u(&g["block_state_write_radius"]))
            .unwrap_or(0);
        writeln!(
            out,
            "ChunkStatusInfo {{ name: {name:?}, chunk_type: {}, block_state_write_radius: {radius} }},",
            types.id(s["chunk_type"].as_str().unwrap_or("protochunk"))
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    types.emit(out, "CHUNK_TYPES");
}

fn gen_menus(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["menus"].as_array()).unwrap_or(&empty);
    let names: Vec<String> = list.iter().map(|m| m["name"].as_str().unwrap().to_string()).collect();
    writeln!(out, "pub static MENUS: [&str; {}] = {:?};", names.len(), names).unwrap();
}

fn gen_block_entities(out: &mut String, root: Option<&Value>, block_ids: &HashMap<&str, usize>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["block_entity_types"].as_array()).unwrap_or(&empty);
    let mut blocks: Vec<usize> = Vec::new();
    writeln!(out, "pub static BLOCK_ENTITY_INFO: [BlockEntityInfo; {}] = [", list.len()).unwrap();
    for t in list {
        let start = blocks.len();
        for b in t["blocks"].as_array().unwrap() {
            if let Some(i) = block_ids.get(b.as_str().unwrap()) {
                blocks.push(*i);
            }
        }
        writeln!(
            out,
            "BlockEntityInfo {{ name: {:?}, blocks_start: {start}, blocks_len: {} }},",
            t["name"].as_str().unwrap(),
            blocks.len() - start
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
    array_lines(out, "BLOCK_ENTITY_BLOCKS", "u16", &blocks);
}

fn gen_transforms(out: &mut String, root: Option<&Value>, block_ids: &HashMap<&str, usize>) {
    let pairs = |key: &str, a: &str, b: &str| -> Vec<(usize, usize)> {
        root.and_then(|r| r[key].as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|p| Some((*block_ids.get(p[a].as_str()?)?, *block_ids.get(p[b].as_str()?)?)))
                    .collect()
            })
            .unwrap_or_default()
    };
    for (name, key, a, b) in [
        ("OXIDATION_NEXT", "oxidation_next", "from", "to"),
        ("WAXABLES", "waxables", "from", "to"),
        ("FLOWER_POTS", "flower_pots", "pot", "content"),
    ] {
        let list = pairs(key, a, b);
        writeln!(out, "pub static {name}: [(u16, u16); {}] = [", list.len()).unwrap();
        for (x, y) in list {
            writeln!(out, "({x}, {y}),").unwrap();
        }
        writeln!(out, "];").unwrap();
    }
}

fn gen_colors(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let colors = root.and_then(|r| r["map_colors"].as_array()).unwrap_or(&empty);
    let rgb: Vec<u64> = colors.iter().map(|c| u(&c["rgb"])).collect();
    array_lines(out, "MAP_COLOR_RGB", "u32", &rgb);
    let dyes = root.and_then(|r| r["dye_colors"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static DYE_INFO: [DyeInfo; {}] = [", dyes.len()).unwrap();
    for d in dyes {
        writeln!(
            out,
            "DyeInfo {{ name: {:?}, texture_diffuse_color: {}, map_color: {}, firework_color: {}, text_color: {} }},",
            d["name"].as_str().unwrap(),
            d["texture_diffuse_color"].as_i64().unwrap_or(0) as u32,
            u(&d["map_color"]),
            d["firework_color"].as_i64().unwrap_or(0) as u32,
            d["text_color"].as_i64().unwrap_or(0) as u32
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}

fn gen_components(out: &mut String, root: Option<&Value>) {
    let empty = Vec::new();
    let list = root.and_then(|r| r["data_component_types"].as_array()).unwrap_or(&empty);
    writeln!(out, "pub static COMPONENT_TYPE_INFO: [ComponentTypeInfo; {}] = [", list.len()).unwrap();
    for c in list {
        writeln!(
            out,
            "ComponentTypeInfo {{ persistent: {}, network: {} }},",
            c["persistent"].as_bool().unwrap_or(false),
            c["has_network_codec"].as_bool().unwrap_or(false)
        )
        .unwrap();
    }
    writeln!(out, "];").unwrap();
}
