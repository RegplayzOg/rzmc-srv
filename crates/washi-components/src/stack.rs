use crate::component;
use crate::defaults;
use crate::patch::ComponentPatch;
use washi_nbt::Tag;

pub type ItemId = u32;
pub type ComponentId = u16;

pub const AIR: ItemId = 0;

#[derive(Debug, Clone, PartialEq)]
pub struct ItemStack {
    item: ItemId,
    count: i32,
    patch: ComponentPatch,
}

impl Default for ItemStack {
    fn default() -> Self {
        Self::empty()
    }
}

impl ItemStack {
    pub const fn empty() -> Self {
        ItemStack {
            item: AIR,
            count: 0,
            patch: ComponentPatch::new(),
        }
    }

    pub fn new(item: ItemId, count: i32) -> Self {
        Self {
            item,
            count,
            patch: ComponentPatch::new(),
        }
    }

    pub fn with_patch(item: ItemId, count: i32, patch: ComponentPatch) -> Self {
        Self { item, count, patch }
    }

    pub fn is_empty(&self) -> bool {
        self.item == AIR || self.count <= 0
    }

    pub fn item(&self) -> ItemId {
        self.item
    }

    pub fn count(&self) -> i32 {
        self.count
    }

    pub fn set_count(&mut self, count: i32) {
        self.count = count;
    }

    pub fn grow(&mut self, n: i32) {
        self.count += n;
    }

    pub fn shrink(&mut self, n: i32) {
        self.count -= n;
    }

    pub fn patch(&self) -> &ComponentPatch {
        &self.patch
    }

    pub fn patch_mut(&mut self) -> &mut ComponentPatch {
        &mut self.patch
    }

    pub fn get(&self, component: u16) -> Option<&Tag> {
        match self.patch.lookup(component) {
            Some(Some(v)) => Some(v),
            Some(None) => None,
            None => defaults::default_component(self.item, component),
        }
    }

    pub fn has(&self, component: u16) -> bool {
        self.get(component).is_some()
    }

    pub fn set(&mut self, component: u16, value: Tag) {
        if defaults::default_component(self.item, component).is_some_and(|d| crate::codec::tags_equal(d, &value)) {
            self.patch.clear_entry(component);
        } else {
            self.patch.put(component, Some(value));
        }
    }

    pub fn remove(&mut self, component: u16) {
        if defaults::default_component(self.item, component).is_some() {
            self.patch.put(component, None);
        } else {
            self.patch.clear_entry(component);
        }
    }

    pub fn max_stack_size(&self) -> i32 {
        match self.get(component::MAX_STACK_SIZE).and_then(Tag::as_int) {
            Some(v) => v,
            None => defaults::max_stack_size_default(self.item),
        }
    }

    pub fn max_damage(&self) -> i32 {
        match self.get(component::MAX_DAMAGE).and_then(Tag::as_int) {
            Some(v) => v,
            None => defaults::max_damage_default(self.item),
        }
    }

    pub fn damage(&self) -> i32 {
        let max = self.max_damage();
        let d = self.get(component::DAMAGE).and_then(Tag::as_int).unwrap_or(0);
        d.clamp(0, max.max(0))
    }

    pub fn is_damageable(&self) -> bool {
        self.max_damage() > 0 && self.has(component::DAMAGE)
    }

    pub fn is_stackable(&self) -> bool {
        self.max_stack_size() > 1 && (!self.is_damageable() || self.damage() == 0)
    }

    pub fn is_same_item(&self, other: &ItemStack) -> bool {
        self.item == other.item
    }

    pub fn is_same_item_same_components(&self, other: &ItemStack) -> bool {
        self.item == other.item && self.patch == other.patch
    }

    pub fn matches(&self, other: &ItemStack) -> bool {
        if self.count != other.count {
            return false;
        }
        if self.is_empty() && other.is_empty() {
            return true;
        }
        self.is_same_item_same_components(other)
    }

    pub fn copy_with_count(&self, count: i32) -> ItemStack {
        if self.is_empty() {
            return ItemStack::empty();
        }
        let mut c = self.clone();
        c.count = count;
        c
    }

    pub fn split(&mut self, amount: i32) -> ItemStack {
        let n = amount.min(self.count);
        let out = self.copy_with_count(n);
        self.shrink(n);
        out
    }
}
