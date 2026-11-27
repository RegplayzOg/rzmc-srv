pub mod types {
    pub const NONE_U16: u16 = u16::MAX;
    pub const NONE_I16: i16 = -1;

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct StateProps {
        pub flags: u32,
        pub luminance: u8,
        pub light_dampening: u8,
        pub push_reaction: u8,
        pub instrument: u8,
        pub map_color: u8,
        pub fluid_state: u16,
        pub hardness: f32,
    }

    impl StateProps {
        pub fn has(&self, flag: u32) -> bool {
            self.flags & flag != 0
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct StateShapes {
        pub collision: u16,
        pub outline: u16,
        pub occlusion: u16,
        pub interaction: u16,
        pub visual: u16,
        pub support: u16,
        pub face_occlusion: [u16; 6],
        pub sturdy_full: u8,
        pub sturdy_center: u8,
        pub sturdy_rigid: u8,
    }

    impl StateShapes {
        pub fn sturdy(&self, kind: SupportKind, face: usize) -> bool {
            let mask = match kind {
                SupportKind::Full => self.sturdy_full,
                SupportKind::Center => self.sturdy_center,
                SupportKind::Rigid => self.sturdy_rigid,
            };
            mask & (1 << face) != 0
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SupportKind {
        Full,
        Center,
        Rigid,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct BlockInfo {
        pub hardness: f32,
        pub explosion_resistance: f32,
        pub friction: f32,
        pub speed_factor: f32,
        pub jump_factor: f32,
        pub sound_type: u8,
        pub item: u16,
        pub ignite_odds: i16,
        pub burn_odds: i16,
        pub offset_kind: u8,
        pub offset_max_horizontal: f32,
        pub offset_max_vertical: f32,
        pub dynamic_shape: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SoundTypeInfo {
        pub name: &'static str,
        pub volume: f32,
        pub pitch: f32,
        pub break_sound: u16,
        pub step_sound: u16,
        pub place_sound: u16,
        pub hit_sound: u16,
        pub fall_sound: u16,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ItemInfo {
        pub max_stack_size: u8,
        pub rarity: u8,
        pub max_damage: u16,
        pub block: u16,
        pub food_nutrition: u8,
        pub food_saturation: f32,
        pub food_always_edible: bool,
        pub equip_slot: u8,
        pub food: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct EntityInfo {
        pub width: f32,
        pub height: f32,
        pub eye_height: f32,
        pub fixed: bool,
        pub category: u8,
        pub fire_immune: bool,
        pub summonable: bool,
        pub serializable: bool,
        pub can_spawn_far_from_player: bool,
        pub client_tracking_range: u16,
        pub update_interval: u32,
        pub track_deltas: bool,
        pub spawn_placement: u8,
        pub spawn_heightmap: u8,
        pub attributes_start: u16,
        pub attributes_len: u8,
        pub tracked_start: u16,
        pub tracked_len: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct EntityAttribute {
        pub attribute: u16,
        pub base: f64,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TrackedField {
        pub id: u8,
        pub serializer: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct FluidInfo {
        pub name: &'static str,
        pub tick_delay: u8,
        pub tick_delay_fast_lava: u8,
        pub drop_off: u8,
        pub drop_off_fast_lava: u8,
        pub slope_find_distance: u8,
        pub slope_find_distance_fast_lava: u8,
        pub states_start: u16,
        pub states_len: u8,
        pub bucket: u16,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct FluidStateInfo {
        pub fluid: u8,
        pub amount: u8,
        pub source: bool,
        pub falling: bool,
        pub height: f32,
        pub explosion_resistance: f32,
        pub block_state: u16,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct GameRuleInfo {
        pub name: &'static str,
        pub category: &'static str,
        pub is_bool: bool,
        pub default_int: i32,
        pub min: i32,
        pub max: i32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct EffectInfo {
        pub color: u32,
        pub category: u8,
        pub instantaneous: bool,
        pub modifiers_start: u16,
        pub modifiers_len: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct EffectModifier {
        pub attribute: u16,
        pub id: &'static str,
        pub amount: f64,
        pub operation: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct AttributeInfo {
        pub default: f64,
        pub min: f64,
        pub max: f64,
        pub syncable: bool,
        pub sentiment: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ParticleInfo {
        pub override_limiter: bool,
        pub simple: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct PoiInfo {
        pub name: &'static str,
        pub max_tickets: u8,
        pub search_distance: u8,
        pub states_start: u32,
        pub states_len: u16,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ChunkStatusInfo {
        pub name: &'static str,
        pub chunk_type: u8,
        pub block_state_write_radius: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct BlockEntityInfo {
        pub name: &'static str,
        pub blocks_start: u32,
        pub blocks_len: u16,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct DyeInfo {
        pub name: &'static str,
        pub texture_diffuse_color: u32,
        pub map_color: u8,
        pub firework_color: u32,
        pub text_color: u32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ComponentTypeInfo {
        pub persistent: bool,
        pub network: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ShapeRange {
        pub start: u32,
        pub len: u16,
    }
}

pub mod v777 {
    use super::types::*;
    include!(concat!(env!("OUT_DIR"), "/v777_extracted.rs"));
}

pub use v777 as latest;
