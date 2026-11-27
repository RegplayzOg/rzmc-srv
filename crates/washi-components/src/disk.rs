use crate::codec::{err, R};
use crate::comps;
use crate::patch::ComponentPatch;
use crate::reg;
use crate::stack::ItemStack;
use washi_nbt::{Compound, Tag};

pub const MAX_COUNT: i32 = 99;

impl ItemStack {
    pub fn with_patch_normalised(item: u32, count: i32, patch: ComponentPatch) -> ItemStack {
        let mut s = ItemStack::new(item, count);
        for e in patch.entries() {
            match &e.value {
                Some(v) => s.set(e.component, v.clone()),
                None => s.remove(e.component),
            }
        }
        s
    }

    pub fn to_nbt(&self) -> Tag {
        let mut c = Compound::new();
        if self.is_empty() {
            return Tag::Compound(c);
        }
        let name = reg::name_of("minecraft:item", self.item()).unwrap_or("minecraft:air");
        c.insert("id", Tag::String(name.to_owned()));
        c.insert("count", Tag::Int(self.count()));
        if !self.patch().is_empty() {
            let mut comps_tag = Compound::new();
            for e in self.patch().entries() {
                let cname = crate::component::name_of(e.component).unwrap_or("");
                match &e.value {
                    Some(v) => {
                        if crate::component::is_persistent(e.component) {
                            comps_tag.insert(cname.to_owned(), v.clone());
                        }
                    }
                    None => {
                        comps_tag.insert(format!("!{cname}"), Tag::Compound(Compound::new()));
                    }
                }
            }
            if !comps_tag.is_empty() {
                c.insert("components", Tag::Compound(comps_tag));
            }
        }
        Tag::Compound(c)
    }

    pub fn from_nbt(tag: &Tag) -> R<ItemStack> {
        match tag {
            Tag::Compound(c) if c.is_empty() => Ok(ItemStack::empty()),
            _ => ItemStack::from_nbt_strict(tag),
        }
    }

    pub fn from_nbt_strict(tag: &Tag) -> R<ItemStack> {
        let Tag::Compound(c) = tag else {
            return err("expected a compound");
        };
        let Some(Tag::String(id)) = c.get("id") else {
            return err("missing id");
        };
        let Some(id) = reg::parse_identifier(id) else {
            return err("invalid item id");
        };
        let Some(item) = reg::id_of("minecraft:item", &id) else {
            return err(format!("unknown item {id}"));
        };
        if item == 0 {
            return err("item must not be air");
        }
        let count = match c.get("count") {
            None => 1,
            Some(t) => match crate::codec::num_of(t) {
                Some(n) => n.to_i32(),
                None => return err("count must be a number"),
            },
        };
        if !(1..=MAX_COUNT).contains(&count) {
            return err("count out of range");
        }
        let mut stack = ItemStack::new(item, count);
        if let Some(comps_tag) = c.get("components") {
            let Tag::Compound(cc) = comps_tag else {
                return err("components must be a map");
            };
            let keys: Vec<&str> = cc.keys().collect();
            let mut parsed: Vec<(u16, bool, &Tag)> = Vec::with_capacity(keys.len());
            for (k, v) in cc.iter() {
                let (removed, name) = match k.strip_prefix('!') {
                    Some(n) => (true, n),
                    None => (false, k),
                };
                let Some(ident) = reg::parse_identifier(name) else {
                    return err("invalid component key");
                };
                let Some(cid) = comps::id_of(&ident) else {
                    return err(format!("unknown component {ident}"));
                };
                if !crate::component::is_persistent(cid) {
                    return err("component is not persistent");
                }
                if removed && !matches!(v, Tag::Compound(_)) {
                    return err("removal marker must be a map");
                }
                parsed.push((cid, removed, v));
            }
            let mut normed: Vec<Option<Tag>> = Vec::with_capacity(parsed.len());
            for (cid, removed, v) in &parsed {
                normed.push(if *removed { None } else { Some(comps::norm(*cid, v)?) });
            }
            for i in crate::jorder::iteration_order(&keys) {
                let (cid, removed, _) = parsed[i];
                if removed {
                    stack.remove(cid);
                } else if let Some(n) = normed[i].take() {
                    stack.set(cid, n);
                }
            }
        }
        Ok(stack)
    }
}
