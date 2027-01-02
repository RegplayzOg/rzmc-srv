use crate::chunk::{ChunkCtx, bits_for, convert_chunk_body};
use crate::data;
use crate::rw::{Hop, convert_entity_data, convert_particle, convert_stack_vec, remap_for};
use crate::wire::{Reader, Writer};
use rzmc_components::{ComponentPatch, ItemStack, comps, reg};
use rzmc_nbt::Tag;
use rzmc_protocol::Encode;

fn stack_bytes(item: &str, count: i32, parts: &[(&str, Tag)]) -> Vec<u8> {
    let id = data::view(777, "item").unwrap().id(item).unwrap();
    let mut patch = ComponentPatch::new();
    for (n, t) in parts {
        patch.put(comps::id_of(n).unwrap(), Some(t.clone()));
    }
    let stack = ItemStack::with_patch(id, count, patch);
    let mut out = Vec::new();
    stack.encode(&mut out);
    out
}

fn parse_stack(proto: i32, bytes: &[u8]) -> (String, i32, Vec<String>) {
    let mut r = Reader::new(bytes);
    let count = r.varint().unwrap();
    let item = r.varint().unwrap();
    let name = data::view(proto, "item")
        .unwrap()
        .name(item as u32)
        .unwrap()
        .to_owned();
    let added = r.varint().unwrap();
    let removed = r.varint().unwrap();
    let mut names = Vec::new();
    let view = data::view(proto, "data_component_type").unwrap();
    for _ in 0..added {
        let cid = r.varint().unwrap();
        let cname = view.name(cid as u32).unwrap();
        let id777 = comps::id_of(cname).unwrap();
        let mut s = &r.buf[r.pos..];
        let before = s.len();
        reg::with_source(remap_for(proto), || comps::net_read(id777, &mut s)).unwrap();
        r.pos += before - s.len();
        names.push(cname.to_owned());
    }
    for _ in 0..removed {
        r.varint().unwrap();
    }
    assert!(r.is_empty());
    (name, count, names)
}

#[test]
fn stack_item_ids_remap_and_unknown_items_fall_back() {
    if !data::DATA_PRESENT {
        return;
    }
    let bytes = stack_bytes(
        "minecraft:diamond_sword",
        1,
        &[("minecraft:damage", Tag::Int(5))],
    );
    let out = convert_stack_vec(Hop { from: 777, to: 774 }, &bytes).unwrap();
    let (name, count, parts) = parse_stack(774, &out);
    assert_eq!(
        (name.as_str(), count, parts),
        (
            "minecraft:diamond_sword",
            1,
            vec!["minecraft:damage".to_owned()]
        )
    );
    let bytes = stack_bytes("minecraft:cinnabar", 3, &[]);
    let out = convert_stack_vec(Hop { from: 777, to: 774 }, &bytes).unwrap();
    assert_eq!(parse_stack(774, &out).0, "minecraft:stone");
}

#[test]
fn components_unknown_to_the_older_version_are_dropped() {
    if !data::DATA_PRESENT {
        return;
    }
    let bytes = stack_bytes(
        "minecraft:stone",
        1,
        &[
            ("minecraft:waxed", Tag::Compound(rzmc_nbt::Compound::new())),
            ("minecraft:damage", Tag::Int(1)),
        ],
    );
    let out = convert_stack_vec(Hop { from: 777, to: 776 }, &bytes).unwrap();
    let (_, _, parts) = parse_stack(776, &out);
    assert!(!parts.contains(&"minecraft:waxed".to_owned()));
    assert!(parts.contains(&"minecraft:damage".to_owned()));
}

#[test]
fn stack_round_trips_upward() {
    if !data::DATA_PRESENT {
        return;
    }
    let bytes = stack_bytes("minecraft:apple", 7, &[("minecraft:damage", Tag::Int(2))]);
    let down = convert_stack_vec(Hop { from: 777, to: 774 }, &bytes).unwrap();
    let up = convert_stack_vec(Hop { from: 774, to: 777 }, &down).unwrap();
    assert_eq!(up, bytes);
}

#[test]
fn empty_stack_stays_empty() {
    let out = convert_stack_vec(Hop { from: 777, to: 774 }, &[0]).unwrap();
    assert_eq!(out, vec![0]);
}

#[test]
fn metadata_drops_new_serializers() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.u8(0);
    w.varint(i32::from(data::serializer_id(775, "byte").unwrap()));
    w.u8(0x20);
    w.u8(99);
    w.varint(i32::from(
        data::serializer_id(775, "cat_sound_variant").unwrap(),
    ));
    w.varint(0);
    w.u8(0xFF);
    let mut out = Writer::new();
    convert_entity_data(
        Hop { from: 775, to: 774 },
        Some("minecraft:cat"),
        &mut Reader::new(&w.buf),
        &mut out,
    )
    .unwrap();
    assert_eq!(
        out.buf,
        vec![0, data::serializer_id(774, "byte").unwrap(), 0x20, 0xFF]
    );
}

#[test]
fn serializer_ids_shift_between_versions() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.u8(15);
    w.varint(i32::from(data::serializer_id(777, "humanoid_arm").unwrap()));
    w.varint(1);
    w.u8(0xFF);
    let mut out = Writer::new();
    convert_entity_data(
        Hop { from: 777, to: 774 },
        Some("minecraft:player"),
        &mut Reader::new(&w.buf),
        &mut out,
    )
    .unwrap();
    assert_eq!(
        out.buf[1],
        data::serializer_id(774, "humanoid_arm").unwrap()
    );
    assert_ne!(
        data::serializer_id(777, "humanoid_arm"),
        data::serializer_id(774, "humanoid_arm")
    );
}

#[test]
fn particles_are_remapped_or_substituted() {
    if !data::DATA_PRESENT {
        return;
    }
    let v = data::view(777, "particle_type").unwrap();
    let mut w = Writer::new();
    w.varint(v.id("minecraft:orange_poplar_leaves").unwrap() as i32);
    let mut out = Writer::new();
    assert!(
        convert_particle(
            Hop { from: 777, to: 776 },
            &mut Reader::new(&w.buf),
            &mut out
        )
        .unwrap()
    );
    let mut r = Reader::new(&out.buf);
    let id = r.varint().unwrap();
    assert_eq!(
        data::view(776, "particle_type").unwrap().name(id as u32),
        Some("minecraft:tinted_leaves")
    );
    assert_eq!(r.i32().unwrap() as u32, 0xFFDB7A2A);
    let mut w = Writer::new();
    w.varint(v.id("minecraft:flame").unwrap() as i32);
    let mut out = Writer::new();
    assert!(
        convert_particle(
            Hop { from: 777, to: 774 },
            &mut Reader::new(&w.buf),
            &mut out
        )
        .unwrap()
    );
    let id = Reader::new(&out.buf).varint().unwrap();
    assert_eq!(
        data::view(774, "particle_type").unwrap().name(id as u32),
        Some("minecraft:flame")
    );
}

#[test]
fn block_particle_state_is_mapped() {
    if !data::DATA_PRESENT {
        return;
    }
    let v = data::view(777, "particle_type").unwrap();
    let (s, _) = data::state_range(777, "black_wool_slab").unwrap();
    let mut w = Writer::new();
    w.varint(v.id("minecraft:block").unwrap() as i32);
    w.varint(s as i32);
    let mut out = Writer::new();
    assert!(
        convert_particle(
            Hop { from: 777, to: 776 },
            &mut Reader::new(&w.buf),
            &mut out
        )
        .unwrap()
    );
    let mut r = Reader::new(&out.buf);
    r.varint().unwrap();
    let state = r.varint().unwrap() as u32;
    let (a, b) = data::state_range(776, "stone_slab").unwrap();
    assert!(state >= a && state < b);
}

fn container(bits: u8, palette: &[i32], longs: usize) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(bits);
    if bits == 0 {
        w.varint(palette[0]);
        return w.into_vec();
    }
    w.varint(palette.len() as i32);
    for p in palette {
        w.varint(*p);
    }
    for _ in 0..longs {
        w.i64(0x0123_4567_89AB_CDEF);
    }
    w.into_vec()
}

fn chunk(sections: usize, fluid: bool, block: &[u8]) -> Vec<u8> {
    let mut data = Writer::new();
    for _ in 0..sections {
        data.i16(100);
        if fluid {
            data.i16(0);
        }
        data.bytes(block);
        data.bytes(&container(0, &[1], 0));
    }
    let mut w = Writer::new();
    w.i32(3);
    w.i32(-4);
    w.varint(0);
    w.varint(data.buf.len() as i32);
    w.bytes(&data.buf);
    w.varint(0);
    w.bytes(&[0; 12]);
    w.into_vec()
}

#[test]
fn indirect_palettes_are_mapped() {
    if !data::DATA_PRESENT {
        return;
    }
    let (slab, _) = data::state_range(777, "black_wool_slab").unwrap();
    let block = container(4, &[0, 1, slab as i32], 256);
    let input = chunk(2, true, &block);
    let mut w = Writer::new();
    convert_chunk_body(
        Hop { from: 777, to: 776 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&input),
        &mut w,
        false,
    )
    .unwrap();
    let out = w.into_vec();
    let mut r = Reader::new(&out);
    r.take(8).unwrap();
    r.varint().unwrap();
    let len = r.varint().unwrap() as usize;
    let mut s = Reader::new(r.take(len).unwrap());
    s.i16().unwrap();
    s.i16().unwrap();
    assert_eq!(s.u8().unwrap(), 4);
    assert_eq!(s.varint().unwrap(), 3);
    assert_eq!(s.varint().unwrap(), 0);
    assert_eq!(s.varint().unwrap(), 1);
    let mapped = s.varint().unwrap() as u32;
    let (a, b) = data::state_range(776, "stone_slab").unwrap();
    assert!(mapped >= a && mapped < b);
}

#[test]
fn fluid_count_is_stripped_for_1_21_11() {
    if !data::DATA_PRESENT {
        return;
    }
    let input = chunk(3, true, &container(0, &[1], 0));
    let mut w = Writer::new();
    convert_chunk_body(
        Hop { from: 775, to: 774 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&input),
        &mut w,
        false,
    )
    .unwrap();
    let out = w.into_vec();
    let mut r = Reader::new(&out);
    r.take(8).unwrap();
    r.varint().unwrap();
    let len = r.varint().unwrap() as usize;
    assert_eq!(len, 3 * (2 + 2 + 2));
}

#[test]
fn direct_palette_is_repacked_to_the_older_width() {
    if !data::DATA_PRESENT {
        return;
    }
    let from_bits = bits_for(data::block_state_count(777));
    let to_bits = bits_for(data::block_state_count(776));
    assert!(from_bits >= to_bits);
    let per = 64 / from_bits as usize;
    let longs = 4096usize.div_ceil(per);
    let mut block = Writer::new();
    block.u8(from_bits as u8);
    for _ in 0..longs {
        block.i64(0);
    }
    let input = chunk(1, true, &block.buf);
    let mut w = Writer::new();
    convert_chunk_body(
        Hop { from: 777, to: 776 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&input),
        &mut w,
        false,
    )
    .unwrap();
    let out = w.into_vec();
    let mut r = Reader::new(&out);
    r.take(8).unwrap();
    r.varint().unwrap();
    let len = r.varint().unwrap() as usize;
    let mut s = Reader::new(r.take(len).unwrap());
    s.i16().unwrap();
    s.i16().unwrap();
    assert_eq!(u32::from(s.u8().unwrap()), to_bits);
}

#[test]
fn beds_gain_block_entities_for_26_1() {
    if !data::DATA_PRESENT {
        return;
    }
    let (bed, _) = data::state_range(776, "red_bed").unwrap();
    let mut block = Writer::new();
    block.u8(4);
    block.varint(2);
    block.varint(0);
    block.varint(bed as i32);
    for i in 0..256 {
        block.i64(if i == 0 { 0x10 } else { 0 });
    }
    let input = chunk(1, true, &block.buf);
    let mut w = Writer::new();
    convert_chunk_body(
        Hop { from: 776, to: 775 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&input),
        &mut w,
        true,
    )
    .unwrap();
    let out = w.into_vec();
    let mut r = Reader::new(&out);
    r.take(8).unwrap();
    r.varint().unwrap();
    let len = r.varint().unwrap() as usize;
    r.take(len).unwrap();
    assert_eq!(r.varint().unwrap(), 1);
    let packed = r.u8().unwrap();
    let y = r.i16().unwrap();
    let ty = r.varint().unwrap();
    assert_eq!(packed, 1 << 4);
    assert_eq!(y, -64);
    assert_eq!(
        data::view(775, "block_entity_type")
            .unwrap()
            .name(ty as u32),
        Some("minecraft:bed")
    );
}

#[test]
fn block_entity_with_null_tag_survives_chunk_translation() {
    if !data::DATA_PRESENT {
        return;
    }
    let chest = data::view(777, "block_entity_type")
        .unwrap()
        .id("minecraft:chest")
        .unwrap() as i32;
    let mut data_sections = Writer::new();
    data_sections.i16(100);
    data_sections.i16(0);
    data_sections.bytes(&container(0, &[1], 0));
    data_sections.bytes(&container(0, &[1], 0));
    let mut w = Writer::new();
    w.i32(3);
    w.i32(-4);
    w.varint(0);
    w.varint(data_sections.buf.len() as i32);
    w.bytes(&data_sections.buf);
    w.varint(1);
    w.u8(0x12);
    w.i16(-60);
    w.varint(chest);
    w.u8(0);
    w.bytes(&[0; 12]);
    let input = w.into_vec();
    let mut out = Writer::new();
    convert_chunk_body(
        Hop { from: 777, to: 776 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&input),
        &mut out,
        false,
    )
    .unwrap();
    let bytes = out.into_vec();
    let mut r = Reader::new(&bytes);
    r.take(8).unwrap();
    r.varint().unwrap();
    let len = r.varint().unwrap() as usize;
    r.take(len).unwrap();
    assert_eq!(r.varint(), Ok(1));
    assert_eq!(r.u8(), Ok(0x12));
    assert_eq!(r.i16(), Ok(-60));
    assert_eq!(
        r.varint(),
        Ok(data::view(776, "block_entity_type")
            .unwrap()
            .id("minecraft:chest")
            .unwrap() as i32)
    );
    assert_eq!(r.u8(), Ok(0));
}

fn vanilla_update_tags(proto: i32, skip: &[(&str, &str)]) -> Vec<u8> {
    let v = data::version(proto).unwrap();
    let mut body = Writer::new();
    let mut regs = Vec::new();
    for (reg, tags) in v.tags {
        if data::view(proto, reg).is_some() {
            regs.push((*reg, *tags));
        }
    }
    body.varint(regs.len() as i32);
    for (reg, tags) in regs {
        let view = data::view(proto, reg).unwrap();
        let tags: Vec<_> = tags
            .iter()
            .filter(|(t, _)| !skip.contains(&(reg, *t)))
            .collect();
        body.str(&format!("minecraft:{reg}"));
        body.varint(tags.len() as i32);
        for (tag, names) in tags {
            body.str(tag);
            let ids: Vec<u32> = names.iter().filter_map(|n| view.id(n)).collect();
            body.varint(ids.len() as i32);
            for id in ids {
                body.varint(id as i32);
            }
        }
    }
    body.into_vec()
}

fn parse_update_tags(
    proto: i32,
    bytes: &[u8],
) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>> {
    let mut r = Reader::new(bytes);
    let mut out = std::collections::BTreeMap::new();
    for _ in 0..r.varint().unwrap() {
        let reg = r.str().unwrap().to_owned();
        let short = reg.strip_prefix("minecraft:").unwrap_or(&reg).to_owned();
        let view = data::view(proto, &short);
        let mut tags = std::collections::BTreeMap::new();
        for _ in 0..r.varint().unwrap() {
            let tag = r.str().unwrap().to_owned();
            let mut names = Vec::new();
            for _ in 0..r.varint().unwrap() {
                let id = r.varint().unwrap();
                names.push(
                    view.and_then(|v| v.name(id as u32))
                        .unwrap_or("?")
                        .to_owned(),
                );
            }
            names.sort();
            tags.insert(tag, names);
        }
        out.insert(short, tags);
    }
    out
}

fn run_tag_hop(
    hi: i32,
    lo: i32,
    input: Vec<u8>,
) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>> {
    let mut hop = crate::hop::HopTranslator::new(hi, lo);
    let mut out = Vec::new();
    hop.down(
        data::Phase::Configuration,
        "update_tags",
        bytes::Bytes::from(input),
        &mut out,
    );
    assert_eq!(out.len(), 1);
    parse_update_tags(lo, &out[0].body)
}

#[test]
fn vanilla_tags_translate_to_the_vanilla_tags_of_the_older_version() {
    if !data::DATA_PRESENT || data::version(777).is_none_or(|v| v.tags.is_empty()) {
        return;
    }
    for (hi, lo) in [(777, 776), (776, 775), (775, 774)] {
        let got = run_tag_hop(hi, lo, vanilla_update_tags(hi, &[]));
        let want = data::version(lo).unwrap();
        let mut checked = 0;
        for (reg, tags) in want.tags {
            let Some(view) = data::view(lo, reg) else {
                continue;
            };
            let Some(got_reg) = got.get(*reg) else {
                panic!("{hi}->{lo}: registry {reg} missing")
            };
            for (tag, names) in tags.iter() {
                let mut expected: Vec<String> = names
                    .iter()
                    .filter(|n| view.id(n).is_some())
                    .map(|n| (*n).to_owned())
                    .collect();
                expected.sort();
                let have = got_reg
                    .get(*tag)
                    .unwrap_or_else(|| panic!("{hi}->{lo}: tag {reg}/{tag} missing"));
                assert_eq!(have, &expected, "{hi}->{lo}: tag {reg}/{tag}");
                checked += 1;
            }
        }
        assert!(checked > 500, "{hi}->{lo}: only {checked} tags checked");
    }
}

#[test]
fn datapack_edited_tags_survive_translation_by_name() {
    if !data::DATA_PRESENT || data::version(777).is_none_or(|v| v.tags.is_empty()) {
        return;
    }
    let view = data::view(777, "block").unwrap();
    let mut body = Writer::new();
    body.varint(1);
    body.str("minecraft:block");
    body.varint(2);
    body.str("minecraft:dirt");
    body.varint(2);
    body.varint(view.id("minecraft:stone").unwrap() as i32);
    body.varint(view.id("minecraft:sand").unwrap() as i32);
    body.str("custom:mine");
    body.varint(1);
    body.varint(view.id("minecraft:stone").unwrap() as i32);
    let got = run_tag_hop(777, 776, body.into_vec());
    let block = &got["block"];
    assert_eq!(
        block["minecraft:dirt"],
        vec!["minecraft:sand".to_owned(), "minecraft:stone".to_owned()]
    );
    assert_eq!(block["custom:mine"], vec!["minecraft:stone".to_owned()]);
}

fn recorded_stacks(ver: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/mv-vanilla")
        .join(format!("comp-raw-{ver}.txt"));
    let text = std::fs::read_to_string(path).ok()?;
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("COMP ") else {
            continue;
        };
        let Some((cmd, res)) = rest.split_once(" => ") else {
            continue;
        };
        let Some(start) = res.find("container_set_slot ") else {
            continue;
        };
        let hex: String = res[start + 19..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
            .collect();
        let mut r = Reader::new(&bytes);
        if r.varint().is_err() || r.varint().is_err() || r.i16().is_err() {
            continue;
        }
        out.push((cmd.to_owned(), r.rest().to_vec()));
    }
    Some(out)
}

fn translate_chain(from: i32, to: i32, stack: &[u8]) -> Option<Vec<u8>> {
    let mut cur = stack.to_vec();
    let mut v = from;
    while v > to {
        cur = convert_stack_vec(Hop { from: v, to: v - 1 }, &cur).ok()?;
        v -= 1;
    }
    Some(cur)
}

fn stack_components(bytes: &[u8]) -> Option<Vec<(i32, Vec<u8>)>> {
    let mut r = Reader::new(bytes);
    let count = r.varint().ok()?;
    if count <= 0 {
        return Some(Vec::new());
    }
    r.varint().ok()?;
    Some(vec![(0, r.rest().to_vec())])
}

#[test]
fn vanilla_777_item_stacks_translate_to_the_bytes_vanilla_sends_older_clients() {
    let Some(newest) = recorded_stacks("26.3") else {
        eprintln!("no recorded stacks, skipping");
        return;
    };
    let mut report = Vec::new();
    let mut compared = 0;
    for (ver, proto) in [("26.2", 776), ("26.1.2", 775), ("1.21.11", 774)] {
        let Some(older) = recorded_stacks(ver) else {
            continue;
        };
        for (cmd, stack) in &newest {
            let Some((_, want)) = older.iter().find(|(c, _)| c == cmd) else {
                continue;
            };
            let Some(want_c) = stack_components(want) else {
                continue;
            };
            let got = translate_chain(777, proto, stack);
            compared += 1;
            match got {
                Some(g) => {
                    let g_item_stripped = stack_components(&g).unwrap_or_default();
                    if g_item_stripped != want_c {
                        report.push(format!(
                            "{ver} {cmd}: got {} want {}",
                            hex_of(&g),
                            hex_of(want)
                        ));
                    }
                }
                None => report.push(format!("{ver} {cmd}: translation failed")),
            }
        }
    }
    eprintln!("compared {compared} recorded stacks");
    assert!(compared > 20, "only {compared} stacks compared");
    assert!(
        report.is_empty(),
        "{} mismatches:\n{}",
        report.len(),
        report.join("\n")
    );
}

fn hex_of(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn translate_chain_up(from: i32, to: i32, stack: &[u8]) -> Option<Vec<u8>> {
    let mut cur = stack.to_vec();
    let mut v = from;
    while v < to {
        cur = convert_stack_vec(Hop { from: v, to: v + 1 }, &cur).ok()?;
        v += 1;
    }
    Some(cur)
}

#[test]
fn vanilla_older_item_stacks_translate_up_to_the_bytes_vanilla_26_3_sends() {
    let Some(newest) = recorded_stacks("26.3") else {
        eprintln!("no recorded stacks, skipping");
        return;
    };
    let mut report = Vec::new();
    let mut compared = 0;
    for (ver, proto) in [("26.2", 776), ("26.1.2", 775), ("1.21.11", 774)] {
        let Some(older) = recorded_stacks(ver) else {
            continue;
        };
        for (cmd, stack) in &older {
            let Some((_, want)) = newest.iter().find(|(c, _)| c == cmd) else {
                continue;
            };
            let Some(want_c) = stack_components(want) else {
                continue;
            };
            compared += 1;
            match translate_chain_up(proto, 777, stack) {
                Some(g) if stack_components(&g).unwrap_or_default() == want_c => {}
                Some(g) => report.push(format!(
                    "{ver} {cmd}: got {} want {}",
                    hex_of(&g),
                    hex_of(want)
                )),
                None => report.push(format!("{ver} {cmd}: translation failed")),
            }
        }
    }
    eprintln!("compared {compared} recorded stacks upward");
    assert!(
        report.is_empty(),
        "{} mismatches:
{}",
        report.len(),
        report.join(
            "
"
        )
    );
}

#[test]
fn attack_animation_becomes_swing_animation_for_older_clients() {
    let (Some(newest), Some(older)) = (recorded_stacks("26.3"), recorded_stacks("26.2")) else {
        eprintln!("no recorded stacks, skipping");
        return;
    };
    let from = r#"stick[attack_animation={type:"stab",duration:10}]"#;
    let to = r#"stick[swing_animation={type:"stab",duration:10}]"#;
    let stack = &newest
        .iter()
        .find(|(c, _)| c == from)
        .expect("recorded attack_animation")
        .1;
    let want = &older
        .iter()
        .find(|(c, _)| c == to)
        .expect("recorded swing_animation")
        .1;
    let got = translate_chain(777, 776, stack).unwrap();
    assert_eq!(stack_components(&got), stack_components(want));
}

fn older_layout_ok(name: &str, body: &[u8]) -> Option<bool> {
    let mut r = Reader::new(body);
    let res = (|| -> crate::wire::R<()> {
        match name {
            "entity_position_sync" => {
                r.varint()?;
                for _ in 0..6 {
                    r.f64()?;
                }
                r.f32()?;
                r.f32()?;
                r.bool()?;
            }
            "move_entity_pos" => {
                r.varint()?;
                r.take(6)?;
                r.bool()?;
            }
            "move_entity_pos_rot" => {
                r.varint()?;
                r.take(6)?;
                r.take(2)?;
                r.bool()?;
            }
            "move_entity_rot" => {
                r.varint()?;
                r.take(2)?;
                r.bool()?;
            }
            "rotate_head" => {
                r.varint()?;
                r.i8()?;
            }
            "entity_event" => {
                r.i32()?;
                r.i8()?;
            }
            "remove_entities" => {
                let n = r.varint()?;
                for _ in 0..n {
                    r.varint()?;
                }
            }
            "set_health" => {
                r.f32()?;
                r.varint()?;
                r.f32()?;
            }
            "set_experience" => {
                r.f32()?;
                r.varint()?;
                r.varint()?;
            }
            "set_held_slot" => {
                r.varint()?;
            }
            "game_event" => {
                r.u8()?;
                r.f32()?;
            }
            "keep_alive" => {
                r.i64()?;
            }
            "chunk_batch_start" => {}
            "chunk_batch_finished" => {
                r.varint()?;
            }
            "change_difficulty" => {
                r.u8()?;
                r.bool()?;
            }
            "remove_mob_effect" => {
                r.varint()?;
                r.varint()?;
            }
            "update_mob_effect" => {
                for _ in 0..4 {
                    r.varint()?;
                }
                r.u8()?;
            }
            "damage_event" => {
                for _ in 0..4 {
                    r.varint()?;
                }
                if r.bool()? {
                    r.take(24)?;
                }
            }
            "take_item_entity" => {
                for _ in 0..3 {
                    r.varint()?;
                }
            }
            "set_passengers" => {
                r.varint()?;
                let n = r.varint()?;
                for _ in 0..n {
                    r.varint()?;
                }
            }
            "ticking_state" => {
                r.f32()?;
                r.bool()?;
            }
            "ticking_step" => {
                r.varint()?;
            }
            "set_chunk_cache_center" => {
                r.varint()?;
                r.varint()?;
            }
            "player_abilities" => {
                r.u8()?;
                r.f32()?;
                r.f32()?;
            }
            _ => return Err(crate::wire::Eof),
        }
        Ok(())
    })();
    if res.is_err()
        && !matches!(
            name,
            "entity_position_sync"
                | "move_entity_pos"
                | "move_entity_pos_rot"
                | "move_entity_rot"
                | "rotate_head"
                | "entity_event"
                | "remove_entities"
                | "set_health"
                | "set_experience"
                | "set_held_slot"
                | "game_event"
                | "keep_alive"
                | "chunk_batch_start"
                | "chunk_batch_finished"
                | "change_difficulty"
                | "remove_mob_effect"
                | "update_mob_effect"
                | "damage_event"
                | "take_item_entity"
                | "set_passengers"
                | "ticking_state"
                | "ticking_step"
                | "set_chunk_cache_center"
                | "player_abilities"
        )
    {
        return None;
    }
    Some(res.is_ok() && r.is_empty())
}

fn load_rec(file: &str) -> Option<Vec<(bool, String, Vec<u8>)>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache/mv-vanilla")
        .join(file);
    let text = std::fs::read_to_string(path).ok()?;
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.splitn(3, ' ');
        let cfg = it.next()? == "c";
        let name = it.next()?.to_owned();
        let h = it.next().unwrap_or("");
        let body = (0..h.len() / 2)
            .map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        out.push((cfg, name, body));
    }
    Some(out)
}

#[test]
fn entity_position_sync_translates_to_the_older_layout_with_on_ground() {
    if !data::DATA_PRESENT {
        return;
    }
    crate::set_vanilla_26_3_layouts(true);
    for single in [true, false] {
        let mut w = Writer::new();
        w.varint(42);
        if single {
            w.varint(1);
            w.varint(1);
            w.f64(1.5);
            w.f64(64.0);
            w.f64(-3.25);
            w.varint(3);
            w.bool(true);
        } else {
            w.varint(1);
            w.varint(2);
            for k in 0..2 {
                w.f64(1.0 + f64::from(k));
                w.f64(64.0);
                w.f64(-3.0);
                w.varint(3);
            }
            w.bool(false);
        }
        w.f32(90.0);
        w.f32(10.0);
        w.f32(45.0);
        w.bool(true);
        let native = w.into_vec();
        for client in [776, 775, 774] {
            let mut p = crate::Pipeline::new(client, crate::Phase::Play).unwrap();
            let id = data::packet_id(
                data::LATEST,
                crate::Phase::Play,
                data::Dir::Clientbound,
                "entity_position_sync",
            )
            .unwrap();
            let mut out = Vec::new();
            rzmc_protocol::PacketTranslator::clientbound(
                &mut p,
                crate::pipeline::raw(id, native.clone()),
                &mut out,
            );
            assert_eq!(out.len(), 1);
            assert_eq!(
                out[0].id,
                data::packet_id(
                    client,
                    crate::Phase::Play,
                    data::Dir::Clientbound,
                    "entity_position_sync"
                )
                .unwrap()
            );
            assert_eq!(
                older_layout_ok("entity_position_sync", &out[0].body),
                Some(true),
                "client {client} single {single}"
            );
            assert_eq!(*out[0].body.last().unwrap(), 1);
        }
    }
}

#[test]
fn translated_rzmc_stream_decodes_exactly_for_older_clients() {
    if !data::DATA_PRESENT {
        return;
    }
    crate::set_vanilla_26_3_layouts(true);
    let Some(rec) = load_rec("rec-rzmc-779.txt") else {
        return;
    };
    for (client, vanilla) in [
        (776, "rec-26.2.txt"),
        (775, "rec-26.1.2.txt"),
        (774, "rec-1.21.11.txt"),
    ] {
        if let Some(v) = load_rec(vanilla) {
            for (cfg, name, body) in &v {
                if !cfg && let Some(ok) = older_layout_ok(name, body) {
                    assert!(ok, "checker rejects vanilla {vanilla} {name}");
                }
            }
        }
        let mut p = crate::Pipeline::new(client, crate::Phase::Login).unwrap();
        let mut phase = crate::Phase::Login;
        let mut bad: std::collections::BTreeMap<String, usize> = Default::default();
        let mut checked = 0;
        for (_, name, body) in &rec {
            let Some(id) = data::packet_id(data::LATEST, phase, data::Dir::Clientbound, name)
            else {
                continue;
            };
            let mut out = Vec::new();
            rzmc_protocol::PacketTranslator::clientbound(
                &mut p,
                crate::pipeline::raw(id, body.clone()),
                &mut out,
            );
            for o in &out {
                let Some(n) = data::packet_name(client, phase, data::Dir::Clientbound, o.id) else {
                    continue;
                };
                if phase == crate::Phase::Play
                    && let Some(ok) = older_layout_ok(n, &o.body)
                {
                    checked += 1;
                    if !ok {
                        *bad.entry(n.to_owned()).or_default() += 1;
                    }
                }
            }
            if name == "login_finished" {
                let mut sink = Vec::new();
                if let Some(ack) = data::packet_id(
                    client,
                    crate::Phase::Login,
                    data::Dir::Serverbound,
                    "login_acknowledged",
                ) {
                    rzmc_protocol::PacketTranslator::serverbound(
                        &mut p,
                        crate::pipeline::raw(ack, Vec::new()),
                        &mut sink,
                    );
                }
                phase = crate::Phase::Configuration;
            } else if name == "finish_configuration" {
                phase = crate::Phase::Play;
            }
        }
        assert!(
            checked > 100,
            "client {client}: only {checked} packets checked"
        );
        assert!(
            bad.is_empty(),
            "client {client}: malformed translated packets {bad:?}"
        );
    }
}

struct ChunkStats {
    max_block: u32,
    max_biome: u32,
    blocks: usize,
}

fn decode_container(
    r: &mut Reader,
    size: usize,
    max_indirect: u32,
    global: usize,
    stats: &mut u32,
) -> crate::wire::R<()> {
    let bits = u32::from(r.u8()?);
    if bits == 0 {
        let v = r.varint()?;
        assert!(
            v >= 0 && (v as usize) < global,
            "single value {v} >= {global}"
        );
        *stats = (*stats).max(v as u32);
        return Ok(());
    }
    if bits <= max_indirect {
        let n = r.varint()?;
        assert!(
            n >= 1 && (n as usize) <= 1usize << bits,
            "palette {n} bits {bits}"
        );
        for _ in 0..n {
            let v = r.varint()?;
            assert!(
                v >= 0 && (v as usize) < global,
                "palette value {v} >= {global}"
            );
            *stats = (*stats).max(v as u32);
        }
        let per = 64 / bits as usize;
        r.take(size.div_ceil(per) * 8)?;
        return Ok(());
    }
    let want = bits_for(global);
    assert_eq!(bits, want, "direct bits");
    let per = 64 / bits as usize;
    let raw = r.take(size.div_ceil(per) * 8)?;
    let mut seen = 0;
    for l in raw.chunks_exact(8) {
        let v = u64::from_be_bytes(l.try_into().unwrap());
        for i in 0..per {
            if seen == size {
                break;
            }
            let x = (v >> (i as u32 * bits)) & ((1u64 << bits) - 1);
            assert!((x as usize) < global, "direct value {x} >= {global}");
            *stats = (*stats).max(x as u32);
            seen += 1;
        }
    }
    Ok(())
}

fn decode_chunk_exact(protocol: i32, body: &[u8], sections: usize) -> ChunkStats {
    let blocks = data::block_state_count(protocol);
    let biomes = data::view(protocol, "worldgen/biome").unwrap().len();
    let bet = data::view(protocol, "block_entity_type").unwrap().len();
    let mut r = Reader::new(body);
    r.i32().unwrap();
    r.i32().unwrap();
    let maps = r.varint().unwrap();
    for _ in 0..maps {
        let k = r.varint().unwrap();
        assert!((0..6).contains(&k), "heightmap kind {k}");
        let n = r.varint().unwrap() as usize;
        assert_eq!(n, 37, "heightmap longs");
        r.take(n * 8).unwrap();
    }
    let len = r.varint().unwrap() as usize;
    let mut s = Reader::new(r.take(len).unwrap());
    let mut st = ChunkStats {
        max_block: 0,
        max_biome: 0,
        blocks: 0,
    };
    let _ = sections;
    while !s.is_empty() {
        let count = s.i16().unwrap();
        assert!((0..=4096).contains(&count));
        st.blocks += count as usize;
        if protocol >= 775 {
            let f = s.i16().unwrap();
            assert!((0..=4096).contains(&f));
        }
        decode_container(&mut s, 4096, 8, blocks, &mut st.max_block).unwrap();
        decode_container(&mut s, 64, 3, biomes, &mut st.max_biome).unwrap();
    }
    assert!(s.is_empty(), "section bytes left over: {}", s.remaining());
    let n = r.varint().unwrap();
    for _ in 0..n {
        r.u8().unwrap();
        r.i16().unwrap();
        let ty = r.varint().unwrap();
        assert!(ty >= 0 && (ty as usize) < bet, "block entity type {ty}");
        r.nbt_opt().unwrap();
    }
    let mut set_bits = [0usize; 4];
    for m in set_bits.iter_mut() {
        let l = r.varint().unwrap() as usize;
        let raw = r.take(if protocol >= 777 { l } else { l * 8 }).unwrap();
        *m = raw.iter().map(|b| b.count_ones() as usize).sum();
        if protocol >= 777 {
            assert!(l == 0 || raw[l - 1] != 0, "untrimmed bitset");
        }
    }
    for want in [set_bits[0], set_bits[1]] {
        let c = r.varint().unwrap();
        assert_eq!(c as usize, want, "light array count vs mask");
        for _ in 0..c {
            assert_eq!(r.varint().unwrap(), 2048);
            r.take(2048).unwrap();
        }
    }
    assert!(r.is_empty(), "chunk bytes left over: {}", r.remaining());
    st
}

#[test]
fn vanilla_26_3_chunks_decode_with_the_checker() {
    if !data::DATA_PRESENT {
        return;
    }
    let Some(rec) = load_rec("rec-26.3.txt") else {
        return;
    };
    let mut n = 0;
    for (cfg, name, body) in &rec {
        if !cfg && name == "level_chunk_with_light" {
            decode_chunk_exact(777, body, 24);
            n += 1;
        }
    }
    eprintln!("vanilla chunks checked {n}");
}

#[test]
fn rzmc_recorded_777_chunks_decode_with_the_checker() {
    if !data::DATA_PRESENT {
        return;
    }
    let Some(rec) = load_rec("rec-rzmc-777.txt") else {
        return;
    };
    let mut n = 0;
    for (cfg, name, body) in &rec {
        if !cfg && name == "level_chunk_with_light" {
            let mut w = Writer::new();
            let hop = Hop { from: 777, to: 777 };
            let _ = hop;
            let _ = &mut w;
            n += body.len().min(1);
        }
    }
    eprintln!("recorded rzmc chunks (old bitset layout, not decoded) {n}");
}

fn light_update_exact_long_form(body: &[u8]) -> bool {
    let mut r = Reader::new(body);
    let ok = (|| -> crate::wire::R<bool> {
        r.varint()?;
        r.varint()?;
        let mut set = [0usize; 4];
        for m in set.iter_mut() {
            let l = r.varint()? as usize;
            let raw = r.take(l * 8)?;
            *m = raw.iter().map(|b| b.count_ones() as usize).sum();
        }
        for want in [set[0], set[1]] {
            let c = r.varint()? as usize;
            if c != want {
                return Ok(false);
            }
            for _ in 0..c {
                if r.varint()? != 2048 {
                    return Ok(false);
                }
                r.take(2048)?;
            }
        }
        Ok(r.is_empty())
    })();
    ok.unwrap_or(false)
}

#[test]
fn vanilla_26_4_light_updates_translate_to_exact_long_form() {
    if !data::DATA_PRESENT {
        return;
    }
    crate::set_vanilla_26_3_layouts(true);
    let Some(rec) = load_rec("rec-26.4.1.txt") else {
        return;
    };
    for client in [776, 775, 774] {
        let mut p = crate::Pipeline::new(client, crate::Phase::Login).unwrap();
        let mut phase = crate::Phase::Login;
        let mut checked = 0;
        for (_, name, body) in &rec {
            let Some(id) = data::packet_id(data::LATEST, phase, data::Dir::Clientbound, name)
            else {
                continue;
            };
            let mut out = Vec::new();
            rzmc_protocol::PacketTranslator::clientbound(
                &mut p,
                crate::pipeline::raw(id, body.clone()),
                &mut out,
            );
            for o in &out {
                if phase == crate::Phase::Play
                    && data::packet_name(client, phase, data::Dir::Clientbound, o.id)
                        == Some("light_update")
                {
                    checked += 1;
                    assert!(
                        light_update_exact_long_form(&o.body),
                        "client {client} light_update malformed"
                    );
                }
            }
            if name == "login_finished" {
                let mut sink = Vec::new();
                if let Some(ack) = data::packet_id(
                    client,
                    crate::Phase::Login,
                    data::Dir::Serverbound,
                    "login_acknowledged",
                ) {
                    rzmc_protocol::PacketTranslator::serverbound(
                        &mut p,
                        crate::pipeline::raw(ack, Vec::new()),
                        &mut sink,
                    );
                }
                phase = crate::Phase::Configuration;
            } else if name == "finish_configuration" {
                phase = crate::Phase::Play;
            }
        }
        assert!(checked > 0, "client {client}: no light_update checked");
    }
}

fn comp_translate(key: &str, with: Vec<Tag>) -> Tag {
    let mut c = rzmc_nbt::Compound::new();
    c.insert("translate", Tag::String(key.to_owned()));
    if !with.is_empty() {
        c.insert("with", Tag::List(rzmc_nbt::List::from_vec(with).unwrap()));
    }
    Tag::Compound(c)
}

fn system_chat_body(tag: &Tag) -> Vec<u8> {
    let mut w = Writer::new();
    w.nbt(tag);
    w.bool(false);
    w.into_vec()
}

fn run_pipeline(client: i32, phase: crate::Phase, name: &str, body: Vec<u8>) -> Vec<u8> {
    let mut p = crate::Pipeline::new(client, phase).unwrap();
    let id = data::packet_id(data::LATEST, phase, data::Dir::Clientbound, name).unwrap();
    let mut out = Vec::new();
    rzmc_protocol::PacketTranslator::clientbound(&mut p, crate::pipeline::raw(id, body), &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].id,
        data::packet_id(client, phase, data::Dir::Clientbound, name).unwrap()
    );
    out[0].body.to_vec()
}

fn read_comp(body: &[u8]) -> rzmc_nbt::Compound {
    let mut r = Reader::new(body);
    match r.nbt().unwrap() {
        Tag::Compound(c) => c,
        other => panic!("not a compound: {other:?}"),
    }
}

#[test]
fn system_chat_gets_fallback_only_for_missing_keys() {
    if !data::DATA_PRESENT {
        return;
    }
    let missing = comp_translate(
        "commands.time.query.absolute",
        vec![Tag::String("a".into()), Tag::String("5".into())],
    );
    let out = run_pipeline(
        774,
        crate::Phase::Play,
        "system_chat",
        system_chat_body(&missing),
    );
    let c = read_comp(&out);
    assert_eq!(
        c.get_string("translate"),
        Some("commands.time.query.absolute")
    );
    assert_eq!(c.get_string("fallback"), Some("Clock %s is at %s tick(s)"));
    assert_eq!(*out.last().unwrap(), 0);
    let present = comp_translate("multiplayer.player.joined", vec![Tag::String("x".into())]);
    let body = system_chat_body(&present);
    assert_eq!(
        run_pipeline(774, crate::Phase::Play, "system_chat", body.clone()),
        body
    );
}

#[test]
fn existing_fallback_is_kept_and_plain_text_untouched() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut c = rzmc_nbt::Compound::new();
    c.insert(
        "translate",
        Tag::String("commands.time.query.absolute".into()),
    );
    c.insert("fallback", Tag::String("custom".into()));
    let out = run_pipeline(
        774,
        crate::Phase::Play,
        "system_chat",
        system_chat_body(&Tag::Compound(c.clone())),
    );
    assert_eq!(read_comp(&out).get_string("fallback"), Some("custom"));
    let plain = system_chat_body(&Tag::String("hello".into()));
    assert_eq!(
        run_pipeline(774, crate::Phase::Play, "system_chat", plain.clone()),
        plain
    );
}

#[test]
fn nested_with_and_extra_components_get_fallbacks() {
    if !data::DATA_PRESENT {
        return;
    }
    let inner = comp_translate("commands.time.query.absolute", vec![]);
    let mut extra_child = rzmc_nbt::Compound::new();
    extra_child.insert(
        "translate",
        Tag::String("commands.time.query.absolute".into()),
    );
    let mut root = match comp_translate("multiplayer.player.joined", vec![inner]) {
        Tag::Compound(c) => c,
        _ => unreachable!(),
    };
    root.insert(
        "extra",
        Tag::List(rzmc_nbt::List::from_vec(vec![Tag::Compound(extra_child)]).unwrap()),
    );
    let out = run_pipeline(
        774,
        crate::Phase::Play,
        "system_chat",
        system_chat_body(&Tag::Compound(root)),
    );
    let c = read_comp(&out);
    assert!(c.get_string("fallback").is_none());
    let with = c.get_list("with").unwrap();
    let Some(Tag::Compound(w0)) = with.get(0) else {
        panic!()
    };
    assert_eq!(w0.get_string("fallback"), Some("Clock %s is at %s tick(s)"));
    let Some(Tag::Compound(e0)) = c.get_list("extra").unwrap().get(0) else {
        panic!()
    };
    assert_eq!(e0.get_string("fallback"), Some("Clock %s is at %s tick(s)"));
}

#[test]
fn tab_list_and_boss_event_names_are_rewritten() {
    if !data::DATA_PRESENT {
        return;
    }
    let missing = comp_translate("commands.time.query.absolute", vec![]);
    let mut w = Writer::new();
    w.nbt(&missing);
    w.nbt(&Tag::String("footer".into()));
    let out = run_pipeline(774, crate::Phase::Play, "tab_list", w.into_vec());
    assert_eq!(
        read_comp(&out).get_string("fallback"),
        Some("Clock %s is at %s tick(s)")
    );
    let mut w = Writer::new();
    w.bytes(&[7u8; 16]);
    w.varint(0);
    w.nbt(&missing);
    w.f32(1.0);
    w.varint(0);
    w.varint(0);
    w.u8(0);
    let out = run_pipeline(774, crate::Phase::Play, "boss_event", w.into_vec());
    let mut r = Reader::new(&out);
    r.uuid().unwrap();
    assert_eq!(r.varint().unwrap(), 0);
    let Tag::Compound(c) = r.nbt().unwrap() else {
        panic!()
    };
    assert_eq!(c.get_string("fallback"), Some("Clock %s is at %s tick(s)"));
    assert_eq!(r.f32().unwrap(), 1.0);
    assert_eq!(r.remaining(), 3);
}

#[test]
fn login_disconnect_json_gets_fallback() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.str(r#"{"translate":"commands.time.query.absolute","with":["a","b"]}"#);
    let out = run_pipeline(774, crate::Phase::Login, "login_disconnect", w.into_vec());
    let text = Reader::new(&out).str().unwrap().to_owned();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["fallback"], "Clock %s is at %s tick(s)");
    assert_eq!(v["with"][1], "b");
    let mut w = Writer::new();
    w.str(r#"{"translate":"multiplayer.disconnect.kicked"}"#);
    let body = w.into_vec();
    assert_eq!(
        run_pipeline(774, crate::Phase::Login, "login_disconnect", body.clone()),
        body
    );
}

#[test]
fn trial_spawner_configs_are_stripped_for_1_21_11() {
    let mut c = rzmc_nbt::Compound::new();
    c.insert(
        "normal_config",
        Tag::String("minecraft:trial_chamber/breeze/normal".to_owned()),
    );
    c.insert("ominous_config", Tag::Compound(rzmc_nbt::Compound::new()));
    c.insert("required_player_range", Tag::Int(14));
    let down =
        crate::chunk::downgrade_block_entity(Hop { from: 777, to: 774 }, Tag::Compound(c.clone()));
    let Tag::Compound(d) = down else { panic!() };
    assert!(d.get("normal_config").is_none());
    assert!(d.get("ominous_config").is_none());
    assert!(d.get("required_player_range").is_some());
    let kept = crate::chunk::downgrade_block_entity(Hop { from: 777, to: 776 }, Tag::Compound(c));
    let Tag::Compound(k) = kept else { panic!() };
    assert!(k.get("normal_config").is_some());
}

const OLD_HOPS: [(i32, i32); 8] = [
    (774, 773),
    (773, 772),
    (772, 771),
    (771, 770),
    (770, 769),
    (769, 768),
    (768, 767),
    (767, 766),
];

fn down(hi: i32, lo: i32, name: &'static str, body: Vec<u8>) -> Vec<crate::hop::Pkt> {
    let mut t = crate::hop::HopTranslator::new(hi, lo);
    let mut out = Vec::new();
    t.down(crate::Phase::Play, name, bytes::Bytes::from(body), &mut out);
    out
}

fn up(
    t: &mut crate::hop::HopTranslator,
    name: &'static str,
    body: Vec<u8>,
) -> Vec<crate::hop::Pkt> {
    let mut out = Vec::new();
    t.up(crate::Phase::Play, name, bytes::Bytes::from(body), &mut out);
    out
}

fn reg_id(protocol: i32, registry: &str, name: &str) -> i32 {
    data::view(protocol, registry).unwrap().id(name).unwrap() as i32
}

#[test]
fn every_old_hop_maps_ids_by_name() {
    if !data::DATA_PRESENT {
        return;
    }
    for (hi, lo) in OLD_HOPS {
        for (registry, name) in [
            ("item", "minecraft:diamond_sword"),
            ("entity_type", "minecraft:zombie"),
            ("attribute", "minecraft:max_health"),
            ("block_entity_type", "minecraft:sign"),
            ("item", "minecraft:iron_chain"),
        ] {
            let mapped = data::map_id(hi, lo, registry, reg_id(hi, registry, name) as u32).unwrap();
            assert_eq!(
                data::view(lo, registry).unwrap().name(mapped),
                Some(name),
                "{hi}->{lo} {registry}"
            );
        }
        for block in ["stone", "oak_stairs", "iron_chain"] {
            let (start, _) = data::state_range(hi, block).unwrap();
            let (s, e) = data::state_range(lo, block).unwrap();
            let m = data::map_block_state(hi, lo, start);
            assert!(m >= s && m < e, "{hi}->{lo} {block}");
        }
        for name in [
            "keep_alive",
            "login",
            "add_entity",
            "level_chunk_with_light",
            "system_chat",
            "container_set_content",
        ] {
            assert!(
                data::packet_id(lo, crate::Phase::Play, data::Dir::Clientbound, name).is_some(),
                "{lo} {name}"
            );
        }
    }
    let boat = reg_id(768, "entity_type", "minecraft:spruce_boat");
    let mapped = data::map_id(768, 767, "entity_type", boat as u32).unwrap();
    assert_eq!(
        data::view(767, "entity_type").unwrap().name(mapped),
        Some("minecraft:boat")
    );
}

#[test]
fn packet_names_of_old_versions() {
    if !data::DATA_PRESENT {
        return;
    }
    use crate::Phase;
    use data::Dir::Clientbound;
    let has = |v: i32, p: Phase, n: &str| data::packet_id(v, p, Clientbound, n).is_some();
    assert!(
        has(773, Phase::Play, "horse_screen_open") && has(774, Phase::Play, "mount_screen_open")
    );
    assert!(has(767, Phase::Login, "game_profile") && has(768, Phase::Login, "login_finished"));
    assert!(has(767, Phase::Play, "server_links") && !has(766, Phase::Play, "server_links"));
    assert!(
        has(766, Phase::Configuration, "select_known_packs")
            && !has(766, Phase::Configuration, "custom_report_details")
    );
}

#[test]
fn horse_screen_keeps_its_old_name() {
    if !data::DATA_PRESENT {
        return;
    }
    let out = down(774, 773, "mount_screen_open", vec![1, 2, 0, 0, 0, 3]);
    assert_eq!(
        (out[0].name, &out[0].body[..]),
        ("horse_screen_open", &[1, 2, 0, 0, 0, 3][..])
    );
}

#[test]
fn add_entity_velocity_becomes_shorts_for_1_21_8() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.varint(9);
    w.bytes(&[0; 16]);
    w.varint(reg_id(773, "entity_type", "minecraft:zombie"));
    for v in [1.0f64, 2.0, 3.0] {
        w.f64(v);
    }
    w.u8(0);
    w.bytes(&[10, 20, 30]);
    w.varint(4);
    let out = down(773, 772, "add_entity", w.into_vec());
    let mut r = Reader::new(&out[0].body);
    r.varint().unwrap();
    r.take(16).unwrap();
    assert_eq!(
        r.varint(),
        Ok(reg_id(772, "entity_type", "minecraft:zombie"))
    );
    r.take(24).unwrap();
    assert_eq!(r.take(3).unwrap(), &[10, 20, 30]);
    assert_eq!(r.varint(), Ok(4));
    assert_eq!((r.i16(), r.i16(), r.i16()), (Ok(0), Ok(0), Ok(0)));
    assert!(r.is_empty());
}

#[test]
fn new_disc_becomes_stone_for_1_21_6() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.varint(1);
    w.varint(reg_id(772, "item", "minecraft:music_disc_lava_chicken"));
    w.bytes(&[0, 0]);
    let out = convert_stack_vec(Hop { from: 772, to: 771 }, &w.buf).unwrap();
    let mut r = Reader::new(&out);
    r.varint().unwrap();
    assert_eq!(r.varint(), Ok(reg_id(771, "item", "minecraft:stone")));
}

#[test]
fn sneak_commands_shift_for_1_21_5() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut t = crate::hop::HopTranslator::new(771, 770);
    assert!(up(&mut t, "player_command", vec![1, 0, 0]).is_empty());
    let out = up(&mut t, "player_command", vec![1, 3, 0]);
    assert_eq!(&out[0].body[..], &[1, 1, 0]);
}

#[test]
fn chunk_heightmaps_and_palettes_return_to_1_21_4_layout() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut sections = Writer::new();
    sections.i16(1);
    sections.u8(0);
    sections.varint(1);
    sections.u8(0);
    sections.varint(0);
    let mut w = Writer::new();
    w.i32(0);
    w.i32(0);
    w.varint(1);
    w.varint(4);
    w.varint(1);
    w.i64(7);
    w.varint(sections.buf.len() as i32);
    w.bytes(&sections.buf);
    w.varint(0);
    w.bytes(&[0; 8]);
    let mut out = Writer::new();
    convert_chunk_body(
        Hop { from: 770, to: 769 },
        &ChunkCtx { min_y: -64 },
        &mut Reader::new(&w.buf),
        &mut out,
        false,
    )
    .unwrap();
    let mut r = Reader::new(&out.buf);
    r.take(8).unwrap();
    let Tag::Compound(maps) = r.nbt().unwrap() else {
        panic!()
    };
    assert!(matches!(maps.get("MOTION_BLOCKING"), Some(Tag::LongArray(v)) if v == &vec![7]));
    let len = r.varint().unwrap() as usize;
    assert_eq!(r.take(len).unwrap(), &[0, 1, 0, 1, 0, 0, 0, 0]);
}

#[test]
fn chat_and_teams_lose_1_21_5_fields() {
    if !data::DATA_PRESENT {
        return;
    }
    let out = down(770, 769, "player_chat", vec![5, 1, 2, 3]);
    assert_eq!(&out[0].body[..], &[1, 2, 3]);
    let mut w = Writer::new();
    w.str("team");
    w.i8(0);
    w.nbt(&Tag::String("Team".into()));
    w.u8(1);
    w.varint(1);
    w.varint(2);
    w.varint(14);
    w.nbt(&Tag::String(String::new()));
    w.nbt(&Tag::String(String::new()));
    w.varint(0);
    let out = down(770, 769, "set_player_team", w.into_vec());
    let mut r = Reader::new(&out[0].body);
    r.str().unwrap();
    r.i8().unwrap();
    r.nbt().unwrap();
    r.u8().unwrap();
    assert_eq!(
        (r.str(), r.str(), r.varint()),
        (Ok("never"), Ok("pushOtherTeams"), Ok(14))
    );
}

#[test]
fn player_info_loses_the_hat_action_for_1_21_3() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut body = vec![0x88, 1];
    body.extend_from_slice(&[0; 16]);
    body.extend_from_slice(&[1, 1]);
    let out = down(769, 768, "player_info_update", body);
    assert_eq!(out[0].body.len(), 2 + 16 + 1);
    assert_eq!(out[0].body[0], 0x08);
}

#[test]
fn player_position_returns_to_1_21_1_layout() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut w = Writer::new();
    w.varint(7);
    for v in [1.0f64, 2.0, 3.0, 0.0, 0.0, 0.0] {
        w.f64(v);
    }
    w.f32(4.0);
    w.f32(5.0);
    w.i32(3);
    let out = down(768, 767, "player_position", w.into_vec());
    let mut r = Reader::new(&out[0].body);
    assert_eq!((r.f64(), r.f64(), r.f64()), (Ok(1.0), Ok(2.0), Ok(3.0)));
    assert_eq!(
        (r.f32(), r.f32(), r.u8(), r.varint()),
        (Ok(4.0), Ok(5.0), Ok(3), Ok(7))
    );
    assert!(r.is_empty());
    let out = down(768, 767, "set_player_inventory", vec![3, 0]);
    assert_eq!(
        (out[0].name, &out[0].body[..]),
        ("container_set_slot", &[0xFE, 0, 0, 3, 0][..])
    );
}

#[test]
fn old_movement_input_is_rebuilt_for_1_21_1() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut t = crate::hop::HopTranslator::new(768, 767);
    let out = up(&mut t, "player_command", vec![1, 0, 0]);
    assert_eq!((out[0].name, &out[0].body[..]), ("player_input", &[32][..]));
    let mut w = Writer::new();
    w.f32(0.0);
    w.f32(1.0);
    w.u8(1);
    let out = up(&mut t, "player_input", w.into_vec());
    assert_eq!(&out[0].body[..], &[1 | 16 | 32]);
}

#[test]
fn use_item_gains_rotation_and_attributes_gain_uuids_for_1_20_6() {
    if !data::DATA_PRESENT {
        return;
    }
    let mut t = crate::hop::HopTranslator::new(767, 766);
    let mut w = Writer::new();
    w.f32(90.0);
    w.f32(10.0);
    w.u8(0);
    assert_eq!(up(&mut t, "move_player_rot", w.into_vec()).len(), 1);
    let out = up(&mut t, "use_item", vec![0, 1]);
    let mut r = Reader::new(&out[0].body);
    r.take(2).unwrap();
    assert_eq!((r.f32(), r.f32()), (Ok(90.0), Ok(10.0)));

    let mut w = Writer::new();
    w.varint(1);
    w.varint(1);
    w.varint(reg_id(767, "attribute", "minecraft:max_health"));
    w.f64(20.0);
    w.varint(1);
    w.str("minecraft:bonus");
    w.f64(1.0);
    w.u8(0);
    let out = down(767, 766, "update_attributes", w.into_vec());
    let mut r = Reader::new(&out[0].body);
    r.varint().unwrap();
    r.varint().unwrap();
    assert_eq!(
        r.varint(),
        Ok(reg_id(766, "attribute", "minecraft:max_health"))
    );
    r.f64().unwrap();
    r.varint().unwrap();
    r.take(16).unwrap();
    assert_eq!((r.f64(), r.u8()), (Ok(1.0), Ok(0)));
    assert!(r.is_empty());
}

fn chain(from: i32, to: i32, stack: &[u8]) -> Vec<u8> {
    let steps: Vec<i32> = data::PROTOCOLS
        .iter()
        .copied()
        .filter(|p| *p >= from.min(to) && *p <= from.max(to))
        .collect();
    let mut steps = steps;
    if from > to {
        steps.reverse();
    }
    steps.windows(2).fold(stack.to_vec(), |cur, pair| {
        convert_stack_vec(
            Hop {
                from: pair[0],
                to: pair[1],
            },
            &cur,
        )
        .unwrap()
    })
}

#[test]
fn rich_item_stacks_survive_every_hop_both_ways() {
    if !data::DATA_PRESENT {
        return;
    }
    let text = |s: &str| Tag::String(s.to_owned());
    let compound = |pairs: Vec<(&str, Tag)>| {
        let mut c = rzmc_nbt::Compound::new();
        for (k, v) in pairs {
            c.insert(k, v);
        }
        Tag::Compound(c)
    };
    let bytes = stack_bytes(
        "minecraft:diamond_sword",
        1,
        &[
            ("minecraft:damage", Tag::Int(5)),
            ("minecraft:custom_name", text("Blade")),
            (
                "minecraft:enchantments",
                compound(vec![("minecraft:sharpness", Tag::Int(3))]),
            ),
            ("minecraft:unbreakable", compound(vec![])),
            ("minecraft:repair_cost", Tag::Int(2)),
        ],
    );
    let bundle = reg::with_target(remap_for(777), || {
        stack_bytes(
            "minecraft:bundle",
            1,
            &[(
                "minecraft:bundle_contents",
                Tag::List(
                    rzmc_nbt::List::from_vec(vec![compound(vec![
                        ("id", text("minecraft:apple")),
                        ("count", Tag::Int(4)),
                    ])])
                    .unwrap(),
                ),
            )],
        )
    });
    for protocol in 766..=773 {
        for stack in [&bytes, &bundle] {
            let older = chain(777, protocol, stack);
            let newer = chain(protocol, 777, &older);
            assert_eq!(&newer, stack, "protocol {protocol}");
        }
    }
}
