use crate::component as c;
use crate::reg;
use crate::stack::ItemStack;
use washi_nbt::{Compound, List, Tag};

#[derive(Debug, Clone, PartialEq)]
pub enum HolderSetRef {
    Tag(String),
    Ids(Vec<String>),
}

impl HolderSetRef {
    pub fn from_tag(t: &Tag) -> Option<HolderSetRef> {
        match t {
            Tag::String(s) => match s.strip_prefix('#') {
                Some(n) => Some(HolderSetRef::Tag(n.to_owned())),
                None => Some(HolderSetRef::Ids(vec![s.clone()])),
            },
            Tag::List(l) => Some(HolderSetRef::Ids(l.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())),
            _ => None,
        }
    }

    pub fn contains(&self, registry: &str, name: &str) -> bool {
        match self {
            HolderSetRef::Ids(v) => v.iter().any(|x| x == name),
            HolderSetRef::Tag(t) => washi_data::latest::tags::get(&reg::full_name(registry), t)
                .is_some_and(|entries| entries.iter().any(|e| *e == name)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Food {
    pub nutrition: i32,
    pub saturation: f32,
    pub can_always_eat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolRule {
    pub blocks: HolderSetRef,
    pub speed: Option<f32>,
    pub correct_for_drops: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub rules: Vec<ToolRule>,
    pub default_mining_speed: f32,
    pub damage_per_block: i32,
    pub can_destroy_blocks_in_creative: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Equippable {
    pub slot: String,
    pub equip_sound: Tag,
    pub asset_id: Option<String>,
    pub camera_overlay: Option<String>,
    pub allowed_entities: Option<HolderSetRef>,
    pub dispensable: bool,
    pub swappable: bool,
    pub damage_on_hurt: bool,
    pub equip_on_interact: bool,
    pub can_be_sheared: bool,
    pub shearing_sound: Tag,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PotionContents {
    pub potion: Option<String>,
    pub custom_color: Option<i32>,
    pub custom_effects: Vec<Tag>,
    pub custom_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trim {
    pub material: Tag,
    pub pattern: Tag,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BannerLayer {
    pub pattern: Tag,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FireworkExplosion {
    pub shape: String,
    pub colors: Vec<i32>,
    pub fade_colors: Vec<i32>,
    pub has_trail: bool,
    pub has_twinkle: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fireworks {
    pub flight_duration: u8,
    pub explosions: Vec<FireworkExplosion>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WrittenBook {
    pub title: String,
    pub author: String,
    pub generation: i32,
    pub pages: Vec<Tag>,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PotDecorations {
    pub back: Option<ItemStack>,
    pub left: Option<ItemStack>,
    pub right: Option<ItemStack>,
    pub front: Option<ItemStack>,
}

pub fn stack_from_template(t: &Tag) -> Option<ItemStack> {
    ItemStack::from_nbt_strict(t).ok()
}

pub fn template_from_stack(s: &ItemStack) -> Option<Tag> {
    if s.is_empty() {
        return None;
    }
    let Tag::Compound(full) = s.to_nbt() else {
        return None;
    };
    let mut out = Compound::new();
    for (k, v) in full.iter() {
        if k == "count" && v.as_int() == Some(1) {
            continue;
        }
        out.insert(k.to_owned(), v.clone());
    }
    Some(Tag::Compound(out))
}

fn int_list(t: Option<&Tag>) -> Vec<i32> {
    match t {
        Some(Tag::List(l)) => l.iter().filter_map(Tag::as_int).collect(),
        Some(Tag::IntArray(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn explosion_of(c: &Compound) -> Option<FireworkExplosion> {
    Some(FireworkExplosion {
        shape: c.get_string("shape")?.to_owned(),
        colors: int_list(c.get("colors")),
        fade_colors: int_list(c.get("fade_colors")),
        has_trail: c.get_bool("has_trail").unwrap_or(false),
        has_twinkle: c.get_bool("has_twinkle").unwrap_or(false),
    })
}

impl ItemStack {
    pub fn repair_cost(&self) -> i32 {
        self.get(c::REPAIR_COST).and_then(Tag::as_int).unwrap_or(0)
    }

    pub fn set_repair_cost(&mut self, v: i32) {
        self.set(c::REPAIR_COST, Tag::Int(v.max(0)));
    }

    pub fn set_damage(&mut self, v: i32) {
        let max = self.max_damage();
        self.set(c::DAMAGE, Tag::Int(v.clamp(0, max.max(0))));
    }

    fn enchant_map(&self, id: u16) -> Vec<(String, i32)> {
        match self.get(id) {
            Some(Tag::Compound(m)) => m.iter().filter_map(|(k, v)| v.as_int().map(|l| (k.to_owned(), l))).collect(),
            _ => Vec::new(),
        }
    }

    fn set_enchant_map(&mut self, id: u16, entries: &[(String, i32)]) {
        let mut sorted: Vec<(String, i32)> = entries.iter().filter(|e| e.1 > 0).cloned().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        sorted.dedup_by(|b, a| a.0 == b.0);
        let mut m = Compound::new();
        for (k, v) in sorted {
            m.insert(k, Tag::Int(v.min(255)));
        }
        self.set(id, Tag::Compound(m));
    }

    pub fn enchantments(&self) -> Vec<(String, i32)> {
        self.enchant_map(c::ENCHANTMENTS)
    }

    pub fn enchantment_level(&self, name: &str) -> i32 {
        self.enchantments().iter().find(|e| e.0 == name).map(|e| e.1).unwrap_or(0)
    }

    pub fn set_enchantments(&mut self, entries: &[(String, i32)]) {
        self.set_enchant_map(c::ENCHANTMENTS, entries);
    }

    pub fn stored_enchantments(&self) -> Vec<(String, i32)> {
        self.enchant_map(c::STORED_ENCHANTMENTS)
    }

    pub fn set_stored_enchantments(&mut self, entries: &[(String, i32)]) {
        self.set_enchant_map(c::STORED_ENCHANTMENTS, entries);
    }

    pub fn custom_name(&self) -> Option<&Tag> {
        self.get(c::CUSTOM_NAME)
    }

    pub fn set_custom_name(&mut self, text: Tag) {
        self.set(c::CUSTOM_NAME, text);
    }

    pub fn clear_custom_name(&mut self) {
        self.remove(c::CUSTOM_NAME);
    }

    pub fn item_name(&self) -> Option<&Tag> {
        self.get(c::ITEM_NAME)
    }

    pub fn lore(&self) -> Vec<Tag> {
        match self.get(c::LORE) {
            Some(Tag::List(l)) => l.iter().cloned().collect(),
            _ => Vec::new(),
        }
    }

    pub fn food(&self) -> Option<Food> {
        let m = self.get(c::FOOD)?.as_compound()?;
        Some(Food {
            nutrition: m.get_int("nutrition")?,
            saturation: m.get_float("saturation")?,
            can_always_eat: m.get_bool("can_always_eat").unwrap_or(false),
        })
    }

    pub fn tool(&self) -> Option<Tool> {
        let m = self.get(c::TOOL)?.as_compound()?;
        let mut rules = Vec::new();
        if let Some(l) = m.get_list("rules") {
            for r in l.iter() {
                let rc = r.as_compound()?;
                rules.push(ToolRule {
                    blocks: HolderSetRef::from_tag(rc.get("blocks")?)?,
                    speed: rc.get_float("speed"),
                    correct_for_drops: rc.get_bool("correct_for_drops"),
                });
            }
        }
        Some(Tool {
            rules,
            default_mining_speed: m.get_float("default_mining_speed").unwrap_or(1.0),
            damage_per_block: m.get_int("damage_per_block").unwrap_or(1),
            can_destroy_blocks_in_creative: m.get_bool("can_destroy_blocks_in_creative").unwrap_or(true),
        })
    }

    pub fn enchantable(&self) -> Option<i32> {
        self.get(c::ENCHANTABLE)?.as_compound()?.get_int("value")
    }

    pub fn repairable(&self) -> Option<HolderSetRef> {
        HolderSetRef::from_tag(self.get(c::REPAIRABLE)?.as_compound()?.get("items")?)
    }

    pub fn equippable(&self) -> Option<Equippable> {
        let m = self.get(c::EQUIPPABLE)?.as_compound()?;
        Some(Equippable {
            slot: m.get_string("slot")?.to_owned(),
            equip_sound: m.get("equip_sound").cloned().unwrap_or_else(|| Tag::String("minecraft:item.armor.equip_generic".into())),
            asset_id: m.get_string("asset_id").map(str::to_owned),
            camera_overlay: m.get_string("camera_overlay").map(str::to_owned),
            allowed_entities: m.get("allowed_entities").and_then(HolderSetRef::from_tag),
            dispensable: m.get_bool("dispensable").unwrap_or(true),
            swappable: m.get_bool("swappable").unwrap_or(true),
            damage_on_hurt: m.get_bool("damage_on_hurt").unwrap_or(true),
            equip_on_interact: m.get_bool("equip_on_interact").unwrap_or(false),
            can_be_sheared: m.get_bool("can_be_sheared").unwrap_or(false),
            shearing_sound: m.get("shearing_sound").cloned().unwrap_or_else(|| Tag::String("minecraft:item.shears.snip".into())),
        })
    }

    fn templates(&self, id: u16) -> Vec<ItemStack> {
        match self.get(id) {
            Some(Tag::List(l)) => l.iter().filter_map(stack_from_template).collect(),
            _ => Vec::new(),
        }
    }

    pub fn bundle_contents(&self) -> Vec<ItemStack> {
        self.templates(c::BUNDLE_CONTENTS)
    }

    pub fn set_bundle_contents(&mut self, items: &[ItemStack]) {
        let list: Vec<Tag> = items.iter().filter_map(template_from_stack).collect();
        self.set(c::BUNDLE_CONTENTS, crate::codec::list_of(list));
    }

    pub fn charged_projectiles(&self) -> Vec<ItemStack> {
        self.templates(c::CHARGED_PROJECTILES)
    }

    pub fn set_charged_projectiles(&mut self, items: &[ItemStack]) {
        let list: Vec<Tag> = items.iter().filter_map(template_from_stack).collect();
        self.set(c::CHARGED_PROJECTILES, crate::codec::list_of(list));
    }

    pub fn container(&self) -> Vec<(u8, ItemStack)> {
        let mut out = Vec::new();
        if let Some(Tag::List(l)) = self.get(c::CONTAINER) {
            for e in l.iter() {
                if let Some(ec) = e.as_compound() {
                    if let (Some(slot), Some(item)) = (ec.get_int("slot"), ec.get("item").and_then(stack_from_template)) {
                        out.push((slot as u8, item));
                    }
                }
            }
        }
        out
    }

    pub fn set_container(&mut self, items: &[(u8, ItemStack)]) {
        let mut sorted: Vec<&(u8, ItemStack)> = items.iter().filter(|e| !e.1.is_empty()).collect();
        sorted.sort_by_key(|e| e.0);
        let mut list = Vec::with_capacity(sorted.len());
        for (slot, st) in sorted {
            if let Some(t) = template_from_stack(st) {
                let mut e = Compound::new();
                e.insert("slot", Tag::Int(*slot as i32));
                e.insert("item", t);
                list.push(Tag::Compound(e));
            }
        }
        if list.is_empty() {
            self.set(c::CONTAINER, Tag::List(List::new()));
        } else {
            self.set(c::CONTAINER, crate::codec::list_of(list));
        }
    }

    pub fn potion_contents(&self) -> Option<PotionContents> {
        let m = self.get(c::POTION_CONTENTS)?.as_compound()?;
        Some(PotionContents {
            potion: m.get_string("potion").map(str::to_owned),
            custom_color: m.get_int("custom_color"),
            custom_effects: m.get_list("custom_effects").map(|l| l.iter().cloned().collect()).unwrap_or_default(),
            custom_name: m.get_string("custom_name").map(str::to_owned),
        })
    }

    pub fn dyed_color(&self) -> Option<i32> {
        self.get(c::DYED_COLOR)?.as_int()
    }

    pub fn trim(&self) -> Option<Trim> {
        let m = self.get(c::TRIM)?.as_compound()?;
        Some(Trim { material: m.get("material")?.clone(), pattern: m.get("pattern")?.clone() })
    }

    pub fn map_id(&self) -> Option<i32> {
        self.get(c::MAP_ID)?.as_int()
    }

    pub fn firework_explosion(&self) -> Option<FireworkExplosion> {
        explosion_of(self.get(c::FIREWORK_EXPLOSION)?.as_compound()?)
    }

    pub fn fireworks(&self) -> Option<Fireworks> {
        let m = self.get(c::FIREWORKS)?.as_compound()?;
        let mut ex = Vec::new();
        if let Some(l) = m.get_list("explosions") {
            for e in l.iter() {
                ex.push(explosion_of(e.as_compound()?)?);
            }
        }
        Some(Fireworks { flight_duration: m.get_byte("flight_duration").unwrap_or(0) as u8, explosions: ex })
    }

    pub fn written_book_content(&self) -> Option<WrittenBook> {
        let m = self.get(c::WRITTEN_BOOK_CONTENT)?.as_compound()?;
        let title = m.get("title")?.as_compound()?.get_string("raw")?.to_owned();
        let mut pages = Vec::new();
        if let Some(l) = m.get_list("pages") {
            for p in l.iter() {
                if let Some(r) = p.as_compound().and_then(|x| x.get("raw")) {
                    pages.push(r.clone());
                }
            }
        }
        Some(WrittenBook {
            title,
            author: m.get_string("author")?.to_owned(),
            generation: m.get_int("generation").unwrap_or(0),
            pages,
            resolved: m.get_bool("resolved").unwrap_or(false),
        })
    }

    pub fn writable_book_content(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(Tag::Compound(m)) = self.get(c::WRITABLE_BOOK_CONTENT) {
            if let Some(l) = m.get_list("pages") {
                for p in l.iter() {
                    if let Some(r) = p.as_compound().and_then(|x| x.get_string("raw")) {
                        out.push(r.to_owned());
                    }
                }
            }
        }
        out
    }

    pub fn banner_patterns(&self) -> Vec<BannerLayer> {
        let mut out = Vec::new();
        if let Some(Tag::List(l)) = self.get(c::BANNER_PATTERNS) {
            for e in l.iter() {
                if let Some(m) = e.as_compound() {
                    if let (Some(p), Some(col)) = (m.get("pattern"), m.get_string("color")) {
                        out.push(BannerLayer { pattern: p.clone(), color: col.to_owned() });
                    }
                }
            }
        }
        out
    }

    pub fn base_color(&self) -> Option<&str> {
        self.get(c::BASE_COLOR)?.as_str()
    }

    pub fn pot_decorations(&self) -> Option<PotDecorations> {
        let m = self.get(c::POT_DECORATIONS)?.as_compound()?;
        let f = |k: &str| m.get(k).and_then(stack_from_template);
        Some(PotDecorations { back: f("back"), left: f("left"), right: f("right"), front: f("front") })
    }

    pub fn profile(&self) -> Option<&Tag> {
        self.get(c::PROFILE)
    }

    pub fn custom_data(&self) -> Option<&Compound> {
        self.get(c::CUSTOM_DATA)?.as_compound()
    }
}
