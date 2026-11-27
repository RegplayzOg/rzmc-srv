use washi_nbt::Tag;

mod table {
    include!(concat!(env!("OUT_DIR"), "/defaults_gen.rs"));
}

fn entries_of(item: u32) -> &'static [(u16, u32)] {
    match table::ITEM_RANGES.get(item as usize) {
        Some(&(a, b)) => &table::ENTRIES[a as usize..b as usize],
        None => &[],
    }
}

fn cell(blob: u32) -> &'static Tag {
    table::CELLS[blob as usize].get_or_init(|| {
        let (off, len) = table::BLOB_RANGES[blob as usize];
        let bytes = &table::BLOB[off as usize..(off + len) as usize];
        washi_nbt::read_network_root(bytes).unwrap_or(Tag::Compound(washi_nbt::Compound::new()))
    })
}

pub fn is_loaded() -> bool {
    !table::ITEM_RANGES.is_empty()
}

pub fn item_count() -> usize {
    table::ITEM_RANGES.len()
}

pub fn default_component(item: u32, component: u16) -> Option<&'static Tag> {
    let e = entries_of(item);
    match e.binary_search_by_key(&component, |x| x.0) {
        Ok(i) => Some(cell(e[i].1)),
        Err(_) => None,
    }
}

pub fn default_component_ids(item: u32) -> impl Iterator<Item = u16> {
    entries_of(item).iter().map(|e| e.0)
}

pub fn default_components(item: u32) -> impl Iterator<Item = (u16, &'static Tag)> {
    entries_of(item).iter().map(|e| (e.0, cell(e.1)))
}

pub fn max_stack_size_default(item: u32) -> i32 {
    match default_component(item, crate::component::MAX_STACK_SIZE).and_then(Tag::as_int) {
        Some(v) => v,
        None => washi_data::extracted::latest::item_info(item)
            .map(|i| i.max_stack_size as i32)
            .unwrap_or(64),
    }
}

pub fn max_damage_default(item: u32) -> i32 {
    match default_component(item, crate::component::MAX_DAMAGE).and_then(Tag::as_int) {
        Some(v) => v,
        None => washi_data::extracted::latest::item_info(item)
            .map(|i| i.max_damage as i32)
            .unwrap_or(0),
    }
}
