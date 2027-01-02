use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use pumpkin_core::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::screen::WindowType;
use pumpkin_inventory::gui_builder::GUIBuilder;
use pumpkin_inventory::inventory::{Clearable, Inventory};
use pumpkin_inventory::player::player_inventory::PlayerInventory;
use pumpkin_inventory::screen_handler::{InventoryPlayer, ScreenHandlerFactory, SharedScreenHandler};
use pumpkin_util::text::TextComponent;
use uuid::Uuid;

use super::common::strip_ns;
use super::{Call, Table};
use crate::codec::*;
use crate::facade::PumpkinFacade;
use crate::items::{json_to_stack, stack_to_json};

pub struct CustomInventory {
    slots: Mutex<Vec<ItemStack>>,
}

impl CustomInventory {
    fn new(size: usize) -> Self {
        Self { slots: Mutex::new(vec![ItemStack::EMPTY.clone(); size]) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<ItemStack>> {
        self.slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Clearable for CustomInventory {
    fn clear(&self) {
        for s in self.lock().iter_mut() {
            *s = ItemStack::EMPTY.clone();
        }
    }
}

impl Inventory for CustomInventory {
    fn size(&self) -> usize {
        self.lock().len()
    }

    fn is_empty(&self) -> bool {
        self.lock().iter().all(ItemStack::is_empty)
    }

    fn get_stack(&self, slot: usize) -> ItemStack {
        self.lock().get(slot).cloned().unwrap_or_else(|| ItemStack::EMPTY.clone())
    }

    fn remove_stack(&self, slot: usize) -> ItemStack {
        let mut g = self.lock();
        g.get_mut(slot).map_or_else(|| ItemStack::EMPTY.clone(), |s| std::mem::replace(s, ItemStack::EMPTY.clone()))
    }

    fn remove_stack_specific(&self, slot: usize, amount: u8) -> ItemStack {
        let mut g = self.lock();
        match g.get_mut(slot) {
            Some(s) if !s.is_empty() => s.split(amount),
            _ => ItemStack::EMPTY.clone(),
        }
    }

    fn set_stack(&self, slot: usize, stack: ItemStack) {
        if let Some(s) = self.lock().get_mut(slot) {
            *s = stack;
        }
    }

    fn mark_dirty(&self) {}

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

static CUSTOM: LazyLock<Mutex<HashMap<u64, Arc<CustomInventory>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn custom(id: u64) -> Option<Arc<CustomInventory>> {
    CUSTOM.lock().ok()?.get(&id).cloned()
}

struct Factory {
    inventory: Arc<CustomInventory>,
    window: WindowType,
    title: TextComponent,
}

impl ScreenHandlerFactory for Factory {
    fn create_screen_handler(&self, sync_id: u8, player_inventory: &Arc<PlayerInventory>, _player: &dyn InventoryPlayer) -> Option<SharedScreenHandler> {
        let handler = GUIBuilder::new(self.window, self.inventory.clone()).build(sync_id, player_inventory);
        Some(Arc::new(Mutex::new(handler)) as SharedScreenHandler)
    }

    fn get_display_name(&self) -> TextComponent {
        self.title.clone()
    }
}

fn window_for(type_name: &str, size: usize) -> Option<WindowType> {
    Some(match type_name {
        "CHEST" | "BARREL" | "ENDER_CHEST" | "SHULKER_BOX" => match size.div_ceil(9).clamp(1, 6) {
            1 => WindowType::Generic9x1,
            2 => WindowType::Generic9x2,
            3 => WindowType::Generic9x3,
            4 => WindowType::Generic9x4,
            5 => WindowType::Generic9x5,
            _ => WindowType::Generic9x6,
        },
        "DISPENSER" | "DROPPER" => WindowType::Generic3x3,
        "HOPPER" => WindowType::Hopper,
        _ => return None,
    })
}

fn dec(e: &str) -> ItemStack {
    match item(e) {
        Some(json) => json_to_stack(json).unwrap_or_else(|| ItemStack::EMPTY.clone()),
        None => ItemStack::EMPTY.clone(),
    }
}

fn enc(s: &ItemStack) -> String {
    if s.is_empty() { "n".to_string() } else { format!("I{}", stack_to_json(s)) }
}

fn ret_stack(s: &ItemStack) -> Option<String> {
    if s.is_empty() { ret_null() } else { ret_item(&stack_to_json(s)) }
}

enum Which {
    Player(Arc<Player>),
    Custom(Arc<CustomInventory>),
}

fn which(f: &PumpkinFacade, c: &Call) -> Option<Which> {
    if c.owner(0) == "player" {
        return f.player(Uuid::parse_str(c.owner(1)).ok()?).map(Which::Player);
    }
    custom(c.owner(0).parse().ok()?).map(Which::Custom)
}

impl Which {
    fn size(&self) -> usize {
        match self {
            Self::Player(_) => 41,
            Self::Custom(i) => i.size(),
        }
    }

    fn get(&self, slot: usize) -> ItemStack {
        match self {
            Self::Player(p) => p.inventory().get_stack(slot),
            Self::Custom(i) => i.get_stack(slot),
        }
    }

    fn set(&self, slot: usize, stack: ItemStack) {
        match self {
            Self::Player(p) => {
                if slot < 41 {
                    p.inventory().set_stack(slot, stack);
                    p.sync_inventory_to_client();
                }
            }
            Self::Custom(i) => i.set_stack(slot, stack),
        }
    }

    fn held(&self) -> usize {
        match self {
            Self::Player(p) => usize::from(p.inventory().get_selected_slot()),
            Self::Custom(_) => 0,
        }
    }

    fn storage(&self) -> usize {
        match self {
            Self::Player(_) => 36,
            Self::Custom(i) => i.size(),
        }
    }
}

fn slot_arg(w: &Which, s: &str) -> Option<usize> {
    match tag(s) {
        'e' => Some(match enum_name(s)? {
            "HAND" => w.held(),
            "OFF_HAND" => 40,
            "FEET" => 36,
            "LEGS" => 37,
            "CHEST" => 38,
            "HEAD" => 39,
            _ => return None,
        }),
        _ => Some(int(s)?.max(0) as usize),
    }
}

fn matches_arg(s: &ItemStack, arg: &str, exact_amount: bool) -> bool {
    if s.is_empty() {
        return false;
    }
    match tag(arg) {
        'M' => strip_ns(body(arg)).eq_ignore_ascii_case(s.item.registry_key),
        'I' => match item(arg).and_then(json_to_stack) {
            Some(t) => s.item.id == t.item.id && s.are_items_and_components_equal(&t) && (!exact_amount || s.item_count == t.item_count),
            None => false,
        },
        _ => false,
    }
}

pub fn register(t: &mut Table) {
    t.call("inventory", "getSize", |f, c| ret_int(which(f, c)?.size() as i64));
    t.call("inventory", "getMaxStackSize", |_, _| ret_int(64));
    t.call("inventory", "getItem", |f, c| {
        let w = which(f, c)?;
        let slot = slot_arg(&w, c.arg(0))?;
        ret_stack(&w.get(slot))
    });
    t.call("inventory", "setItem", |f, c| {
        let w = which(f, c)?;
        let slot = slot_arg(&w, c.arg(0))?;
        w.set(slot, dec(c.arg(1)));
        ret_unit()
    });
    t.call("inventory", "getContents", |f, c| {
        let w = which(f, c)?;
        let v: Vec<String> = (0..w.size()).map(|i| enc(&w.get(i))).collect();
        ret_list(&v)
    });
    t.call("inventory", "setContents", |f, c| {
        let w = which(f, c)?;
        let given = list(c.arg(0));
        for i in 0..w.size() {
            w.set(i, given.get(i).map_or_else(|| ItemStack::EMPTY.clone(), |e| dec(e)));
        }
        ret_unit()
    });
    t.call("inventory", "getStorageContents", |f, c| {
        let w = which(f, c)?;
        let v: Vec<String> = (0..w.storage()).map(|i| enc(&w.get(i))).collect();
        ret_list(&v)
    });
    t.call("inventory", "setStorageContents", |f, c| {
        let w = which(f, c)?;
        let given = list(c.arg(0));
        for i in 0..w.storage() {
            w.set(i, given.get(i).map_or_else(|| ItemStack::EMPTY.clone(), |e| dec(e)));
        }
        ret_unit()
    });
    t.call("inventory", "getArmorContents", |f, c| {
        let w = which(f, c)?;
        let v: Vec<String> = (36..40).map(|i| enc(&w.get(i))).collect();
        ret_list(&v)
    });
    t.call("inventory", "setArmorContents", |f, c| {
        let w = which(f, c)?;
        let given = list(c.arg(0));
        for i in 0..4 {
            w.set(36 + i, given.get(i).map_or_else(|| ItemStack::EMPTY.clone(), |e| dec(e)));
        }
        ret_unit()
    });
    t.call("inventory", "getExtraContents", |f, c| {
        let w = which(f, c)?;
        ret_list(&[enc(&w.get(40))])
    });
    t.call("inventory", "setExtraContents", |f, c| {
        let w = which(f, c)?;
        w.set(40, list(c.arg(0)).first().map_or_else(|| ItemStack::EMPTY.clone(), |e| dec(e)));
        ret_unit()
    });
    macro_rules! armor {
        ($get:literal, $set:literal, $slot:literal) => {
            t.call("inventory", $get, |f, c| ret_stack(&which(f, c)?.get($slot)));
            t.call("inventory", $set, |f, c| {
                which(f, c)?.set($slot, dec(c.arg(0)));
                ret_unit()
            });
        };
    }
    armor!("getHelmet", "setHelmet", 39);
    armor!("getChestplate", "setChestplate", 38);
    armor!("getLeggings", "setLeggings", 37);
    armor!("getBoots", "setBoots", 36);
    for name in ["getItemInMainHand", "getItemInHand"] {
        t.call("inventory", name, |f, c| {
            let w = which(f, c)?;
            ret_stack(&w.get(w.held()))
        });
    }
    for name in ["setItemInMainHand", "setItemInHand"] {
        t.call("inventory", name, |f, c| {
            let w = which(f, c)?;
            w.set(w.held(), dec(c.arg(0)));
            ret_unit()
        });
    }
    t.call("inventory", "getItemInOffHand", |f, c| ret_stack(&which(f, c)?.get(40)));
    t.call("inventory", "setItemInOffHand", |f, c| {
        which(f, c)?.set(40, dec(c.arg(0)));
        ret_unit()
    });
    t.call("inventory", "getHeldItemSlot", |f, c| ret_int(which(f, c)?.held() as i64));
    t.call("inventory", "setHeldItemSlot", |f, c| {
        let Which::Player(p) = which(f, c)? else { return None };
        let slot = int(c.arg(0))?;
        if !(0..9).contains(&slot) {
            return None;
        }
        p.inventory().set_selected_slot(slot as u8);
        p.sync_inventory_to_client();
        ret_unit()
    });
    t.call("inventory", "isEmpty", |f, c| {
        let w = which(f, c)?;
        ret_bool((0..w.storage()).all(|i| w.get(i).is_empty()))
    });
    t.call("inventory", "firstEmpty", |f, c| {
        let w = which(f, c)?;
        ret_int((0..w.storage()).find(|i| w.get(*i).is_empty()).map_or(-1, |i| i as i64))
    });
    t.call("inventory", "first", |f, c| {
        let w = which(f, c)?;
        ret_int((0..w.storage()).find(|i| matches_arg(&w.get(*i), c.arg(0), true)).map_or(-1, |i| i as i64))
    });
    t.call("inventory", "contains", |f, c| {
        let w = which(f, c)?;
        if c.args.len() >= 2 {
            let want = int(c.arg(1))?;
            if want <= 0 {
                return ret_bool(true);
            }
            let total: i32 = (0..w.storage()).map(|i| w.get(i)).filter(|s| matches_arg(s, c.arg(0), false)).map(|s| i32::from(s.item_count)).sum();
            return ret_bool(total >= want);
        }
        let exact = tag(c.arg(0)) == 'I';
        ret_bool((0..w.storage()).any(|i| matches_arg(&w.get(i), c.arg(0), exact)))
    });
    t.call("inventory", "containsAtLeast", |f, c| {
        let w = which(f, c)?;
        let want = int(c.arg(1))?;
        let total: i32 = (0..w.storage()).map(|i| w.get(i)).filter(|s| matches_arg(s, c.arg(0), false)).map(|s| i32::from(s.item_count)).sum();
        ret_bool(want <= 0 || total >= want)
    });
    t.call("inventory", "clear", |f, c| {
        let w = which(f, c)?;
        if c.args.is_empty() {
            for i in 0..w.size() {
                w.set(i, ItemStack::EMPTY.clone());
            }
        } else {
            w.set(int(c.arg(0))?.max(0) as usize, ItemStack::EMPTY.clone());
        }
        ret_unit()
    });
    t.call("inventory", "getViewers", |f, c| {
        let w = which(f, c)?;
        match w {
            Which::Player(p) => ret_list(&[format!("E{}", p.gameprofile.id)]),
            Which::Custom(_) => ret_list(&[]),
        }
    });
    t.call("inventory", "close", |f, c| {
        match which(f, c)? {
            Which::Player(p) => p.close_handled_screen(),
            Which::Custom(_) => {
                for p in f.server.get_all_players() {
                    p.close_handled_screen();
                }
            }
        }
        ret_int(1)
    });
    t.named("player.item.get", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let slot: usize = a.get(1)?.parse().ok()?;
        if slot >= 41 {
            return Some(String::new());
        }
        Some(stack_to_json(&p.inventory().get_stack(slot)))
    });
    t.named("player.item.set", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let slot: usize = a.get(1)?.parse().ok()?;
        if slot >= 41 {
            return None;
        }
        let stack = json_to_stack(a.get(2).map_or("", String::as_str))?;
        p.inventory().set_stack(slot, stack);
        p.sync_inventory_to_client();
        ret_unit()
    });
    t.named("player.ender.read", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let inv = p.ender_chest_inventory();
        let out: Vec<serde_json::Value> = (0..inv.size())
            .map(|i| {
                let s = inv.get_stack(i);
                if s.is_empty() { serde_json::Value::Null } else { serde_json::from_str(&stack_to_json(&s)).unwrap_or(serde_json::Value::Null) }
            })
            .collect();
        Some(serde_json::Value::Array(out).to_string())
    });
    t.named("player.ender.slot", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let slot: usize = a.get(1)?.parse().ok()?;
        let stack = json_to_stack(a.get(2).map_or("", String::as_str))?;
        let inv = p.ender_chest_inventory();
        if slot >= inv.size() {
            return None;
        }
        inv.set_stack(slot, stack);
        ret_unit()
    });
    t.named("inventory.read", |_, a| {
        let inv = custom(a.first()?.parse().ok()?)?;
        let items: Vec<serde_json::Value> = (0..inv.size())
            .map(|i| {
                let s = inv.get_stack(i);
                if s.is_empty() { serde_json::Value::Null } else { serde_json::from_str(&stack_to_json(&s)).unwrap_or(serde_json::Value::Null) }
            })
            .collect();
        Some(serde_json::Value::Array(items).to_string())
    });
    t.named("inventory.slot", |_, a| {
        let inv = custom(a.first()?.parse().ok()?)?;
        let slot: usize = a.get(1)?.parse().ok()?;
        inv.set_stack(slot, json_to_stack(a.get(2).map_or("", String::as_str))?);
        ret_unit()
    });
    t.named("player.open_inventory", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        let id: u64 = a.get(1)?.parse().ok()?;
        let type_name = a.get(2)?.as_str();
        let size: usize = a.get(3)?.parse().ok()?;
        let title = crate::facade::component(a.get(4).map_or("\"\"", String::as_str));
        let items: Vec<serde_json::Value> = a.get(5).and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
        if id == 0 {
            return match type_name {
                "ENDER_CHEST" => {
                    p.open_ender_chest();
                    ret_unit()
                }
                _ => None,
            };
        }
        let window = window_for(type_name, size)?;
        let inventory = {
            let mut map = CUSTOM.lock().ok()?;
            map.entry(id).or_insert_with(|| Arc::new(CustomInventory::new(size))).clone()
        };
        for (i, v) in items.iter().enumerate() {
            if !v.is_null() {
                inventory.set_stack(i, json_to_stack(&v.to_string()).unwrap_or_else(|| ItemStack::EMPTY.clone()));
            }
        }
        p.open_handled_screen(&Factory { inventory, window, title }, None);
        ret_unit()
    });
    t.named("player.close_inventory", |f, a| {
        let p = f.player(Uuid::parse_str(a.first()?).ok()?)?;
        p.close_handled_screen();
        ret_unit()
    });
}
