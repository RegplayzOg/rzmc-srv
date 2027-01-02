use rzmc_multiversion::data::{self, Dir, Phase};
use rzmc_multiversion::pipeline::raw;
use rzmc_multiversion::wire::{Eof, R, Reader};
use rzmc_multiversion::{Pipeline, take_malformed};
use rzmc_protocol::{PacketTranslator, RawPacket};

const FIXTURE: &str = include_str!("fixtures/recipe_book_add_777.hex");

fn decode_hex(s: &str) -> Vec<u8> {
    let s = s.trim();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

struct Layout {
    version: i32,
    template_stacks: bool,
    slot: &'static data::RegView,
    recipe: &'static data::RegView,
    items: usize,
    components: usize,
    categories: usize,
}

impl Layout {
    fn new(version: i32) -> Self {
        let len = |name: &str| data::view(version, name).unwrap().len();
        Self {
            version,
            template_stacks: version >= 775,
            slot: data::view(version, "slot_display").unwrap(),
            recipe: data::view(version, "recipe_display").unwrap(),
            items: len("item"),
            components: len("data_component_type"),
            categories: len("recipe_book_category"),
        }
    }

    fn item(&self, r: &mut Reader) -> R<()> {
        let id = r.varint()?;
        if id < 0 || id as usize >= self.items {
            return Err(Eof);
        }
        Ok(())
    }

    fn holder_set(&self, r: &mut Reader) -> R<()> {
        let v = r.varint()?;
        if v == 0 {
            r.str()?;
            return Ok(());
        }
        for _ in 0..v - 1 {
            self.item(r)?;
        }
        Ok(())
    }

    fn stack(&self, r: &mut Reader) -> R<()> {
        if self.template_stacks {
            self.item(r)?;
            if r.varint()? <= 0 {
                return Err(Eof);
            }
        } else {
            if r.varint()? <= 0 {
                return Err(Eof);
            }
            self.item(r)?;
        }
        let added = r.varint()?;
        let removed = r.varint()?;
        if added != 0 || removed != 0 {
            return Err(Eof);
        }
        Ok(())
    }

    fn slot(&self, r: &mut Reader) -> R<()> {
        let t = r.varint()?;
        let name = self.slot.name(t.max(0) as u32).ok_or(Eof)?;
        match name {
            "minecraft:empty" | "minecraft:any_fuel" => {}
            "minecraft:item" => self.item(r)?,
            "minecraft:item_stack" => self.stack(r)?,
            "minecraft:tag" => {
                if self.version >= 777 {
                    self.holder_set(r)?;
                } else {
                    r.str()?;
                }
            }
            "minecraft:smithing_trim" => {
                self.slot(r)?;
                self.slot(r)?;
                if r.varint()? <= 0 {
                    return Err(Eof);
                }
            }
            "minecraft:with_remainder" | "minecraft:dyed" => {
                self.slot(r)?;
                self.slot(r)?;
            }
            "minecraft:composite" => {
                for _ in 0..r.len()? {
                    self.slot(r)?;
                }
            }
            "minecraft:with_any_potion" => self.slot(r)?,
            "minecraft:only_with_component" => {
                self.slot(r)?;
                if r.varint()? as usize >= self.components {
                    return Err(Eof);
                }
            }
            _ => return Err(Eof),
        }
        Ok(())
    }

    fn recipe_display(&self, r: &mut Reader) -> R<()> {
        let t = r.varint()?;
        let name = self.recipe.name(t.max(0) as u32).ok_or(Eof)?;
        match name {
            "minecraft:crafting_shapeless" => {
                for _ in 0..r.len()? {
                    self.slot(r)?;
                }
                self.slot(r)?;
                self.slot(r)?;
            }
            "minecraft:crafting_shaped" => {
                let w = r.varint()?;
                let h = r.varint()?;
                let n = r.len()?;
                if n != (w * h) as usize {
                    return Err(Eof);
                }
                for _ in 0..n {
                    self.slot(r)?;
                }
                self.slot(r)?;
                self.slot(r)?;
            }
            "minecraft:furnace" => {
                for _ in 0..4 {
                    self.slot(r)?;
                }
                r.varint()?;
                r.f32()?;
            }
            "minecraft:stonecutter" => {
                for _ in 0..3 {
                    self.slot(r)?;
                }
            }
            "minecraft:smithing" => {
                for _ in 0..5 {
                    self.slot(r)?;
                }
            }
            _ => return Err(Eof),
        }
        Ok(())
    }

    fn packet(&self, body: &[u8]) -> R<usize> {
        let mut r = Reader::new(body);
        let n = r.len()?;
        for _ in 0..n {
            r.varint()?;
            self.recipe_display(&mut r)?;
            r.varint()?;
            if r.varint()? as usize >= self.categories {
                return Err(Eof);
            }
            if r.bool()? {
                for _ in 0..r.len()? {
                    self.holder_set(&mut r)?;
                }
            }
            r.u8()?;
        }
        r.bool()?;
        if !r.is_empty() {
            return Err(Eof);
        }
        Ok(n)
    }
}

#[test]
fn recipe_book_add_from_26_3_parses_for_every_older_client() {
    if !data::DATA_PRESENT {
        return;
    }
    let body = decode_hex(FIXTURE);
    let entries = Layout::new(777).packet(&body).expect("fixture must be valid 26.3");
    assert_eq!(entries, 1351);
    let id = data::packet_id(data::LATEST, Phase::Play, Dir::Clientbound, "recipe_book_add").unwrap();
    for client in [776, 775, 774] {
        let mut p = Pipeline::new(client, Phase::Play).unwrap();
        let mut out: Vec<RawPacket> = Vec::new();
        p.clientbound(raw(id, body.clone()), &mut out);
        assert_eq!(out.len(), 1, "client {client}");
        let name = data::packet_name(client, Phase::Play, Dir::Clientbound, out[0].id);
        assert_eq!(name, Some("recipe_book_add"), "client {client}");
        let parsed = Layout::new(client).packet(&out[0].body);
        assert_eq!(parsed, Ok(entries), "client {client}: output does not parse to the last byte");
        let malformed = take_malformed();
        assert!(malformed.is_empty(), "client {client}: {malformed:?}");
    }
}
